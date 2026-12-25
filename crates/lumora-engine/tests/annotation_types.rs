//! Every annotation type: added, saved, reopened, moved, resized and recolored, plus replies,
//! stamps from pictures, XFDF, crash recovery and Save as.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
mod samples;

use std::path::{Path, PathBuf};

use common::{TestPage, engine, repo_root, temp_dir, write_pdf};
use lumora_engine::{
    Annotation, AnnotationChanges, AnnotationKind, Color, EngineError, EngineOp, LineEnding,
    NewAnnotation, OpenOptions, PdfEngine, PdfiumEngine, Point, Rect, RgbaImage,
};
use samples::{BLUE, RED, YELLOW, adding, new, point, rect, samples};

fn open(engine: &PdfiumEngine, path: &Path) -> u32 {
    engine.open(path, OpenOptions::default()).unwrap().0
}

/// A blank page that shows as 420 × 600 pt whatever its rotation.
fn page(rotate: u16) -> TestPage {
    let sideways = !rotate.is_multiple_of(180);
    TestPage {
        width: if sideways { 600.0 } else { 420.0 },
        height: if sideways { 420.0 } else { 600.0 },
        rotate,
        content: String::new(),
    }
}

fn blank_pdf(name: &str) -> PathBuf {
    let path = temp_dir(name).join("page.pdf");
    write_pdf(&path, "Blank", &[page(0)]);
    path
}

fn add(engine: &PdfiumEngine, doc: u32, annotation: NewAnnotation) -> String {
    let applied = engine.apply(doc, adding(0, annotation)).unwrap();
    applied.annotations[0].clone()
}

fn read(engine: &PdfiumEngine, doc: u32, page: u32, id: &str) -> Annotation {
    let all = engine.annotations(doc, page).unwrap();
    all.into_iter().find(|a| a.id == id).unwrap()
}

fn update(engine: &PdfiumEngine, doc: u32, id: &str, changes: AnnotationChanges) {
    let id = id.to_string();
    engine
        .apply(
            doc,
            EngineOp::UpdateAnnotation {
                page: 0,
                id,
                changes,
            },
        )
        .unwrap();
}

/// The box around every pixel that isn't white, at 72 dpi.
fn drawn(image: &RgbaImage) -> Option<Rect> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for (i, px) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
        if px[..3].iter().all(|c| *c > 245) {
            continue;
        }
        let (x, y) = (i as u32 % image.width, i as u32 / image.width);
        let (x0, y0, x1, y1) = found.unwrap_or((x, y, x, y));
        found = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
    }
    found.map(|(x0, y0, x1, y1)| {
        rect(
            x0 as f32,
            y0 as f32,
            (x1 - x0 + 1) as f32,
            (y1 - y0 + 1) as f32,
        )
    })
}

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

fn same_box(a: &Rect, b: &Rect, by: f32) -> bool {
    near(a.x, b.x, by)
        && near(a.y, b.y, by)
        && near(a.x + a.width, b.x + b.width, by)
        && near(a.y + a.height, b.y + b.height, by)
}

