//! Undo, redo and save through [`Documents`] with the real engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../lumora-engine/tests/common/mod.rs"]
mod common;
#[path = "../../lumora-engine/tests/samples/mod.rs"]
mod samples;

use std::sync::Arc;

use common::{TestPage, engine, temp_dir, write_pdf};
use lumora_core::{CommentFormat, Documents, RecoveryJournal};
use lumora_engine::{
    AnnotationChanges, AnnotationKind, Color, EngineError, EngineOp, NewAnnotation, PdfEngine,
    Point,
};
use samples::{YELLOW, adding, new, samples};

/// Adds one of every kind of annotation in turn, each time somewhere else.
fn add(page: u32, i: u32) -> EngineOp {
    let mut all = samples();
    let count = all.len();
    let (_, mut annotation) = all.swap_remove(i as usize % count);
    if let Some(rect) = &mut annotation.rect {
        rect.x += (i % 7) as f32 * 9.0;
        rect.y += i as f32;
    }
    annotation.contents = format!("Comment {i}");
    adding(page, annotation)
}

#[test]
fn a_hundred_mixed_changes_undo_and_redo_without_corruption() {
    let engine: Arc<dyn PdfEngine> = Arc::new(engine());
    let docs = Documents::new(Arc::clone(&engine));
    let path = temp_dir("core-undo").join("pages.pdf");
    let pages = [(); 2].map(|()| TestPage::letter_with_square());
    write_pdf(&path, "Undo", &pages);
    let id = docs.open(&path, None).unwrap().id;
    let state = || {
        [0, 1].map(|page| {
            (
                engine.annotations(id, page).unwrap(),
                engine.render_thumbnail(id, page, 200).unwrap(),
            )
        })
    };

    let mut states = vec![state()];
    for i in 0..100 {
        let page = i % 2;
        let present = &states.last().unwrap()[page as usize].0;
        // Mostly additions, with a change or a deletion of an existing mark every few steps.
        let op = match (i % 6, present.get(i as usize % present.len().max(1))) {
            (2, Some(a)) => EngineOp::UpdateAnnotation {
                page,
                id: a.id.clone(),
                changes: AnnotationChanges {
                    offset: Some(Point { x: 6.0, y: 11.0 }),
                    ..AnnotationChanges::default()
                },
            },
            (3, Some(a)) => EngineOp::UpdateAnnotation {
                page,
                id: a.id.clone(),
                changes: AnnotationChanges {
                    // Stamps keep their colors.
                    color: (!matches!(a.kind, AnnotationKind::Stamp { .. })).then_some(Color {
                        r: 9,
                        g: 9,
                        b: 200,
                    }),
                    opacity: Some(0.4),
                    contents: Some(format!("Changed {i}")),
                    ..AnnotationChanges::default()
                },
            },
            (4, Some(a)) => EngineOp::DeleteAnnotation {
                page,
                id: a.id.clone(),
            },
            // Several at once count as one change.
            (5, _) => EngineOp::Batch(vec![add(page, i), add(page, i + 7)]),
            _ => add(page, i),
        };
        let (_, status) = docs.edit(id, op).unwrap();
        assert!(status.dirty && status.can_undo && !status.can_redo);
        assert_eq!(status.revision, i + 1);
        states.push(state());
        if i == 60 {
            assert!(!docs.save(id).unwrap().dirty);
        }
    }

    for (i, expected) in states.iter().enumerate().rev().skip(1) {
        docs.undo(id).unwrap();
        let now = state();
        for page in [0, 1] {
            assert_eq!(
                now[page].0, expected[page].0,
                "annotations after undo to {i}"
            );
            assert!(
                now[page].1 == expected[page].1,
                "page {page} looks different after undo to {i}"
            );
        }
    }
    let status = docs.undo(id).unwrap();
    assert!(!status.can_undo && status.can_redo && status.dirty);
    for (i, expected) in states.iter().enumerate().skip(1) {
        let status = docs.redo(id).unwrap();
        assert!(state() == *expected, "redo went to a different state");
        assert_eq!(status.dirty, i != 61, "only step 61 matches the file");
    }
    assert!(!docs.redo(id).unwrap().can_redo);

    docs.save(id).unwrap();
    let last = state();
    docs.close(id).unwrap();
    let reopened = docs.open(&path, None).unwrap().id;
    for (page, (annotations, image)) in (0..).zip(last) {
        assert_eq!(engine.annotations(reopened, page).unwrap(), annotations);
        assert_eq!(engine.render_thumbnail(reopened, page, 200).unwrap(), image);
    }
}

#[test]
fn a_new_change_clears_redo_and_undoing_everything_is_clean() {
    let docs = Documents::new(Arc::new(engine()));
    let path = temp_dir("core-dirty").join("page.pdf");
    write_pdf(&path, "Dirty", &[TestPage::letter_with_square()]);
    let id = docs.open(&path, None).unwrap().id;
    docs.edit(id, add(0, 1)).unwrap();
    docs.edit(id, add(0, 2)).unwrap();
    assert!(docs.undo(id).unwrap().can_redo);
    assert!(!docs.edit(id, add(0, 3)).unwrap().1.can_redo);
    docs.undo(id).unwrap();
    let status = docs.undo(id).unwrap();
    assert!(!status.dirty && !status.can_undo);
    // A failed change isn't recorded.
    assert!(docs.edit(id, add(7, 1)).is_err());
    assert!(!docs.undo(id).unwrap().dirty);
}

