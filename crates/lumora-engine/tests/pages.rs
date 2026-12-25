//! Integration tests for page operations, merging and splitting, checked against what PDFium shows.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{TestPage, engine, repo_root, temp_dir, write_pdf};
use lumora_engine::{
    AnnotationKind, Applied, Color, EngineError, EngineOp, Margins, MarkupStyle, NewAnnotation,
    OpenOptions, PageOp, Part, PartSource, PdfEngine, PdfiumEngine, Piece, Rect, SearchOptions,
    SplitBy,
};

fn open(engine: &PdfiumEngine, path: &Path) -> u32 {
    engine.open(path, OpenOptions::default()).unwrap().0
}

/// A PDF whose pages say "Page 1", "Page 2" and so on; page `n` is `300 + n` points wide.
fn numbered(name: &str, count: usize) -> PathBuf {
    let path = temp_dir(name).join("numbered.pdf");
    let pages: Vec<TestPage> = (1..=count)
        .map(|n| TestPage {
            width: 300.0 + n as f32,
            height: 400.0,
            rotate: 0,
            content: format!("BT /F1 24 Tf 50 200 Td (Page {n}) Tj ET"),
        })
        .collect();
    write_pdf(&path, "Numbered", &pages);
    path
}

fn page_count(engine: &PdfiumEngine, doc: u32) -> u32 {
    engine.page_sizes(doc).unwrap().len() as u32
}

/// What the pages say, without "Page ".
fn order(engine: &PdfiumEngine, doc: u32) -> Vec<String> {
    (0..page_count(engine, doc))
        .map(|page| {
            let text = engine.page_text(doc, page).unwrap();
            let all: String = text.runs.iter().map(|run| run.text.as_str()).collect();
            all.trim().trim_start_matches("Page ").to_string()
        })
        .collect()
}

fn run(engine: &PdfiumEngine, doc: u32, op: PageOp) -> Applied {
    engine.apply(doc, EngineOp::Pages(op)).unwrap()
}

fn part(source: PartSource) -> Part {
    Part {
        source,
        pages: None,
        bookmark: None,
    }
}

fn pdf(path: &Path) -> PartSource {
    PartSource::Pdf {
        path: path.to_path_buf(),
        password: None,
    }
}

#[test]
fn moves_pages_and_undoes_it() {
    let engine = engine();
    let path = numbered("move", 6);
    let doc = open(&engine, &path);
    let sizes = engine.page_sizes(doc).unwrap();

    let moved = |pages: Vec<u32>, before| PageOp::Move { pages, before };
    let first = run(&engine, doc, moved(vec![4, 1], 0));
    assert_eq!(first.pages, Some(vec![0, 1]));
    assert_eq!(order(&engine, doc), ["2", "5", "1", "3", "4", "6"]);
    assert_eq!(engine.page_sizes(doc).unwrap()[1].width_pt, 305.0);

    // Dropping pages next to or inside themselves keeps them together.
    let second = run(&engine, doc, moved(vec![0, 2], 6));
    assert_eq!(second.pages, Some(vec![4, 5]));
    assert_eq!(order(&engine, doc), ["5", "3", "4", "6", "2", "1"]);

    engine.save(doc).unwrap();
    let saved = open(&engine, &path);
    assert_eq!(order(&engine, saved), ["5", "3", "4", "6", "2", "1"]);

    let redo = engine.restore(doc, second.undo).unwrap();
    assert_eq!(order(&engine, doc), ["2", "5", "1", "3", "4", "6"]);
    engine.restore(doc, first.undo).unwrap();
    assert_eq!(order(&engine, doc), ["1", "2", "3", "4", "5", "6"]);
    assert_eq!(engine.page_sizes(doc).unwrap(), sizes);
    assert!(redo.changes_pages());
}