/// Compares two JSON values, with some room for rounding in the numbers.
fn same_json(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 0.05
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

fn same_kind(a: &AnnotationKind, b: &AnnotationKind) -> bool {
    same_json(
        &serde_json::to_value(a).unwrap(),
        &serde_json::to_value(b).unwrap(),
    )
}

#[test]
fn every_type_survives_saving_and_reopening_on_every_rotation() {
    let engine = engine();
    let path = temp_dir("types-save").join("rotated.pdf");
    write_pdf(&path, "Rotated", &[0, 90, 180, 270].map(page));
    let doc = open(&engine, &path);
    for page in 0..4 {
        for (_, sample) in samples() {
            engine.apply(doc, adding(page, sample)).unwrap();
        }
    }
    let before: Vec<_> = (0..4)
        .map(|p| {
            (
                engine.annotations(doc, p).unwrap(),
                engine.render_page(doc, p, 1.0).unwrap(),
            )
        })
        .collect();
    engine.save(doc).unwrap();
    engine.close(doc).unwrap();

    let doc = open(&engine, &path);
    for (page, (annotations, image)) in (0..).zip(before) {
        let found = engine.annotations(doc, page).unwrap();
        assert_eq!(found, annotations, "page {page}");
        assert!(engine.render_page(doc, page, 1.0).unwrap() == image);
        assert_eq!(found.len(), samples().len());
        for (read, (name, sample)) in found.iter().zip(samples()) {
            assert!(
                same_kind(&read.kind, &sample.kind),
                "{name} on page {page}: {:?} became {:?}",
                sample.kind,
                read.kind
            );
            assert_eq!(read.color, Some(sample.color), "{name}");
            assert!(near(read.opacity, sample.opacity, 0.01), "{name}");
            assert_eq!(read.contents, sample.contents, "{name}");
            assert!(read.editable, "{name}");
            if let Some(expected) = sample.rect {
                assert!(
                    same_box(&read.rect, &expected, 0.1),
                    "{name} on page {page}: {:?}, expected {expected:?}",
                    read.rect
                );
            }
        }
    }
}

#[test]
fn every_type_is_drawn_inside_its_box_and_the_right_way_up() {
    let engine = engine();
    let path = temp_dir("types-drawn").join("rotated.pdf");
    write_pdf(&path, "Rotated", &[0, 90, 180, 270].map(page));
    let doc = open(&engine, &path);
    for (name, sample) in samples() {
        let mut upright: Option<Rect> = None;
        for page in 0..4 {
            let applied = engine.apply(doc, adding(page, sample.clone())).unwrap();
            let read = read(&engine, doc, page, &applied.annotations[0]);
            let ink = drawn(&engine.render_page(doc, page, 1.0).unwrap())
                .unwrap_or_else(|| panic!("{name} draws nothing on page {page}"));
            let inside = rect(
                read.rect.x - 1.5,
                read.rect.y - 1.5,
                read.rect.width + 3.0,
                read.rect.height + 3.0,
            );
            assert!(
                ink.x >= inside.x
                    && ink.y >= inside.y
                    && ink.x + ink.width <= inside.x + inside.width
                    && ink.y + ink.height <= inside.y + inside.height,
                "{name} on page {page}: drawn at {ink:?}, box {:?}",
                read.rect
            );
            // What shows is the same on a rotated page.
            let expected = *upright.get_or_insert(ink);
            assert!(
                same_box(&ink, &expected, 2.0),
                "{name} on page {page}: drawn at {ink:?}, upright at {expected:?}"
            );
            engine.restore(doc, applied.undo).unwrap();
        }
    }
}

#[test]
fn moving_keeps_the_look_and_moves_everything() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("types-move"));
    for (name, sample) in samples() {
        let id = add(&engine, doc, sample);
        let before = read(&engine, doc, 0, &id);
        let shown = drawn(&engine.render_page(doc, 0, 1.0).unwrap()).unwrap();
        update(
            &engine,
            doc,
            &id,
            AnnotationChanges {
                offset: Some(point(10.0, 7.0)),
                ..AnnotationChanges::default()
            },
        );
        let after = read(&engine, doc, 0, &id);
        let moved = rect(
            before.rect.x + 10.0,
            before.rect.y + 7.0,
            before.rect.width,
            before.rect.height,
        );
        assert!(same_box(&after.rect, &moved, 0.1), "{name}: {after:?}");
        let now = drawn(&engine.render_page(doc, 0, 1.0).unwrap()).unwrap();
        let expected = rect(shown.x + 10.0, shown.y + 7.0, shown.width, shown.height);
        assert!(
            same_box(&now, &expected, 1.0),
            "{name}: {now:?}, expected {expected:?}"
        );
        let delete = EngineOp::DeleteAnnotation { page: 0, id };
        engine.apply(doc, delete).unwrap();
        assert!(drawn(&engine.render_page(doc, 0, 1.0).unwrap()).is_none());
    }
}

