//! Integration tests for annotations: reading, adding, changing, undoing and saving, checked against
//! what PDFium renders.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{TestPage, engine, repo_root, temp_dir, write_pdf};
use lumora_engine::{
    Annotation, AnnotationChanges, AnnotationKind, Color, EngineError, EngineOp, MarkupStyle,
    NewAnnotation, OpenOptions, PdfEngine, PdfiumEngine, Rect,
};

const YELLOW: Color = Color {
    r: 255,
    g: 228,
    b: 92,
};
const RED: Color = Color {
    r: 217,
    g: 45,
    b: 32,
};

fn open(engine: &PdfiumEngine, path: &Path) -> u32 {
    engine.open(path, OpenOptions::default()).unwrap().0
}

fn markup(style: MarkupStyle, rect: Rect, color: Color) -> NewAnnotation {
    NewAnnotation {
        kind: AnnotationKind::Markup {
            style,
            rects: vec![rect],
        },
        rect: None,
        color,
        opacity: 1.0,
        contents: String::new(),
        author: None,
        reply_to: None,
        state: None,
    }
}

fn adding(page: u32, annotation: NewAnnotation) -> EngineOp {
    EngineOp::AddAnnotation {
        page,
        annotation,
        image: None,
    }
}

fn add(engine: &PdfiumEngine, doc: u32, page: u32, new: NewAnnotation) -> lumora_engine::Applied {
    engine.apply(doc, adding(page, new)).unwrap()
}

const AREA: Rect = Rect {
    x: 40.0,
    y: 60.0,
    width: 120.0,
    height: 20.0,
};

/// The color at a display point, with the page rendered at 72 dpi.
fn pixel(engine: &PdfiumEngine, doc: u32, page: u32, x: u32, y: u32) -> [u8; 3] {
    let image = engine.render_page(doc, page, 1.0).unwrap();
    let i = ((y * image.width + x) * 4) as usize;
    [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]]
}

fn close_to(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 6)
}

fn blank(rotate: u16) -> TestPage {
    TestPage {
        width: 300.0,
        height: 400.0,
        rotate,
        content: String::new(),
    }
}

fn blank_pdf(name: &str) -> PathBuf {
    let path = temp_dir(name).join("page.pdf");
    write_pdf(&path, "Blank", &[blank(0)]);
    path
}

#[test]
fn a_highlight_lands_where_it_was_drawn_on_every_rotation() {
    let engine = engine();
    let path = temp_dir("edit-rotate").join("rotated.pdf");
    write_pdf(&path, "Rotated", &[0, 90, 180, 270].map(blank));
    let doc = open(&engine, &path);
    for page in 0..4 {
        add(
            &engine,
            doc,
            page,
            markup(MarkupStyle::Highlight, AREA, YELLOW),
        );
        let at = |x, y| pixel(&engine, doc, page, x, y);
        for (x, y) in [(42, 62), (157, 62), (42, 77), (157, 77), (100, 70)] {
            assert!(close_to(at(x, y), [255, 228, 92]), "page {page} at {x},{y}");
        }
        for (x, y) in [(36, 70), (164, 70), (100, 56), (100, 84)] {
            assert_eq!(at(x, y), [255; 3], "page {page} at {x},{y}");
        }
        let read = &engine.annotations(doc, page).unwrap()[0];
        let AnnotationKind::Markup { rects, .. } = &read.kind else {
            panic!("not markup: {read:?}");
        };
        assert!((rects[0].x - AREA.x).abs() < 0.1 && (rects[0].y - AREA.y).abs() < 0.1);
        assert!((rects[0].width - AREA.width).abs() < 0.1);
    }
}

#[test]
fn highlights_keep_the_text_dark() {
    let engine = engine();
    let path = temp_dir("edit-multiply").join("square.pdf");
    write_pdf(&path, "Square", &[TestPage::letter_with_square()]);
    let doc = open(&engine, &path);
    // The black square covers display (100..300, 492..692); mark across its left edge.
    let rect = Rect {
        x: 50.0,
        y: 550.0,
        width: 100.0,
        height: 40.0,
    };
    add(
        &engine,
        doc,
        0,
        markup(MarkupStyle::Highlight, rect, YELLOW),
    );
    assert!(close_to(pixel(&engine, doc, 0, 75, 570), [255, 228, 92]));
    assert!(close_to(pixel(&engine, doc, 0, 125, 570), [0, 0, 0]));
}