#[test]
fn comments_are_threads_with_the_words_they_mark() {
    let docs = Documents::new(Arc::new(engine()));
    let path = temp_dir("core-comments").join("text.pdf");
    let page = |text: &str| TestPage {
        width: 420.0,
        height: 600.0,
        rotate: 0,
        content: format!("BT /F1 12 Tf 20 567 Td ({text}) Tj ET"),
    };
    write_pdf(
        &path,
        "Comments",
        &[page("First page"), page("Second page")],
    );
    let id = docs.open(&path, None).unwrap().id;
    assert!(docs.comments(id).unwrap().is_empty());
    let marked = |page| {
        let (_, highlight) = samples().remove(0);
        docs.edit(id, adding(page, highlight)).unwrap().0.remove(0)
    };
    marked(1);
    let first = marked(0);
    let reply = |contents: &str, state: Option<&str>| {
        let reply = NewAnnotation {
            contents: contents.into(),
            reply_to: Some(first.clone()),
            state: state.map(str::to_string),
            ..new(
                AnnotationKind::Note {
                    icon: "Comment".into(),
                },
                None,
                YELLOW,
            )
        };
        docs.edit(id, adding(0, reply)).unwrap();
    };
    reply("Yes", None);
    reply("", Some("Accepted"));
    let comments = docs.comments(id).unwrap();
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].quote, "First page");
    assert_eq!(comments[0].replies[0].contents, "Yes");
    assert_eq!(comments[0].status.as_deref(), Some("Accepted"));
    assert_eq!(comments[1].quote, "Second page");
    // Listing them again uses the quotes that were already read.
    assert_eq!(docs.comments(id).unwrap(), comments);
    reply("", Some("None"));
    assert_eq!(docs.comments(id).unwrap()[0].status, None);

    let export = |format| docs.export_comments(id, format).unwrap();
    assert!(export(CommentFormat::Markdown).contains("> Second page"));
    assert!(export(CommentFormat::Csv).contains("1,Highlight,,"));
    let xfdf = export(CommentFormat::Xfdf);
    // Importing what is already there changes nothing, so there is nothing new to undo.
    let before = docs.redo(id).unwrap();
    let (added, status) = docs.edit(id, EngineOp::ImportXfdf { xfdf }).unwrap();
    assert!(added.is_empty());
    assert_eq!(status, before);
}

#[test]
fn the_journal_brings_back_changes_after_a_crash() {
    let dir = temp_dir("core-journal");
    let (path, journal_dir) = (dir.join("page.pdf"), dir.join("recovery"));
    write_pdf(&path, "Journal", &[TestPage::letter_with_square()]);
    let start = || {
        // Sessions are told apart by their start time.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let docs = Arc::new(Documents::new(Arc::new(engine())));
        let journal = RecoveryJournal::new(Arc::clone(&docs), journal_dir.clone());
        let id = docs.open(&path, None).unwrap().id;
        (docs, journal, id)
    };
    let files = || std::fs::read_dir(&journal_dir).map_or(0, Iterator::count);

    let (docs, journal, id) = start();
    journal.update_all();
    assert_eq!(files(), 0, "nothing changed yet");
    docs.edit(id, add(0, 1)).unwrap();
    journal.update_all();
    assert_eq!(files(), 1);
    docs.undo(id).unwrap();
    journal.update_all();
    assert_eq!(files(), 0, "undone, so there is nothing to lose");
    docs.redo(id).unwrap();
    docs.edit(id, add(0, 2)).unwrap();
    journal.update_all();
    assert!(
        journal.leftovers().is_empty(),
        "this session is still running"
    );
    let expected = docs.comments(id).unwrap();
    drop((docs, journal)); // The app crashes.

    let (docs, journal, id) = start();
    let found = journal.leftovers();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].file_name, "page.pdf");
    let status = journal.recover(&found[0].id, id).unwrap();
    assert!(status.dirty && status.can_undo);
    assert_eq!(docs.comments(id).unwrap(), expected);
    assert_eq!(
        files(),
        1,
        "kept again for this session, the old one is gone"
    );
    drop((docs, journal)); // And again.

    let (docs, journal, id) = start();
    let found = journal.leftovers();
    docs.edit(id, add(0, 3)).unwrap();
    assert!(
        journal.recover(&found[0].id, id).is_err(),
        "never mixes with other changes"
    );
    docs.save(id).unwrap();
    journal.update_all();
    assert!(matches!(
        journal.recover(&found[0].id, id),
        Err(EngineError::ChangedOnDisk)
    ));
    assert!(journal.discard("../page").is_err());
    journal.discard(&found[0].id).unwrap();
    assert!(journal.leftovers().is_empty());

    docs.edit(id, add(0, 4)).unwrap();
    journal.update_all();
    assert_eq!(files(), 1);
    journal.forget(id);
    assert_eq!(files(), 0);
}