#[test]
fn shapes_can_be_resized_and_restyled() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("types-resize"));
    let bigger = rect(50.0, 60.0, 200.0, 150.0);
    for name in ["rectangle", "ellipse", "text box", "stamp"] {
        let (_, sample) = samples().into_iter().find(|(n, _)| *n == name).unwrap();
        let id = add(&engine, doc, sample);
        update(
            &engine,
            doc,
            &id,
            AnnotationChanges {
                rect: Some(bigger),
                ..AnnotationChanges::default()
            },
        );
        let after = read(&engine, doc, 0, &id);
        assert!(same_box(&after.rect, &bigger, 0.1), "{name}: {after:?}");
        if name != "text box" {
            let ink = drawn(&engine.render_page(doc, 0, 1.0).unwrap()).unwrap();
            assert!(ink.width > 150.0, "{name}: {ink:?}");
        }
        engine
            .apply(doc, EngineOp::DeleteAnnotation { page: 0, id })
            .unwrap();
    }

    let (_, arrow) = samples().into_iter().find(|(n, _)| *n == "arrow").unwrap();
    let id = add(&engine, doc, arrow);
    let kind = AnnotationKind::Line {
        start: point(50.0, 500.0),
        end: point(350.0, 500.0),
        width: 6.0,
        start_ending: LineEnding::Circle,
        end_ending: LineEnding::ClosedArrow,
    };
    update(
        &engine,
        doc,
        &id,
        AnnotationChanges {
            kind: Some(kind.clone()),
            color: Some(BLUE),
            opacity: Some(0.5),
            author: Some("Ana".into()),
            ..AnnotationChanges::default()
        },
    );
    let after = read(&engine, doc, 0, &id);
    assert!(same_kind(&after.kind, &kind), "{after:?}");
    assert_eq!((after.color, after.opacity), (Some(BLUE), 0.5));
    assert_eq!(after.author.as_deref(), Some("Ana"));
    let ink = drawn(&engine.render_page(doc, 0, 1.0).unwrap()).unwrap();
    assert!(near(ink.y + ink.height / 2.0, 500.0, 2.0) && ink.width > 290.0);

    // A line can't turn into something else.
    let changes = AnnotationChanges {
        kind: Some(AnnotationKind::Square {
            width: 1.0,
            fill: None,
        }),
        ..AnnotationChanges::default()
    };
    let op = EngineOp::UpdateAnnotation {
        page: 0,
        id,
        changes,
    };
    assert!(matches!(
        engine.apply(doc, op),
        Err(EngineError::InvalidRequest(_))
    ));
}

#[test]
fn a_batch_happens_completely_or_not_at_all() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("types-batch"));
    let all: Vec<_> = samples().into_iter().map(|(_, s)| adding(0, s)).collect();
    let count = all.len();
    let mut broken = all.clone();
    broken.push(EngineOp::DeleteAnnotation {
        page: 0,
        id: "999.0".into(),
    });
    assert!(engine.apply(doc, EngineOp::Batch(broken)).is_err());
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
    assert!(engine.unsaved_changes(doc).unwrap().is_none());

    let applied = engine.apply(doc, EngineOp::Batch(all)).unwrap();
    assert_eq!(applied.annotations.len(), count);
    let redo = engine.restore(doc, applied.undo).unwrap();
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
    engine.restore(doc, redo).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), count);
}

fn picture(format_alpha: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 40, 20);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    // Left half blue; right half red, see-through if asked.
    let pixels: Vec<u8> = (0..800)
        .flat_map(|i| {
            if i % 40 < 20 {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, if format_alpha { 0 } else { 255 }]
            }
        })
        .collect();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    out
}

