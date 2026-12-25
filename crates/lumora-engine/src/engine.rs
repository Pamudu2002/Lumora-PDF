//! The engine trait: the only API the rest of Lumora uses to reach a PDF engine.

use std::path::Path;
use std::sync::Arc;

use crate::annotation::{Annotation, EngineOp};
use crate::content::{
    DocProperties, OutlineItem, PageLink, PageText, Rect, SearchHit, SearchOptions,
};
use crate::edit::ObjectPatch;
use crate::error::EngineError;
use crate::form::{FilledCopy, Form, FormDataFormat, NewField};
use crate::pages::{CompressPreset, Compressed, Part, Piece, Progress, SplitBy, SplitGroup};
use crate::types::{DocId, DocInfo, OpenOptions, PageIndex, PageSize, RgbaImage, TileRequest};

/// Asked just before a queued tile is rendered; returning `false` skips it (the page scrolled out
/// of view), and the render fails with [`EngineError::Cancelled`].
pub type StillNeeded = Arc<dyn Fn() -> bool + Send + Sync>;

/// The outcome of a change.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The annotations that were added, changed or removed. Empty when nothing changed.
    pub annotations: Vec<String>,
    /// For a change to pages: where the moved, turned, copied, cropped or added ones are now.
    pub pages: Option<Vec<PageIndex>>,
    /// Undoes the change when given to [`PdfEngine::restore`].
    pub undo: ObjectPatch,
}

/// Unsaved changes in the form a crash can't lose: the bytes a save would append.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedChanges {
    /// Length of the file the changes belong to.
    pub base_len: u64,
    /// When that file last changed, in milliseconds since 1970.
    pub base_modified_ms: Option<u64>,
    /// The bytes.
    pub bytes: Vec<u8>,
}

fn read_only<T>() -> Result<T, EngineError> {
    Err(EngineError::NotEditable(
        "this engine does not support editing".into(),
    ))
}

/// A PDF engine. Implemented by [`crate::PdfiumEngine`]; the trait keeps the rest of the app
/// independent of PDFium (and lets tests or a future engine swap it out).
///
/// Methods block until the engine replies. Call them from a worker or blocking task, never from
/// the UI thread. The editing methods have defaults for engines that only read.
pub trait PdfEngine: Send + Sync {
    /// Opens a document and returns its id and facts about it.
    fn open(&self, path: &Path, opts: OpenOptions) -> Result<(DocId, DocInfo), EngineError>;

    /// Closes a document and frees its memory.
    fn close(&self, doc: DocId) -> Result<(), EngineError>;

    /// Display sizes of every page, in order.
    fn page_sizes(&self, doc: DocId) -> Result<Vec<PageSize>, EngineError>;

    /// Renders one tile of a page.
    fn render_tile(&self, req: TileRequest) -> Result<RgbaImage, EngineError>;

    /// Renders one tile unless `still_needed` says it is no longer wanted by the time the engine
    /// gets to it. The default implementation checks once, up front.
    fn render_tile_if(
        &self,
        req: TileRequest,
        still_needed: StillNeeded,
    ) -> Result<RgbaImage, EngineError> {
        if still_needed() {
            self.render_tile(req)
        } else {
            Err(EngineError::Cancelled)
        }
    }

    /// Renders a whole page so its longer edge is `max_px` pixels.
    fn render_thumbnail(
        &self,
        doc: DocId,
        page: PageIndex,
        max_px: u32,
    ) -> Result<RgbaImage, EngineError>;

    /// Renders a whole page at `scale` (1.0 = 72 dpi) in one image, for printing. Each edge may be
    /// up to [`crate::MAX_PAGE_IMAGE_PX`]. Engines that can't do this report `InvalidRequest`.
    fn render_page(
        &self,
        doc: DocId,
        page: PageIndex,
        scale: f32,
    ) -> Result<RgbaImage, EngineError> {
        let _ = (doc, page, scale);
        Err(EngineError::InvalidRequest(
            "whole-page rendering is not supported".into(),
        ))
    }

    /// The text of a page, as positioned runs in reading order.
    fn page_text(&self, doc: DocId, page: PageIndex) -> Result<PageText, EngineError>;

    /// Searches one page. Whole-document search calls this page by page, so tile renders can run
    /// in between.
    fn search_page(
        &self,
        doc: DocId,
        page: PageIndex,
        query: &str,
        opts: SearchOptions,
    ) -> Result<Vec<SearchHit>, EngineError>;

    /// The document outline (bookmarks). Empty when the document has none.
    fn outline(&self, doc: DocId) -> Result<Vec<OutlineItem>, EngineError>;

    /// The links on a page.
    fn page_links(&self, doc: DocId, page: PageIndex) -> Result<Vec<PageLink>, EngineError>;