#[test]
fn deletes_and_duplicates_pages() {
    let engine = engine();
    let path = numbered("delete", 4);
    let doc = open(&engine, &path);

    let deleted = run(&engine, doc, PageOp::Delete { pages: vec![0, 2] });
    assert_eq!(order(&engine, doc), ["2", "4"]);
    let all = PageOp::Delete { pages: vec![0, 1] };
    assert!(engine.apply(doc, EngineOp::Pages(all)).is_err());
    let missing = PageOp::Delete { pages: vec![2] };
    assert!(matches!(
        engine.apply(doc, EngineOp::Pages(missing)),
        Err(EngineError::PageOutOfRange { .. })
    ));
    engine.restore(doc, deleted.undo).unwrap();

    let copies = run(&engine, doc, PageOp::Duplicate { pages: vec![1, 0] });
    assert_eq!(copies.pages, Some(vec![2, 3]));
    assert_eq!(order(&engine, doc), ["1", "2", "1", "2", "3", "4"]);
    engine.save(doc).unwrap();
    let saved = open(&engine, &path);
    assert_eq!(order(&engine, saved), ["1", "2", "1", "2", "3", "4"]);
}

#[test]
fn annotations_on_a_copy_are_its_own() {
    let engine = engine();
    let doc = open(&engine, &numbered("copy-annotations", 2));
    let area = Rect {
        x: 40.0,
        y: 60.0,
        width: 120.0,
        height: 20.0,
    };
    let mark = NewAnnotation {
        kind: AnnotationKind::Markup {
            style: MarkupStyle::Highlight,
            rects: vec![area],
        },
        rect: None,
        color: Color { r: 255, g: 0, b: 0 },
        opacity: 1.0,
        contents: "Look".into(),
        author: None,
        reply_to: None,
        state: None,
    };
    let add = EngineOp::AddAnnotation {
        page: 0,
        annotation: mark,
        image: None,
    };
    engine.apply(doc, add).unwrap();
    run(&engine, doc, PageOp::Duplicate { pages: vec![0] });
    let (original, copy) = (
        engine.annotations(doc, 0).unwrap(),
        engine.annotations(doc, 1).unwrap(),
    );
    assert_eq!(copy[0].contents, "Look");
    assert_ne!(copy[0].id, original[0].id);

    let delete = EngineOp::DeleteAnnotation {
        page: 1,
        id: copy[0].id.clone(),
    };
    engine.apply(doc, delete).unwrap();
    assert_eq!(engine.annotations(doc, 0).unwrap().len(), 1);
    assert!(engine.annotations(doc, 1).unwrap().is_empty());
}

#[test]
fn turns_pages() {
    let engine = engine();
    let path = numbered("rotate", 2);
    let doc = open(&engine, &path);
    let turn = |degrees| PageOp::Rotate {
        pages: vec![1],
        degrees,
    };
    let first = run(&engine, doc, turn(90));
    let size = engine.page_sizes(doc).unwrap()[1];
    assert_eq!((size.width_pt, size.height_pt), (400.0, 302.0));
    run(&engine, doc, turn(-180));
    let back = run(&engine, doc, turn(90));
    assert_eq!(engine.page_sizes(doc).unwrap()[1].width_pt, 302.0);
    assert!(engine.apply(doc, EngineOp::Pages(turn(45))).is_err());
    engine.restore(doc, back.undo).unwrap();
    assert_eq!(engine.page_sizes(doc).unwrap()[1].width_pt, 400.0);
    assert_eq!(first.pages, Some(vec![1]));
}