#[test]
fn pictures_become_stamps() {
    let engine = engine();
    let path = blank_pdf("types-picture");
    let doc = open(&engine, &path);
    assert_eq!(
        lumora_engine::picture_size(&picture(true)).unwrap(),
        (40, 20)
    );
    assert!(lumora_engine::picture_size(b"not a picture").is_err());
    let stamp = |image| EngineOp::AddAnnotation {
        page: 0,
        annotation: new(
            AnnotationKind::Stamp {
                name: "Image".into(),
            },
            Some(rect(100.0, 100.0, 80.0, 40.0)),
            BLUE,
        ),
        image: Some(image),
    };
    let bad = engine.apply(doc, stamp(b"\x89PNG\r\n\x1a\nbroken".to_vec()));
    assert!(matches!(bad, Err(EngineError::InvalidRequest(_))));

    let id = engine.apply(doc, stamp(picture(true))).unwrap().annotations[0].clone();
    let at = |doc, x: u32, y: u32| {
        let image = engine.render_page(doc, 0, 1.0).unwrap();
        let i = ((y * image.width + x) * 4) as usize;
        <[u8; 3]>::try_from(&image.pixels[i..i + 3]).unwrap()
    };
    assert_eq!(at(doc, 120, 120), [0, 0, 255]);
    assert_eq!(at(doc, 160, 120), [255; 3], "see-through");
    update(
        &engine,
        doc,
        &id,
        AnnotationChanges {
            opacity: Some(0.5),
            rect: Some(rect(200.0, 200.0, 160.0, 80.0)),
            ..AnnotationChanges::default()
        },
    );
    engine.save(doc).unwrap();
    let doc = open(&engine, &path);
    let faded = at(doc, 240, 240);
    assert!(
        faded[0].abs_diff(128) < 4 && faded[2] == 255,
        "half blue: {faded:?}"
    );
    assert!(near(read(&engine, doc, 0, &id).opacity, 0.5, 0.01));
}

#[test]
fn replies_and_states_belong_to_their_comment() {
    let engine = engine();
    let path = blank_pdf("types-replies");
    let doc = open(&engine, &path);
    let (_, note) = samples().into_iter().find(|(n, _)| *n == "note").unwrap();
    let id = add(&engine, doc, note);
    let look = engine.render_page(doc, 0, 1.0).unwrap();
    let reply = |contents: &str, state: Option<&str>| NewAnnotation {
        contents: contents.into(),
        author: Some("Ben".into()),
        reply_to: Some(id.clone()),
        state: state.map(str::to_string),
        ..new(
            AnnotationKind::Note {
                icon: "Comment".into(),
            },
            None,
            YELLOW,
        )
    };
    add(&engine, doc, reply("I agree", None));
    add(&engine, doc, reply("", Some("Accepted")));
    let nonsense = engine.apply(doc, adding(0, reply("", Some("Perhaps"))));
    assert!(matches!(nonsense, Err(EngineError::InvalidRequest(_))));
    assert!(
        engine.render_page(doc, 0, 1.0).unwrap() == look,
        "replies aren't drawn"
    );
    engine.save(doc).unwrap();

    let doc = open(&engine, &path);
    let all = engine.annotations(doc, 0).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[1].reply_to.as_deref(), Some(id.as_str()));
    assert_eq!(all[1].contents, "I agree");
    assert_eq!(all[2].state.as_deref(), Some("Accepted"));
    let undo = engine
        .apply(doc, EngineOp::DeleteAnnotation { page: 0, id })
        .unwrap()
        .undo;
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
    engine.restore(doc, undo).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap(), all);
}

#[test]
fn xfdf_carries_everything_to_another_copy() {
    let engine = engine();
    let from = open(&engine, &blank_pdf("types-xfdf-from"));
    let mut ids = Vec::new();
    for (_, sample) in samples() {
        let contents = format!("{} <&> \"quoted\"", sample.contents);
        ids.push(add(
            &engine,
            from,
            NewAnnotation {
                author: Some("Zoë & Co".into()),
                contents,
                ..sample
            },
        ));
    }
    add(
        &engine,
        from,
        NewAnnotation {
            contents: "A reply".into(),
            reply_to: Some(ids[0].clone()),
            ..new(
                AnnotationKind::Note {
                    icon: "Comment".into(),
                },
                None,
                YELLOW,
            )
        },
    );
    let xfdf = engine.export_xfdf(from).unwrap();
    assert!(xfdf.starts_with("<?xml") && xfdf.contains("http://ns.adobe.com/xfdf/"));

    let to = open(&engine, &blank_pdf("types-xfdf-to"));
    let import = |doc| {
        engine
            .apply(doc, EngineOp::ImportXfdf { xfdf: xfdf.clone() })
            .unwrap()
    };
    let applied = import(to);
    let (sent, received) = (
        engine.annotations(from, 0).unwrap(),
        engine.annotations(to, 0).unwrap(),
    );
    assert_eq!(applied.annotations.len(), sent.len());
    assert_eq!(received.len(), sent.len());
    for (a, b) in sent.iter().zip(&received) {
        assert!(
            same_kind(&a.kind, &b.kind),
            "{:?} became {:?}",
            a.kind,
            b.kind
        );
        assert!(same_box(&a.rect, &b.rect, 0.2), "{a:?} became {b:?}");
        assert_eq!(
            (&a.contents, &a.author, a.color, &a.modified),
            (&b.contents, &b.author, b.color, &b.modified)
        );
        assert!(near(a.opacity, b.opacity, 0.01));
        assert_eq!(a.reply_to.is_some(), b.reply_to.is_some());
    }
    // The same comments aren't added twice.
    assert!(import(to).annotations.is_empty());
    assert!(import(from).annotations.is_empty());
    engine.restore(to, applied.undo).unwrap();
    assert!(engine.annotations(to, 0).unwrap().is_empty());
}

