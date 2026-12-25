//! Undo, redo and save through [`Documents`] with the real engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../lumora-engine/tests/common/mod.rs"]
mod common;

use std::sync::Arc;

use common::{TestPage, engine, temp_dir, write_pdf};
use lumora_core::Documents;
use lumora_engine::{AnnotationChanges, Color, EngineOp, MarkupStyle, NewMarkup, PdfEngine, Rect};

fn add(page: u32, i: u32) -> EngineOp {
    EngineOp::AddMarkup {
        page,
        markup: NewMarkup {
            style: [
                MarkupStyle::Highlight,
                MarkupStyle::Underline,
                MarkupStyle::StrikeOut,
                MarkupStyle::Squiggly,
            ][i as usize % 4],
            rects: vec![Rect {
                x: 20.0 + (i % 7) as f32 * 30.0,
                y: 20.0 + i as f32 * 5.0,
                width: 90.0,
                height: 14.0,
            }],
            color: Color {
                r: (i * 40 % 256) as u8,
                g: 200,
                b: 90,
            },
            opacity: 1.0,
            contents: format!("Comment {i}"),
            author: None,
        },
    }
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
        let op = match (i % 5, present.get(present.len() / 2)) {
            (3, Some(a)) => EngineOp::UpdateAnnotation {
                page,
                id: a.id.clone(),
                changes: AnnotationChanges {
                    color: Some(Color { r: 9, g: 9, b: 200 }),
                    opacity: Some(0.4),
                    contents: Some(format!("Changed {i}")),
                },
            },
            (4, Some(a)) => EngineOp::DeleteAnnotation {
                page,
                id: a.id.clone(),
            },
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