#[test]
fn crops_what_is_shown_also_on_turned_pages() {
    let engine = engine();
    let path = temp_dir("crop").join("page.pdf");
    // Black square, 100 to 300 points from the left and the bottom.
    let mut turned = TestPage::letter_with_square();
    turned.rotate = 90;
    write_pdf(&path, "Crop", &[TestPage::letter_with_square(), turned]);
    let doc = open(&engine, &path);
    let crop = |page, margins| PageOp::Crop {
        pages: vec![page],
        margins,
    };
    // On the turned page the square is 100 to 300 points from the left and the top.
    for (page, top, bottom) in [(0, 492.0, 100.0), (1, 100.0, 312.0)] {
        let full = engine.page_sizes(doc).unwrap()[page as usize];
        let margins = Margins {
            left: 100.0,
            top,
            right: full.width_pt - 300.0,
            bottom,
        };
        run(&engine, doc, crop(page, Some(margins)));
        let size = engine.page_sizes(doc).unwrap()[page as usize];
        assert_eq!((size.width_pt, size.height_pt), (200.0, 200.0));
        let image = engine.render_page(doc, page, 1.0).unwrap();
        assert!(image.pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]));

        // Cropping again counts from what is shown now.
        let more = Margins {
            left: 150.0,
            ..Margins::default()
        };
        run(&engine, doc, crop(page, Some(more)));
        assert_eq!(
            engine.page_sizes(doc).unwrap()[page as usize].width_pt,
            50.0
        );
        let too_much = crop(page, Some(more));
        assert!(engine.apply(doc, EngineOp::Pages(too_much)).is_err());

        run(&engine, doc, crop(page, None));
        assert_eq!(engine.page_sizes(doc).unwrap()[page as usize], full);
    }
}