#[test]
fn xfdf_from_acrobat_is_understood_and_nonsense_is_refused() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("types-xfdf-acrobat"));
    let xfdf = r##"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE xfdf [<!ENTITY bomb SYSTEM "file:///c:/windows/win.ini">]>
<xfdf xmlns="http://ns.adobe.com/xfdf/" xml:space="preserve"><annots>
<highlight color="#FFD100" flags="print" name="aaa" page="0" title="Ana" subject="Highlight"
  coords="100,500,200,500,100,480,200,480" rect="98,479,202,501" date="D:20240102030405+01'00'">
  <contents-richtext><body xmlns="http://www.w3.org/1999/xhtml"><p>Hello &amp; <b>bye</b></p></body></contents-richtext>
</highlight>
<text color="#FFFF00" name="bbb" page="0" title="Ben" icon="Comment" inreplyto="aaa" rect="98,479,118,499">
  <contents>Reply &bomb;&#233;</contents></text>
<circle name="ccc" page="0" color="#FF0000" interior-color="#00FF00" width="3" rect="10,10,60,40"/>
<ink name="ddd" page="0" color="#0000FF" rect="0,0,100,100"><inklist><gesture>10,10;20,20;30,10</gesture></inklist></ink>
<square name="eee" page="99" color="#FF0000" rect="10,10,60,40"/>
<square name="fff" page="0" color="#FF0000" rect="nan,10,60"/>
<unknown name="ggg" page="0" rect="10,10,60,40"/>
</annots></xfdf>"##;
    let applied = engine
        .apply(doc, EngineOp::ImportXfdf { xfdf: xfdf.into() })
        .unwrap();
    assert_eq!(applied.annotations.len(), 4);
    let all = engine.annotations(doc, 0).unwrap();
    assert_eq!(all[0].contents, "Hello & bye");
    assert_eq!(all[0].author.as_deref(), Some("Ana"));
    assert_eq!(
        all[0].modified.as_deref(),
        Some("2024-01-02T03:04:05+01:00")
    );
    assert!(same_box(
        &match &all[0].kind {
            AnnotationKind::Markup { rects, .. } => rects[0],
            other => panic!("{other:?}"),
        },
        &rect(100.0, 100.0, 100.0, 20.0),
        0.1
    ));
    let reply = all.iter().find(|a| a.reply_to.is_some()).unwrap();
    assert_eq!(reply.contents, "Reply é");
    assert_eq!(reply.reply_to.as_deref(), Some(all[0].id.as_str()));

    for bad in [
        "",
        "hello",
        "<html></html>",
        "<xfdf><annots><square",
        "<xfdf><annots></xfdf>",
    ] {
        let op = EngineOp::ImportXfdf { xfdf: bad.into() };
        assert!(
            matches!(engine.apply(doc, op), Err(EngineError::InvalidRequest(_))),
            "{bad:?}"
        );
    }
}

