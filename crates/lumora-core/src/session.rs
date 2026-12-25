//! One open document.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lumora_engine::{DocId, DocInfo, PageSize};
use serde::Serialize;

use crate::comments::Quotes;
use crate::history::History;

/// A document revision. Bumped by every change, so tile URLs (which include it) change too and the
/// tile cache never serves stale pages.
pub type Revision = u32;

/// The app-side state of one open document.
#[derive(Clone)]
pub struct DocSession {
    id: DocId,
    path: PathBuf,
    info: DocInfo,
    page_sizes: Vec<PageSize>,
    revision: Revision,
    /// Locked for the whole of a change, separately from the session registry, so a slow change
    /// doesn't hold up other documents or rendering.
    history: Arc<Mutex<History>>,
    /// The text under highlights and the like, so listing comments again is quick.
    quotes: Arc<Mutex<Quotes>>,
}

impl DocSession {
    /// A session for a document the engine just opened.
    pub fn new(id: DocId, path: PathBuf, info: DocInfo, page_sizes: Vec<PageSize>) -> Self {
        Self {
            id,
            path,
            info,
            page_sizes,
            revision: 0,
            history: Arc::default(),
            quotes: Arc::default(),
        }
    }

    /// The engine's id for this document.
    pub fn id(&self) -> DocId {
        self.id
    }

    /// Where the document was opened from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Facts about the document.
    pub fn info(&self) -> &DocInfo {
        &self.info
    }

    /// Display sizes of every page.
    pub fn page_sizes(&self) -> &[PageSize] {
        &self.page_sizes
    }

    /// The current revision.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Marks the document as changed: bumps the revision.
    pub fn bump_revision(&mut self) -> Revision {
        self.revision = self.revision.wrapping_add(1);
        self.revision
    }

    /// Takes over the pages after a change to them.
    pub(crate) fn set_pages(&mut self, sizes: Vec<PageSize>) {
        self.info.page_count = sizes.len() as u32;
        self.page_sizes = sizes;
    }

    /// Follows the document to the file it was saved as.
    pub(crate) fn moved_to(&mut self, path: &Path) {
        self.path = path.to_path_buf();
    }

    pub(crate) fn history(&self) -> Arc<Mutex<History>> {
        Arc::clone(&self.history)
    }

    pub(crate) fn quotes(&self) -> Arc<Mutex<Quotes>> {
        Arc::clone(&self.quotes)
    }

    /// What the UI needs to show the document.
    pub fn summary(&self) -> DocSummary {
        DocSummary {
            id: self.id,
            path: self.path.to_string_lossy().into_owned(),
            file_name: self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.path.to_string_lossy().into_owned()),
            info: self.info.clone(),
            page_sizes: self.page_sizes.clone(),
            revision: self.revision,
        }
    }
}

/// An open document as the UI sees it.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocSummary {
    /// Engine document id; used in commands and tile URLs.
    pub id: DocId,
    /// Full path of the file.
    pub path: String,
    /// File name for tabs and titles.
    pub file_name: String,
    /// Facts about the document.
    pub info: DocInfo,
    /// Display size of every page, in points.
    pub page_sizes: Vec<PageSize>,
    /// Current revision (part of every tile URL).
    pub revision: Revision,
}