/// A PNG of one color.
fn png_file(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    let pixels = color.repeat((width * height) as usize);
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn inserts_empty_pages_and_pictures() {
    let engine = engine();
    let path = numbered("insert", 2);
    let doc = open(&engine, &path);
    let blank = PageOp::InsertBlank {
        before: 1,
        width_pt: 595.0,
        height_pt: 842.0,
    };
    assert_eq!(run(&engine, doc, blank).pages, Some(vec![1]));
    assert_eq!(order(&engine, doc), ["1", "", "2"]);

    let pictures = PageOp::InsertPictures {
        before: 3,
        pictures: vec![png_file(40, 20, [255, 0, 0]), png_file(20, 40, [0, 0, 255])],
    };
    assert_eq!(run(&engine, doc, pictures).pages, Some(vec![3, 4]));
    let sizes = engine.page_sizes(doc).unwrap();
    // As long as the page before them.
    assert_eq!((sizes[3].width_pt, sizes[3].height_pt), (400.0, 200.0));
    assert_eq!((sizes[4].width_pt, sizes[4].height_pt), (200.0, 400.0));
    let image = engine.render_page(doc, 3, 0.5).unwrap();
    assert!(image.pixels.chunks(4).all(|p| p[..3] == [255, 0, 0]));

    engine.save(doc).unwrap();
    assert_eq!(page_count(&engine, open(&engine, &path)), 5);
    let bad = PageOp::InsertPictures {
        before: 0,
        pictures: vec![b"GIF89a".to_vec()],
    };
    assert!(engine.apply(doc, EngineOp::Pages(bad)).is_err());
    assert_eq!(page_count(&engine, doc), 5);
}

#[test]
fn inserts_pages_of_another_pdf() {
    let engine = engine();
    let path = numbered("insert-into", 2);
    let doc = open(&engine, &path);
    let other = std::fs::read(numbered("insert-from", 5)).unwrap();
    let insert = |pages, password: Option<&str>, pdf: Vec<u8>| {
        EngineOp::Pages(PageOp::InsertPdf {
            before: 1,
            pdf,
            password: password.map(str::to_string),
            pages,
        })
    };
    // In the order asked for, also when a page is asked for twice.
    let op = insert(Some(vec![4, 2, 4]), None, other);
    let applied = engine.apply(doc, op).unwrap();
    assert_eq!(applied.pages, Some(vec![1, 2, 3]));
    assert_eq!(order(&engine, doc), ["1", "5", "3", "5", "2"]);
    engine.save(doc).unwrap();
    assert_eq!(
        order(&engine, open(&engine, &path)),
        ["1", "5", "3", "5", "2"]
    );
    engine.restore(doc, applied.undo).unwrap();
    assert_eq!(order(&engine, doc), ["1", "2"]);

    let locked = repo_root().join("tests/corpus/pdfium/encrypted_hello_world_r6.pdf");
    let locked = std::fs::read(locked).unwrap();
    assert!(matches!(
        engine.apply(doc, insert(None, None, locked.clone())),
        Err(EngineError::PasswordRequired)
    ));
    assert!(matches!(
        engine.apply(doc, insert(None, Some("nope"), locked)),
        Err(EngineError::WrongPassword)
    ));
}

#[test]
fn page_changes_survive_a_crash() {
    let engine = engine();
    let path = numbered("recover", 4);
    let doc = open(&engine, &path);
    run(&engine, doc, PageOp::Delete { pages: vec![1] });
    run(
        &engine,
        doc,
        PageOp::Move {
            pages: vec![2],
            before: 0,
        },
    );
    let changes = engine.unsaved_changes(doc).unwrap().unwrap();
    let after_crash = open(&engine, &path);
    let recovered = engine.recover(after_crash, changes).unwrap();
    assert_eq!(order(&engine, after_crash), ["4", "1", "3"]);
    engine.restore(after_crash, recovered.undo).unwrap();
    assert_eq!(order(&engine, after_crash), ["1", "2", "3", "4"]);
}

/// A PDF of five pages with bookmarks to pages 2 and 4.
fn with_bookmarks(name: &str) -> PathBuf {
    let engine = engine();
    let pages = numbered(name, 5);
    let target = pages.with_file_name("bookmarks.pdf");
    let chapter = |pages: Vec<u32>, title: Option<&str>| Part {
        source: pdf(&numbered(name, 5)),
        pages: Some(pages),
        bookmark: title.map(str::to_string),
    };
    let parts = [
        chapter(vec![0], None),
        chapter(vec![1, 2], Some("Chapter 1")),
        chapter(vec![3, 4], Some("Chapter 2 – é")),
    ];
    engine.merge(&parts, &target, &|_, _| true).unwrap();
    target
}

#[test]
fn merges_files_pictures_and_open_documents() {
    let engine = engine();
    let first = numbered("merge-a", 3);
    let second = with_bookmarks("merge-b");
    let dir = temp_dir("merge");
    let photo = dir.join("photo.png");
    std::fs::write(&photo, png_file(30, 30, [0, 255, 0])).unwrap();
    let doc = open(&engine, &first);
    run(&engine, doc, PageOp::Delete { pages: vec![0] });

    let parts = [
        Part {
            source: PartSource::Open(doc),
            pages: Some(vec![1, 0]),
            bookmark: Some("Numbers".into()),
        },
        Part {
            source: pdf(&second),
            pages: None,
            bookmark: Some("Book".into()),
        },
        Part {
            source: PartSource::Picture(photo),
            pages: None,
            bookmark: Some("Photo".into()),
        },
    ];
    let target = dir.join("merged.pdf");
    let steps = std::sync::Mutex::new(Vec::new());
    engine
        .merge(&parts, &target, &|done, total| {
            steps.lock().unwrap().push((done, total));
            true
        })
        .unwrap();
    assert_eq!(steps.lock().unwrap().last(), Some(&(4, 4)));

    let merged = open(&engine, &target);
    let theirs = open(&engine, &second);
    let count = page_count(&engine, merged);
    assert_eq!(count, 3 + page_count(&engine, theirs));
    // The open document counts with its unsaved changes.
    assert_eq!(order(&engine, merged)[..2], ["3", "2"]);
    let outline = engine.outline(merged).unwrap();
    let titles: Vec<&str> = outline.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(titles, ["Numbers", "Book", "Photo"]);
    assert_eq!(outline[1].page, Some(2));
    assert_eq!(outline[2].page, Some(count - 1));
    let original = engine.outline(theirs).unwrap();
    assert_eq!(outline[1].children.len(), original.len());
    assert_eq!(outline[1].children[0].title, original[0].title);

    // Stopping leaves nothing behind.
    let stopped = dir.join("stopped.pdf");
    assert!(matches!(
        engine.merge(&parts, &stopped, &|done, _| done < 2),
        Err(EngineError::Cancelled)
    ));
    assert!(!stopped.exists());
    // An open file is never replaced.
    assert!(engine.merge(&parts, &first, &|_, _| true).is_err());
    assert_eq!(page_count(&engine, open(&engine, &first)), 3);
}

#[test]
fn splits_by_pages_bookmarks_and_size() {
    let engine = engine();
    let doc = open(&engine, &numbered("split", 5));
    let groups = |by| -> Vec<Vec<u32>> {
        let plan = engine.plan_split(doc, &by).unwrap();
        plan.into_iter().map(|g| g.pages).collect()
    };
    assert_eq!(
        groups(SplitBy::Pages { count: 2 }),
        [vec![0, 1], vec![2, 3], vec![4]]
    );
    assert!(
        engine
            .plan_split(doc, &SplitBy::Pages { count: 0 })
            .is_err()
    );
    assert!(engine.plan_split(doc, &SplitBy::Bookmarks).is_err());
    // A page larger than the limit still gets a file.
    assert_eq!(groups(SplitBy::Size { max_bytes: 10 }).len(), 5);
    assert_eq!(groups(SplitBy::Size { max_bytes: 1 << 20 }).len(), 1);

    let dir = temp_dir("split-out");
    let pieces = [
        Piece {
            pages: vec![0, 1],
            target: dir.join("one.pdf"),
        },
        Piece {
            pages: vec![4],
            target: dir.join("two.pdf"),
        },
    ];
    engine.split(doc, &pieces, &|_, _| true).unwrap();
    assert_eq!(order(&engine, open(&engine, &pieces[0].target)), ["1", "2"]);
    assert_eq!(order(&engine, open(&engine, &pieces[1].target)), ["5"]);

    let book = open(&engine, &with_bookmarks("split-bookmarks"));
    let plan = engine.plan_split(book, &SplitBy::Bookmarks).unwrap();
    let found: Vec<(Option<&str>, &[u32])> = plan
        .iter()
        .map(|g| (g.title.as_deref(), g.pages.as_slice()))
        .collect();
    assert_eq!(
        found,
        [
            (None, &[0][..]),
            (Some("Chapter 1"), &[1, 2]),
            (Some("Chapter 2 – é"), &[3, 4]),
        ]
    );
    // A piece keeps the bookmarks that lead into it.
    let piece = Piece {
        pages: vec![3, 4],
        target: dir.join("chapter.pdf"),
    };
    engine
        .split(book, std::slice::from_ref(&piece), &|_, _| true)
        .unwrap();
    let outline = engine.outline(open(&engine, &piece.target)).unwrap();
    assert_eq!(outline.len(), 1);
    assert_eq!(outline[0].title, "Chapter 2 – é");
    assert_eq!(outline[0].page, Some(0));
}

#[test]
fn files_split_by_size_keep_to_the_limit() {
    let engine = engine();
    let doc = open(
        &engine,
        &repo_root().join("tests/corpus/generated/long-250-pages.pdf"),
    );
    let dir = temp_dir("split-size");
    let limit = 40_000;
    let plan = engine
        .plan_split(doc, &SplitBy::Size { max_bytes: limit })
        .unwrap();
    assert!(plan.len() > 1);
    let pieces: Vec<Piece> = plan
        .into_iter()
        .enumerate()
        .map(|(i, group)| Piece {
            pages: group.pages,
            target: dir.join(format!("{i}.pdf")),
        })
        .collect();
    engine.split(doc, &pieces, &|_, _| true).unwrap();
    for piece in &pieces {
        let size = std::fs::metadata(&piece.target).unwrap().len();
        assert!(size <= u64::from(limit), "{size} bytes");
    }
}

/// Copies every page of every test file into a new document and compares what PDFium draws.
#[test]
fn copied_pages_look_the_same() {
    let engine = engine();
    let dir = temp_dir("copied");
    let mut compared = 0;
    let mut different = Vec::new();
    for folder in ["pdfium", "generated"] {
        for entry in std::fs::read_dir(repo_root().join("tests/corpus").join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "pdf") {
                continue;
            }
            let Ok((doc, info)) = engine.open(&path, OpenOptions::default()) else {
                continue;
            };
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let target = dir.join(&name);
            match engine.merge(&[part(PartSource::Open(doc))], &target, &|_, _| true) {
                Ok(()) => {}
                // Damaged beyond what the parser can make sense of.
                Err(EngineError::NotEditable(_) | EngineError::Malformed) => {
                    eprintln!("skipped {name}");
                    continue;
                }
                Err(err) => panic!("{name}: {err}"),
            }
            let copy = open(&engine, &target);
            if page_count(&engine, copy) != info.page_count {
                panic!("{name}: {} pages", page_count(&engine, copy));
            }
            for page in 0..info.page_count.min(5) {
                // Some damaged pages can't even be shown in the original.
                let Ok(before) = engine.render_thumbnail(doc, page, 400) else {
                    continue;
                };
                let after = engine.render_thumbnail(copy, page, 400).unwrap();
                if (before.width, before.height) != (after.width, after.height) {
                    panic!("{name} page {page}: another size");
                }
                let differ = before
                    .pixels
                    .iter()
                    .zip(&after.pixels)
                    .filter(|(a, b)| a.abs_diff(**b) > 8)
                    .count();
                if differ > 0 {
                    different.push(format!("{name} page {page}: {differ}"));
                }
                compared += 1;
            }
            engine.close(copy).unwrap();
            engine.close(doc).unwrap();
        }
    }
    assert!(different.is_empty(), "{different:#?}");
    assert!(compared > 40, "only {compared} pages compared");
}