#[test]
fn line_styles_draw_lines_not_boxes() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("edit-lines"));
    let styles = [
        (MarkupStyle::Underline, 0.95),
        (MarkupStyle::StrikeOut, 0.58),
        (MarkupStyle::Squiggly, 0.94),
    ];
    for (i, (style, down)) in styles.into_iter().enumerate() {
        let rect = Rect {
            y: 60.0 + 80.0 * i as f32,
            height: 40.0,
            ..AREA
        };
        add(&engine, doc, 0, markup(style, rect, RED));
        let image = engine.render_page(doc, 0, 1.0).unwrap();
        let rows: Vec<u32> = (rect.y as u32 - 4..rect.y as u32 + 45)
            .filter(|y| {
                (60..140).any(|x| {
                    let at = ((y * image.width + x) * 4) as usize;
                    image.pixels[at + 1] < 160
                })
            })
            .collect();
        let expected = rect.y + rect.height * down;
        assert!(!rows.is_empty(), "{style:?} drew nothing");
        assert!(rows.len() <= 9, "{style:?} is too thick: {rows:?}");
        assert!(
            rows.iter().all(|y| (*y as f32 - expected).abs() < 7.0),
            "{style:?} is misplaced: {rows:?}, expected about {expected}"
        );
    }
}

#[test]
fn changes_undo_and_redo_exactly() {
    let engine = engine();
    let path = blank_pdf("edit-undo");
    let before = std::fs::read(&path).unwrap();
    let doc = open(&engine, &path);
    let mut mark = markup(MarkupStyle::Highlight, AREA, YELLOW);
    mark.contents = "Größe ✓\nsecond line".into();
    mark.author = Some("Zoë".into());
    let added = add(&engine, doc, 0, mark);
    let first = engine.annotations(doc, 0).unwrap();
    assert_eq!(first[0].id, added.annotations[0]);
    assert_eq!(first[0].contents, "Größe ✓\nsecond line");
    assert_eq!(first[0].author.as_deref(), Some("Zoë"));
    assert!(first[0].editable && first[0].modified.is_some());

    let changed = engine
        .apply(
            doc,
            EngineOp::UpdateAnnotation {
                page: 0,
                id: added.annotations[0].clone(),
                changes: AnnotationChanges {
                    color: Some(RED),
                    opacity: Some(0.5),
                    contents: Some("Short".into()),
                    ..AnnotationChanges::default()
                },
            },
        )
        .unwrap();
    let second = engine.annotations(doc, 0).unwrap();
    assert_eq!((second[0].color, second[0].opacity), (Some(RED), 0.5));
    assert_eq!(second[0].contents, "Short");
    // Half-transparent red over white.
    assert!(close_to(pixel(&engine, doc, 0, 100, 70), [236, 150, 143]));

    let deleted = engine
        .apply(
            doc,
            EngineOp::DeleteAnnotation {
                page: 0,
                id: added.annotations[0].clone(),
            },
        )
        .unwrap();
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
    assert_eq!(pixel(&engine, doc, 0, 100, 70), [255; 3]);

    let redo_delete = engine.restore(doc, deleted.undo).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap(), second);
    let redo_change = engine.restore(doc, changed.undo).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap(), first);
    assert!(close_to(pixel(&engine, doc, 0, 100, 70), [255, 228, 92]));
    let redo_add = engine.restore(doc, added.undo).unwrap();
    assert!(engine.annotations(doc, 0).unwrap().is_empty());

    // Everything is undone, so there is nothing to save.
    engine.save(doc).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);

    engine.restore(doc, redo_add).unwrap();
    engine.restore(doc, redo_change).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap(), second);
    engine.restore(doc, redo_delete).unwrap();
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
}