#[test]
fn annotations_from_other_programs_can_be_changed() {
    let engine = engine();
    let corpus = repo_root().join("tests/corpus/pdfium");
    let dir = temp_dir("types-foreign");
    let mut changed = 0;
    for entry in std::fs::read_dir(corpus).unwrap() {
        let source = entry.unwrap().path();
        let copy = dir.join(source.file_name().unwrap());
        std::fs::copy(&source, &copy).unwrap();
        let Ok((doc, info)) = engine.open(&copy, OpenOptions::default()) else {
            continue;
        };
        for page in 0..info.page_count.min(5) {
            for a in engine.annotations(doc, page).unwrap_or_default() {
                if !a.editable || matches!(a.kind, AnnotationKind::Other { .. }) {
                    continue;
                }
                let run = |changes| {
                    engine.apply(
                        doc,
                        EngineOp::UpdateAnnotation {
                            page,
                            id: a.id.clone(),
                            changes,
                        },
                    )
                };
                run(AnnotationChanges {
                    offset: Some(Point { x: 5.0, y: 5.0 }),
                    ..AnnotationChanges::default()
                })
                .unwrap_or_else(|e| panic!("{}: moving {a:?}: {e}", source.display()));
                let moved = read(&engine, doc, page, &a.id);
                assert!(
                    near(moved.rect.x, a.rect.x + 5.0, 0.2)
                        && near(moved.rect.y, a.rect.y + 5.0, 0.2),
                    "{}: {a:?} moved to {moved:?}",
                    source.display()
                );
                run(AnnotationChanges {
                    contents: Some("Changed".into()),
                    ..AnnotationChanges::default()
                })
                .unwrap_or_else(|e| panic!("{}: comment on {a:?}: {e}", source.display()));
                // Restyling may be refused, e.g. for a stamp's own picture, but never crashes.
                if run(AnnotationChanges {
                    color: Some(RED),
                    ..AnnotationChanges::default()
                })
                .is_ok()
                {
                    let now = read(&engine, doc, page, &a.id);
                    assert_eq!(now.color, Some(RED), "{}: {now:?}", source.display());
                    changed += 1;
                }
                engine.render_thumbnail(doc, page, 200).unwrap();
            }
        }
        engine.close(doc).unwrap();
    }
    assert!(
        changed >= 10,
        "only {changed} annotations could be recolored"
    );
}

#[test]
fn unsaved_changes_come_back_after_a_crash() {
    let engine = engine();
    let path = blank_pdf("types-recover");
    let doc = open(&engine, &path);
    assert!(engine.unsaved_changes(doc).unwrap().is_none());
    let first = add(&engine, doc, samples().remove(0).1);
    engine.save(doc).unwrap();
    engine
        .apply(doc, EngineOp::DeleteAnnotation { page: 0, id: first })
        .unwrap();
    for (_, sample) in samples().into_iter().skip(4) {
        add(&engine, doc, sample);
    }
    let kept = engine.unsaved_changes(doc).unwrap().unwrap();
    let (annotations, look) = (
        engine.annotations(doc, 0).unwrap(),
        engine.render_page(doc, 0, 1.0).unwrap(),
    );
    engine.close(doc).unwrap(); // Nothing was saved.

    let doc = open(&engine, &path);
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), 1);
    let applied = engine.recover(doc, kept.clone()).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap(), annotations);
    assert!(engine.render_page(doc, 0, 1.0).unwrap() == look);
    // It's one step that can be undone, and new annotations don't clash with the old ones.
    let redo = engine.restore(doc, applied.undo).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), 1);
    engine.restore(doc, redo).unwrap();
    add(&engine, doc, samples().remove(1).1);
    assert_eq!(
        engine.annotations(doc, 0).unwrap().len(),
        annotations.len() + 1
    );
    engine.save(doc).unwrap();
    engine.close(doc).unwrap();

    // The file is a different one now, so the old changes no longer fit.
    let doc = open(&engine, &path);
    assert!(matches!(
        engine.recover(doc, kept.clone()),
        Err(EngineError::ChangedOnDisk)
    ));
    let mut damaged = engine.unsaved_changes(doc).unwrap().unwrap_or(kept);
    damaged.base_len = std::fs::metadata(&path).unwrap().len();
    damaged.base_modified_ms = std::fs::metadata(&path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok());
    damaged.bytes.truncate(damaged.bytes.len() / 2);
    let count = engine.annotations(doc, 0).unwrap().len();
    assert!(engine.recover(doc, damaged).is_err());
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), count);
}