/// A page with a text field called "Name" and a hidden black square on a layer of its own.
fn form_with_layer(path: &Path, value: &str) {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut pdf = Document::with_version("1.7");
    let tree = pdf.new_object_id();
    let layer = pdf.add_object(dictionary! {
        "Type" => "OCG", "Name" => Object::string_literal("Draft"),
    });
    let content = b"/OC /L BDC 0 0 0 rg 0 0 100 100 re f EMC".to_vec();
    let content = pdf.add_object(Stream::new(dictionary! {}, content));
    let look = pdf.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 80.into(), 20.into()],
        },
        b"1 0 0 rg 0 0 80 20 re f".to_vec(),
    ));
    let page = pdf.new_object_id();
    let field = pdf.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "F" => 4,
        "T" => Object::string_literal("Name"), "V" => Object::string_literal(value),
        "Rect" => vec![110.into(), 110.into(), 190.into(), 130.into()],
        "P" => Object::Reference(page),
        "AP" => dictionary! { "N" => Object::Reference(look) },
    });
    pdf.set_object(
        page,
        dictionary! {
            "Type" => "Page", "Parent" => Object::Reference(tree),
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
            "Contents" => Object::Reference(content),
            "Annots" => vec![Object::Reference(field)],
            "Resources" => dictionary! {
                "Properties" => dictionary! { "L" => Object::Reference(layer) },
            },
        },
    );
    pdf.set_object(
        tree,
        dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![Object::Reference(page)] },
    );
    let root = pdf.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => Object::Reference(tree),
        "AcroForm" => dictionary! { "Fields" => vec![Object::Reference(field)] },
        "OCProperties" => dictionary! {
            "OCGs" => vec![Object::Reference(layer)],
            "D" => dictionary! { "OFF" => vec![Object::Reference(layer)] },
        },
    });
    pdf.trailer.set("Root", root);
    pdf.save(path).unwrap();
}