#[test]
fn saving_appends_and_undo_still_works_after_it() {
    let engine = engine();
    let path = blank_pdf("edit-save");
    let original = std::fs::read(&path).unwrap();
    let doc = open(&engine, &path);
    let added = add(
        &engine,
        doc,
        0,
        markup(MarkupStyle::Highlight, AREA, YELLOW),
    );
    assert_eq!(std::fs::read(&path).unwrap(), original, "only save writes");

    engine.save(doc).unwrap();
    let saved = std::fs::read(&path).unwrap();
    assert!(saved.starts_with(&original) && saved.len() > original.len());
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1,
        "the temporary file is gone"
    );
    let marks = |path: &Path| {
        let doc = open(&engine, path);
        let found = engine.annotations(doc, 0).unwrap();
        engine.close(doc).unwrap();
        found
    };
    assert_eq!(marks(&path), engine.annotations(doc, 0).unwrap());
    assert!(close_to(pixel(&engine, doc, 0, 100, 70), [255, 228, 92]));

    // A second save extends the first one.
    let lower = Rect { y: 200.0, ..AREA };
    add(&engine, doc, 0, markup(MarkupStyle::Underline, lower, RED));
    engine.save(doc).unwrap();
    let twice = std::fs::read(&path).unwrap();
    assert!(twice.starts_with(&saved) && twice.len() > saved.len());
    assert_eq!(marks(&path).len(), 2);

    // Remove the first mark after it was saved, save, and bring it back.
    let id = added.annotations[0].clone();
    let deleted = engine
        .apply(doc, EngineOp::DeleteAnnotation { page: 0, id })
        .unwrap();
    engine.save(doc).unwrap();
    assert_eq!(marks(&path).len(), 1);
    engine.restore(doc, deleted.undo).unwrap();
    engine.save(doc).unwrap();
    assert_eq!(marks(&path).len(), 2);
    let reopened = open(&engine, &path);
    assert!(close_to(
        pixel(&engine, reopened, 0, 100, 70),
        [255, 228, 92]
    ));
}

#[test]
fn never_overwrites_a_file_that_changed_or_is_read_only() {
    let engine = engine();
    let path = blank_pdf("edit-conflict");
    let doc = open(&engine, &path);
    add(
        &engine,
        doc,
        0,
        markup(MarkupStyle::Highlight, AREA, YELLOW),
    );

    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions.clone()).unwrap();
    assert!(matches!(engine.save(doc), Err(EngineError::Save(_))));
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();

    let mut other = std::fs::read(&path).unwrap();
    other.extend_from_slice(b"% another program was here\n");
    std::fs::write(&path, &other).unwrap();
    assert!(matches!(engine.save(doc), Err(EngineError::ChangedOnDisk)));
    assert_eq!(std::fs::read(&path).unwrap(), other);
}

#[test]
fn rejects_bad_requests_without_changing_anything() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("edit-invalid"));
    let good = markup(MarkupStyle::Highlight, AREA, YELLOW);
    let bad = [
        NewAnnotation {
            kind: AnnotationKind::Markup {
                style: MarkupStyle::Highlight,
                rects: vec![],
            },
            ..good.clone()
        },
        markup(
            MarkupStyle::Highlight,
            Rect {
                x: f32::NAN,
                ..AREA
            },
            YELLOW,
        ),
        NewAnnotation {
            opacity: 2.0,
            ..good.clone()
        },
    ];
    for new in bad {
        assert!(matches!(
            engine.apply(doc, adding(0, new)),
            Err(EngineError::InvalidRequest(_))
        ));
    }
    assert!(matches!(
        engine.apply(doc, adding(9, good)),
        Err(EngineError::PageOutOfRange { .. })
    ));
    for id in ["1.0", "999.0", "nonsense"] {
        let op = EngineOp::DeleteAnnotation {
            page: 0,
            id: id.into(),
        };
        assert!(engine.apply(doc, op).is_err(), "{id}");
    }
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
}

fn corpus_annotations(engine: &PdfiumEngine, file: &str) -> Vec<Annotation> {
    let doc = open(engine, &repo_root().join("tests/corpus/pdfium").join(file));
    engine.annotations(doc, 0).unwrap()
}

#[test]
fn reads_annotations_made_by_other_programs() {
    let engine = engine();
    let kinds = |file| {
        corpus_annotations(&engine, file)
            .into_iter()
            .map(|a| a.kind)
            .collect::<Vec<_>>()
    };
    assert!(
        kinds("annotation_ink_multiple.pdf")
            .iter()
            .any(|k| matches!(
                k,
                AnnotationKind::Ink { strokes, .. } if strokes.iter().any(|s| s.len() > 1)
            ))
    );
    assert!(kinds("polygon_annot.pdf").iter().any(|k| matches!(
        k,
        AnnotationKind::Polygon { points, .. } if points.len() > 2
    )));
    assert!(
        kinds("line_annot.pdf")
            .iter()
            .any(|k| matches!(k, AnnotationKind::Line { start, end, .. } if start != end))
    );
    assert!(
        kinds("annotation_stamp_with_ap.pdf")
            .iter()
            .any(|k| matches!(k, AnnotationKind::Stamp { .. }))
    );
    assert!(
        kinds("annotation_highlight_long_content.pdf")
            .iter()
            .any(|k| matches!(
                k,
                AnnotationKind::Markup {
                    style: MarkupStyle::Highlight,
                    ..
                }
            ))
    );
}

