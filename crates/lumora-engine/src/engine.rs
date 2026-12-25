//! The engine trait: the only API the rest of Lumora uses to reach a PDF engine.

use std::path::Path;
use std::sync::Arc;

use crate::annotation::{Annotation, EngineOp};
use crate::content::{DocProperties, OutlineItem, PageLink, PageText, SearchHit, SearchOptions};
use crate::edit::ObjectPatch;
use crate::error::EngineError;
use crate::types::{DocId, DocInfo, OpenOptions, PageIndex, PageSize, RgbaImage, TileRequest};

/// Asked just before a queued tile is rendered; returning `false` skips it (the page scrolled out
/// of view), and the render fails with [`EngineError::Cancelled`].
pub type StillNeeded = Arc<dyn Fn() -> bool + Send + Sync>;

/// The outcome of a change.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The annotation that was added, changed or removed.
    pub annotation: String,
    /// Undoes the change when given to [`PdfEngine::restore`].
    pub undo: ObjectPatch,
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
}