#[test]
fn merged_forms_and_layers_stay_apart() {
    let engine = engine();
    let dir = temp_dir("merge-forms");
    let (first, second) = (dir.join("a.pdf"), dir.join("b.pdf"));
    form_with_layer(&first, "Ada");
    form_with_layer(&second, "Grace");
    let target = dir.join("merged.pdf");
    let parts = [part(pdf(&first)), part(pdf(&second))];
    engine.merge(&parts, &target, &|_, _| true).unwrap();

    let merged = lopdf::Document::load(&target).unwrap();
    let catalog = merged.catalog().unwrap();
    let entry = |dict: &lopdf::Dictionary, key: &[u8]| {
        let (_, value) = merged.dereference(dict.get(key).unwrap()).unwrap();
        value.clone()
    };
    let form = entry(catalog, b"AcroForm");
    let fields = entry(form.as_dict().unwrap(), b"Fields");
    let filled: Vec<(String, String)> = fields
        .as_array()
        .unwrap()
        .iter()
        .map(|field| {
            let field = merged
                .get_dictionary(field.as_reference().unwrap())
                .unwrap();
            let text = |key: &[u8]| lopdf::decode_text_string(&entry(field, key)).unwrap();
            (text(b"T"), text(b"V"))
        })
        .collect();
    let expected = [("Name", "Ada"), ("Name (2)", "Grace")];
    assert_eq!(filled, expected.map(|(n, v)| (n.into(), v.into())));
    let layers = entry(catalog, b"OCProperties");
    let count = entry(layers.as_dict().unwrap(), b"OCGs");
    assert_eq!(count.as_array().unwrap().len(), 2);

    // Both pages show the field and keep the layer hidden.
    let (source, merged) = (open(&engine, &first), open(&engine, &target));
    let before = engine.render_thumbnail(source, 0, 200).unwrap();
    for page in 0..2 {
        let after = engine.render_thumbnail(merged, page, 200).unwrap();
        assert!(before.pixels == after.pixels, "page {page}");
    }
}

