//! Changing an open document's pages.

use std::sync::Arc;

use lumora_core::EditStatus;
use lumora_engine::{DocId, Margins, PageIndex, PageOp};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::blocking;
use super::editing::read_limited;
use crate::error::AppError;
use crate::state::AppState;

/// Largest picture accepted as a page.
const MAX_PICTURE_BYTES: u64 = 100 * 1024 * 1024;
/// Largest PDF whose pages can be inserted. It is read into memory.
const MAX_PDF_BYTES: u64 = 1024 * 1024 * 1024;

/// One change to a document's pages. Pages are given by their index before the change.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PageEdit {
    /// Moves pages in front of page `before` (the page count for the end).
    Move {
        /// The pages.
        pages: Vec<PageIndex>,
        /// Where they go.
        before: PageIndex,
    },
    /// Turns pages clockwise.
    Rotate {
        /// The pages.
        pages: Vec<PageIndex>,
        /// A multiple of 90; negative turns the other way.
        degrees: i32,
    },
    /// Removes pages.
    Delete {
        /// The pages.
        pages: Vec<PageIndex>,
    },
    /// Copies pages and puts the copies after the last of them.
    Duplicate {
        /// The pages.
        pages: Vec<PageIndex>,
    },
    /// Adds an empty page.
    InsertBlank {
        /// The page it goes in front of.
        before: PageIndex,
        /// Its width in points.
        width_pt: f32,
        /// Its height in points.
        height_pt: f32,
    },
    /// Adds a page for each picture file.
    InsertPictures {
        /// The page they go in front of.
        before: PageIndex,
        /// PNG or JPEG files.
        paths: Vec<String>,
    },
    /// Adds pages of another PDF file.
    InsertPdf {
        /// The page they go in front of.
        before: PageIndex,
        /// The file.
        path: String,
        /// Its password, if it needs one.
        password: Option<String>,
        /// The pages to take; all of them when null.
        pages: Option<Vec<PageIndex>>,
    },
    /// Hides the edges of pages.
    Crop {
        /// The pages.
        pages: Vec<PageIndex>,
        /// How much to hide; null shows everything again.
        margins: Option<Margins>,
    },
}

impl PageEdit {
    fn into_op(self) -> Result<PageOp, AppError> {
        Ok(match self {
            Self::Move { pages, before } => PageOp::Move { pages, before },
            Self::Rotate { pages, degrees } => PageOp::Rotate { pages, degrees },
            Self::Delete { pages } => PageOp::Delete { pages },
            Self::Duplicate { pages } => PageOp::Duplicate { pages },
            Self::InsertBlank {
                before,
                width_pt,
                height_pt,
            } => PageOp::InsertBlank {
                before,
                width_pt,
                height_pt,
            },
            Self::InsertPictures { before, paths } => PageOp::InsertPictures {
                before,
                pictures: paths
                    .iter()
                    .map(|path| read_limited(path, MAX_PICTURE_BYTES))
                    .collect::<Result<_, _>>()?,
            },
            Self::InsertPdf {
                before,
                path,
                password,
                pages,
            } => PageOp::InsertPdf {
                before,
                pdf: read_limited(&path, MAX_PDF_BYTES)?,
                password,
                pages,
            },
            Self::Crop { pages, margins } => PageOp::Crop { pages, margins },
        })
    }
}

/// The outcome of a change to pages.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PagesOutcome {
    /// Where the pages the change was about are now.
    pub pages: Vec<PageIndex>,
    /// The document's state after the change.
    pub status: EditStatus,
}

/// Changes the pages of a document, as one step for undo.
#[tauri::command]
#[specta::specta]
pub async fn edit_pages(
    state: State<'_, AppState>,
    doc_id: DocId,
    edit: PageEdit,
) -> Result<PagesOutcome, AppError> {
    let core = state.core()?;
    // The pages it was finding things on may not be the same ones after this.
    core.searches.cancel(doc_id);
    let documents = Arc::clone(&core.documents);
    blocking(move || {
        let (pages, status) = documents.edit_pages(doc_id, edit.into_op()?)?;
        Ok(PagesOutcome { pages, status })
    })
    .await
}