#[test]
fn save_as_writes_a_new_file_and_leaves_the_old_one() {
    let engine = engine();
    let path = blank_pdf("types-save-as");
    let original = std::fs::read(&path).unwrap();
    let doc = open(&engine, &path);
    add(&engine, doc, samples().remove(0).1);
    let copy = path.with_file_name("copy.pdf");
    engine.save_as(doc, &copy).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(engine.unsaved_changes(doc).unwrap().is_none());

    // From now on saving goes to the new file.
    add(&engine, doc, samples().remove(1).1);
    engine.save(doc).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let again = open(&engine, &copy);
    assert_eq!(engine.annotations(again, 0).unwrap().len(), 2);
    engine.close(again).unwrap();

    // An existing file is replaced.
    let other = path.with_file_name("other.pdf");
    std::fs::write(&other, b"something else").unwrap();
    engine.save_as(doc, &other).unwrap();
    let again = open(&engine, &other);
    assert_eq!(engine.annotations(again, 0).unwrap().len(), 2);

    let missing = path.with_file_name("missing").join("page.pdf");
    assert!(engine.save_as(doc, &missing).is_err());
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), 2);
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        3
    );
}

#[test]
fn marked_words_can_be_read() {
    let engine = engine();
    let path = temp_dir("types-quote").join("text.pdf");
    for (rotate, area) in [
        (0, rect(20.0, 88.0, 200.0, 16.0)),
        (180, rect(200.0, 496.0, 200.0, 16.0)),
    ] {
        let page = TestPage {
            content: "BT /F1 12 Tf 20 500 Td (Mark these words) Tj 0 -40 Td (not these) Tj ET"
                .into(),
            ..page(rotate)
        };
        write_pdf(&path, "Text", &[page]);
        let doc = open(&engine, &path);
        assert_eq!(
            engine.text_under(doc, 0, &[area]).unwrap(),
            "Mark these words",
            "rotated by {rotate}"
        );
        assert_eq!(engine.text_under(doc, 0, &[]).unwrap(), "");
        engine.close(doc).unwrap();
    }
}

#[test]
fn unusable_shapes_are_refused() {
    let engine = engine();
    let doc = open(&engine, &blank_pdf("types-invalid"));
    let black = Color { r: 0, g: 0, b: 0 };
    let bad = [
        new(
            AnnotationKind::Ink {
                strokes: vec![],
                width: 1.0,
            },
            None,
            black,
        ),
        new(
            AnnotationKind::Ink {
                strokes: vec![vec![point(f32::INFINITY, 1.0)]],
                width: 1.0,
            },
            None,
            black,
        ),
        new(
            AnnotationKind::Square {
                width: 1.0,
                fill: None,
            },
            None,
            black,
        ),
        new(
            AnnotationKind::Square {
                width: -1.0,
                fill: None,
            },
            Some(rect(1.0, 1.0, 9.0, 9.0)),
            black,
        ),
        new(
            AnnotationKind::Polygon {
                points: vec![point(1.0, 1.0)],
                width: 1.0,
                fill: None,
            },
            None,
            black,
        ),
        new(
            AnnotationKind::Stamp {
                name: "Nonsense".into(),
            },
            Some(rect(1.0, 1.0, 90.0, 30.0)),
            black,
        ),
        new(
            AnnotationKind::Other {
                subtype: "Movie".into(),
            },
            Some(rect(1.0, 1.0, 90.0, 30.0)),
            black,
        ),
    ];
    for sample in bad {
        let shown = format!("{:?}", sample.kind);
        assert!(
            matches!(
                engine.apply(doc, adding(0, sample)),
                Err(EngineError::InvalidRequest(_))
            ),
            "{shown}"
        );
    }
    assert!(engine.annotations(doc, 0).unwrap().is_empty());
}