/// The plan's target: twenty files with a thousand pages in all in less than ten seconds. Tests
/// run unoptimised, so the app itself is much faster.
#[test]
fn merges_a_thousand_pages_quickly() {
    let engine = engine();
    let files: Vec<PathBuf> = (0..20)
        .map(|i| numbered(&format!("many-{i}"), 50))
        .collect();
    let parts: Vec<Part> = files
        .iter()
        .map(|file| Part {
            bookmark: Some("File".into()),
            ..part(pdf(file))
        })
        .collect();
    let target = temp_dir("many").join("merged.pdf");
    let start = std::time::Instant::now();
    engine.merge(&parts, &target, &|_, _| true).unwrap();
    let taken = start.elapsed();
    eprintln!("merged in {taken:?}");
    assert_eq!(page_count(&engine, open(&engine, &target)), 1000);
    assert!(taken.as_secs() < 10, "{taken:?}");
}

/// Selecting and copying go through the lines in the order they come in.
#[test]
fn lines_keep_their_order_on_turned_pages() {
    let engine = engine();
    let path = temp_dir("turned-lines").join("lines.pdf");
    let content = "BT /F1 12 Tf 14 TL 50 700 Td (One) Tj T* (Two) Tj T* (Three) Tj ET";
    let page = |rotate| TestPage {
        rotate,
        content: content.into(),
        ..TestPage::letter_with_square()
    };
    write_pdf(&path, "Lines", &[0, 90, 180, 270].map(page));
    let doc = open(&engine, &path);
    for index in 0..4 {
        let text = engine.page_text(doc, index).unwrap();
        let lines: Vec<&str> = text.runs.iter().map(|run| run.text.trim()).collect();
        assert_eq!(lines, ["One", "Two", "Three"], "page {index}");
        // The words are where the page shows them, and the page still shows as it did.
        let hits = engine
            .search_page(doc, index, "Two", SearchOptions::default())
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].snippet.trim(), "One  Two  Three");
        let (found, run) = (hits[0].rects[0], text.runs[1].rect);
        assert!((found.x - run.x).abs() < 1.0 && (found.y - run.y).abs() < 1.0);
        let picture = engine.render_thumbnail(doc, index, 400).unwrap();
        let ink = |x: f32, y: f32| {
            let scale = 400.0 / 792.0;
            let (x, y) = ((x * scale) as usize, (y * scale) as usize);
            (0..4).any(|dx| {
                (0..4).any(|dy| {
                    let at = ((y + dy) * picture.width as usize + x + dx) * 4;
                    picture.pixels[at] < 200
                })
            })
        };
        let middle = (run.x + run.width / 2.0, run.y + run.height / 2.0);
        assert!(ink(middle.0 - 3.0, middle.1 - 3.0), "page {index}");
    }
    assert_eq!(engine.page_sizes(doc).unwrap()[1].width_pt, 792.0);
}