    /// Facts for the Document properties dialog.
    fn properties(&self, doc: DocId) -> Result<DocProperties, EngineError>;

    /// The annotations on a page, without links, form fields and popups.
    fn annotations(&self, doc: DocId, page: PageIndex) -> Result<Vec<Annotation>, EngineError> {
        let _ = (doc, page);
        Ok(Vec::new())
    }

    /// The annotations on every page, in page order.
    fn all_annotations(&self, doc: DocId) -> Result<Vec<Annotation>, EngineError> {
        let _ = doc;
        Ok(Vec::new())
    }

    /// The text under some areas of a page, e.g. the words a highlight marks.
    fn text_under(
        &self,
        doc: DocId,
        page: PageIndex,
        rects: &[Rect],
    ) -> Result<String, EngineError> {
        let _ = (doc, page, rects);
        Ok(String::new())
    }

    /// Every annotation as an XFDF file, which other PDF programs can import.
    fn export_xfdf(&self, doc: DocId) -> Result<String, EngineError> {
        let _ = doc;
        read_only()
    }

    /// The form fields of the document.
    fn form(&self, doc: DocId) -> Result<Form, EngineError> {
        let _ = doc;
        Ok(Form::default())
    }

    /// The values of the form as a file other programs can read.
    fn export_form(&self, doc: DocId, format: FormDataFormat) -> Result<Vec<u8>, EngineError> {
        let _ = (doc, format);
        read_only()
    }

    /// Suggests fields for places that look like ones, such as empty boxes and lines after a
    /// label. Changes nothing.
    fn detect_fields(
        &self,
        doc: DocId,
        progress: Progress<'_>,
    ) -> Result<Vec<NewField>, EngineError> {
        let _ = (doc, progress);
        read_only()
    }

    /// Writes copies of the document, with its unsaved changes, that are filled in with other
    /// values. Copies written before a failure stay.
    fn fill_copies(
        &self,
        doc: DocId,
        copies: Vec<FilledCopy>,
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        let _ = (doc, copies, progress);
        read_only()
    }

    /// Changes a document in memory. Later renders and reads show the change; the file is only
    /// written by [`PdfEngine::save`]. On failure nothing has changed.
    fn apply(&self, doc: DocId, op: EngineOp) -> Result<Applied, EngineError> {
        let _ = (doc, op);
        read_only()
    }

    /// Undoes (or redoes) a change by putting back the objects it replaced. Returns the patch that
    /// reverses this call. Patches must be restored in the opposite order they were made.
    fn restore(&self, doc: DocId, patch: ObjectPatch) -> Result<ObjectPatch, EngineError> {
        let _ = (doc, patch);
        read_only()
    }

    /// Writes unsaved changes to the document's file as an incremental update: the existing bytes
    /// are kept, and the original is replaced only once the new file is complete on disk.
    fn save(&self, doc: DocId) -> Result<(), EngineError> {
        let _ = doc;
        read_only()
    }

    /// Saves the document with its changes as a new file, which the document then belongs to. The
    /// old file stays as it was last saved.
    fn save_as(&self, doc: DocId, path: &Path) -> Result<(), EngineError> {
        let _ = (doc, path);
        read_only()
    }

    /// Writes a new document made of pages of others. An existing file at `target` is replaced.
    fn merge(
        &self,
        parts: &[Part],
        target: &Path,
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        let _ = (parts, target, progress);
        read_only()
    }

    /// Works out how a document would be split, without writing anything.
    fn plan_split(&self, doc: DocId, by: &SplitBy) -> Result<Vec<SplitGroup>, EngineError> {
        let _ = (doc, by);
        read_only()
    }

    /// Writes some of a document's pages, with its unsaved changes, to new files. Files written
    /// before a failure stay.
    fn split(
        &self,
        doc: DocId,
        pieces: &[Piece],
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        let _ = (doc, pieces, progress);
        read_only()
    }

    /// Writes a smaller copy of the document, with its unsaved changes, to `target`. It stays
    /// protected by the same password.
    fn compress(
        &self,
        doc: DocId,
        preset: CompressPreset,
        target: &Path,
        progress: Progress<'_>,
    ) -> Result<Compressed, EngineError> {
        let _ = (doc, preset, target, progress);
        read_only()
    }

    /// The document's unsaved changes, to keep for crash recovery; `None` when there are none.
    fn unsaved_changes(&self, doc: DocId) -> Result<Option<UnsavedChanges>, EngineError> {
        let _ = doc;
        Ok(None)
    }

    /// Brings back changes from [`PdfEngine::unsaved_changes`] into a freshly opened document.
    /// Fails with [`EngineError::ChangedOnDisk`] when they belong to another version of the file.
    fn recover(&self, doc: DocId, changes: UnsavedChanges) -> Result<Applied, EngineError> {
        let _ = (doc, changes);
        read_only()
    }
}