/// Marks, saves and reopens a copy of every corpus file that opens. `part` of `PARTS` lets the
/// tests share the work across threads.
fn mark_corpus_part(part: usize) {
    const PARTS: usize = 3;
    let engine = engine();
    let corpus = repo_root().join("tests/corpus");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(corpus.join("manifest.json")).unwrap()).unwrap();
    let dir = temp_dir(&format!("edit-corpus-{part}"));
    let (mut marked, mut failures) = (0, Vec::new());
    let files = manifest["files"].as_array().unwrap();
    for entry in files.iter().skip(part).step_by(PARTS) {
        let file = entry["file"].as_str().unwrap();
        let password = entry["password"].as_str().map(str::to_string);
        let copy = dir.join(file.replace('/', "-"));
        std::fs::copy(corpus.join(file), &copy).unwrap();
        let options = || OpenOptions {
            password: password.clone(),
        };
        let Ok((doc, info)) = engine.open(&copy, options()) else {
            continue;
        };
        if info.page_count == 0 {
            continue;
        }
        // Reading must never crash; damaged files may report an error.
        for page in 0..info.page_count.min(50) {
            let _ = engine.annotations(doc, page);
        }
        let size = engine.page_sizes(doc).unwrap()[0];
        let area = Rect {
            x: size.width_pt * 0.25,
            y: size.height_pt * 0.25,
            width: size.width_pt * 0.5,
            height: size.height_pt * 0.5,
        };
        let count = engine.annotations(doc, 0).map_or(0, |a| a.len());
        let op = adding(
            0,
            NewAnnotation {
                contents: "Prüfung".into(),
                ..markup(MarkupStyle::Highlight, area, YELLOW)
            },
        );
        let added = match engine.apply(doc, op) {
            Ok(added) => added,
            Err(EngineError::NotEditable(why)) => {
                println!("{file}: not editable: {why}");
                continue;
            }
            Err(e) => {
                failures.push(format!("{file}: could not add: {e}"));
                continue;
            }
        };
        if let Err(e) = engine.save(doc) {
            failures.push(format!("{file}: could not save: {e}"));
            continue;
        }
        let shown = engine.render_thumbnail(doc, 0, 200).unwrap();
        engine.close(doc).unwrap();
        let original = std::fs::read(corpus.join(file)).unwrap();
        if !std::fs::read(&copy).unwrap().starts_with(&original) {
            failures.push(format!("{file}: existing bytes changed"));
        }
        match engine.open(&copy, options()) {
            Ok((doc, after)) => {
                let found = engine.annotations(doc, 0).unwrap();
                let ours = found.iter().find(|a| a.id == added.annotations[0]);
                if after.page_count != info.page_count
                    || after.is_encrypted != info.is_encrypted
                    || found.len() != count + 1
                    || ours.is_none_or(|a| a.contents != "Prüfung")
                {
                    failures.push(format!("{file}: reopened differently"));
                }
                if engine.render_thumbnail(doc, 0, 200).unwrap() != shown {
                    failures.push(format!("{file}: renders differently after reopening"));
                }
                engine.close(doc).unwrap();
                marked += 1;
            }
            Err(e) => failures.push(format!("{file}: did not reopen: {e}")),
        }
    }
    println!("part {part}: marked {marked} files");
    assert!(failures.is_empty(), "failures:\n{}", failures.join("\n"));
    assert!(marked >= 5, "only {marked} files could be marked");
}

#[test]
fn marks_and_saves_the_corpus_part_1() {
    mark_corpus_part(0);
}

#[test]
fn marks_and_saves_the_corpus_part_2() {
    mark_corpus_part(1);
}

#[test]
fn marks_and_saves_the_corpus_part_3() {
    mark_corpus_part(2);
}
