//! [`PdfiumEngine`]: the PDFium-backed engine, running as an actor on one worker thread.

mod appended;
mod extract;
mod save;
mod worker;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::JoinHandle;

use crossbeam_channel::Sender;

use crate::annotation::{Annotation, EngineOp};
use crate::content::{
    DocProperties, OutlineItem, PageLink, PageText, Rect, SearchHit, SearchOptions,
};
use crate::edit::{EditState, ObjectPatch};
use crate::engine::{Applied, PdfEngine, StillNeeded, UnsavedChanges};
use crate::error::EngineError;
use crate::types::{DocId, DocInfo, OpenOptions, PageIndex, PageSize, RgbaImage, TileRequest};
use worker::{Job, Worker};

/// Where to load the PDFium shared library from.
#[derive(Debug, Clone)]
pub enum PdfiumLibrary {
    /// A specific file, e.g. the bundled `resources/pdfium/pdfium.dll`.
    Path(PathBuf),
    /// The platform's default library search path.
    System,
}

/// Request priority. The worker always serves a higher lane first (plan section 3.2).
#[derive(Debug, Clone, Copy)]
enum Lane {
    /// Tiles for visible pages.
    Render = 0,
    /// UI queries: open, close, sizes, thumbnails.
    Query = 1,
}

/// The PDFium engine. Cheap to share behind an `Arc`; every call is forwarded to the worker thread
/// that owns PDFium and all open documents, and blocks until it replies.
///
/// Dropping the engine stops the worker and closes every document.
pub struct PdfiumEngine {
    lanes: Option<[Sender<Job>; 2]>,
    /// Editing state per document. Kept off the worker thread: parsing a large file for editing
    /// must not hold up rendering.
    files: Mutex<HashMap<DocId, Arc<Mutex<DocFile>>>>,
    thread: Option<JoinHandle<()>>,
}

/// What it takes to edit an open document. The password stays in memory only while it is open.
struct DocFile {
    path: PathBuf,
    password: Option<String>,
    /// Parsed on first use.
    edit: Option<EditState>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl PdfiumEngine {
    /// Starts the worker thread and loads PDFium on it. Fails if the library can't be loaded.
    pub fn start(library: PdfiumLibrary) -> Result<Self, EngineError> {
        let (render_tx, render_rx) = crossbeam_channel::unbounded::<Job>();
        let (query_tx, query_rx) = crossbeam_channel::unbounded::<Job>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), EngineError>>(1);

        let thread = std::thread::Builder::new()
            .name("lumora-engine".into())
            .spawn(move || worker::run(library, ready_tx, render_rx, query_rx))
            .map_err(|e| EngineError::Internal(format!("could not start engine thread: {e}")))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                lanes: Some([render_tx, query_tx]),
                files: Mutex::new(HashMap::new()),
                thread: Some(thread),
            }),
            Ok(Err(err)) => {
                let _ = thread.join();
                Err(err)
            }
            Err(_) => {
                let _ = thread.join();
                Err(EngineError::WorkerStopped)
            }
        }
    }

    /// Runs `f` on the worker thread and waits for its result. A panic inside `f` is caught and
    /// returned as [`EngineError::Internal`]; the worker keeps running.
    fn call<R, F>(&self, lane: Lane, f: F) -> Result<R, EngineError>
    where
        R: Send + 'static,
        F: for<'p> FnOnce(&mut Worker<'p>) -> Result<R, EngineError> + Send + 'static,
    {
        let lanes = self.lanes.as_ref().ok_or(EngineError::WorkerStopped)?;
        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<R, EngineError>>(1);
        let job: Job = Box::new(move |worker: &mut Worker<'_>| {
            let result = catch_unwind(AssertUnwindSafe(|| f(worker))).unwrap_or_else(|panic| {
                let msg = panic_message(panic.as_ref());
                tracing::error!(%msg, "engine request panicked");
                Err(EngineError::Internal(format!(
                    "engine request panicked: {msg}"
                )))
            });
            // The caller may have given up waiting; that's fine.
            let _ = reply_tx.send(result);
        });
        lanes[lane as usize]
            .send(job)
            .map_err(|_| EngineError::WorkerStopped)?;
        reply_rx.recv().map_err(|_| EngineError::WorkerStopped)?
    }
}

impl PdfiumEngine {
    fn file(&self, doc: DocId) -> Result<Arc<Mutex<DocFile>>, EngineError> {
        lock(&self.files)
            .get(&doc)
            .cloned()
            .ok_or(EngineError::UnknownDocument(doc))
    }

    /// The document's editing state, parsing the file on first use.
    fn edit_state<'f>(
        &self,
        doc: DocId,
        file: &'f mut DocFile,
    ) -> Result<&'f mut EditState, EngineError> {
        if file.edit.is_none() {
            let sizes = self.page_sizes(doc)?;
            let state = EditState::load(&file.path, file.password.as_deref(), sizes)?;
            file.edit = Some(state);
        }
        file.edit
            .as_mut()
            .ok_or_else(|| EngineError::Internal("the editing state is missing".into()))
    }

    /// Makes PDFium show the file with the current changes.
    fn show_changes(&self, doc: DocId, file: &DocFile) -> Result<(), EngineError> {
        let Some(state) = &file.edit else {
            return Ok(());
        };
        state.check_unchanged_on_disk()?;
        let (path, password) = (file.path.clone(), file.password.clone());
        let (base_len, tail) = (state.base_len(), state.appended_bytes()?);
        self.call(Lane::Query, move |w| {
            w.reload(doc, &path, password.as_deref(), base_len, tail)
        })
    }

    /// Writes the document with its changes to `path` and makes that its file.
    fn write_to(&self, doc: DocId, file: &mut DocFile, path: &Path) -> Result<(), EngineError> {
        let state = file
            .edit
            .as_mut()
            .ok_or_else(|| EngineError::Internal("the editing state is missing".into()))?;
        state.check_unchanged_on_disk()?;
        let (base_len, tail) = (state.base_len(), state.appended_bytes()?);
        let temp = save::write_temp(&file.path, path, base_len, &tail)?;
        let (original, password) = (file.path.clone(), file.password.clone());
        let target = path.to_path_buf();
        self.call(Lane::Query, move |w| {
            w.replace_file(
                doc,
                &original,
                &target,
                password.as_deref(),
                temp,
                base_len,
                tail,
            )
        })?;
        file.path = path.to_path_buf();
        state.mark_saved(path)
    }

    /// Swaps in `patch` and shows the result; puts everything back if PDFium can't open it.
    fn swap_and_show(
        &self,
        doc: DocId,
        file: &mut DocFile,
        patch: ObjectPatch,
    ) -> Result<ObjectPatch, EngineError> {
        let undo = self.edit_state(doc, file)?.swap(patch);
        if let Err(err) = self.show_changes(doc, file) {
            self.edit_state(doc, file)?.swap(undo);
            return Err(err);
        }
        Ok(undo)
    }
}

impl PdfEngine for PdfiumEngine {
    fn open(&self, path: &Path, opts: OpenOptions) -> Result<(DocId, DocInfo), EngineError> {
        let path = path.to_path_buf();
        let file = DocFile {
            path: path.clone(),
            password: opts.password.clone(),
            edit: None,
        };
        let (doc, info) = self.call(Lane::Query, move |w| w.open(&path, opts))?;
        lock(&self.files).insert(doc, Arc::new(Mutex::new(file)));
        Ok((doc, info))
    }

    fn close(&self, doc: DocId) -> Result<(), EngineError> {
        lock(&self.files).remove(&doc);
        self.call(Lane::Query, move |w| w.close(doc))
    }

    fn page_sizes(&self, doc: DocId) -> Result<Vec<PageSize>, EngineError> {
        self.call(Lane::Query, move |w| w.page_sizes(doc))
    }

    fn render_tile(&self, req: TileRequest) -> Result<RgbaImage, EngineError> {
        self.call(Lane::Render, move |w| w.render_tile(req))
    }

    fn render_thumbnail(
        &self,
        doc: DocId,
        page: PageIndex,
        max_px: u32,
    ) -> Result<RgbaImage, EngineError> {
        self.call(Lane::Query, move |w| w.render_thumbnail(doc, page, max_px))
    }

    fn render_page(
        &self,
        doc: DocId,
        page: PageIndex,
        scale: f32,
    ) -> Result<RgbaImage, EngineError> {
        self.call(Lane::Render, move |w| w.render_page(doc, page, scale))
    }

    fn render_tile_if(
        &self,
        req: TileRequest,
        still_needed: StillNeeded,
    ) -> Result<RgbaImage, EngineError> {
        if !still_needed() {
            return Err(EngineError::Cancelled);
        }
        // Checked again on the worker: the tile may have waited behind others while the user
        // scrolled on.
        self.call(Lane::Render, move |w| {
            if still_needed() {
                w.render_tile(req)
            } else {
                Err(EngineError::Cancelled)
            }
        })
    }

    fn page_text(&self, doc: DocId, page: PageIndex) -> Result<PageText, EngineError> {
        self.call(Lane::Query, move |w| w.page_text(doc, page))
    }

    fn search_page(
        &self,
        doc: DocId,
        page: PageIndex,
        query: &str,
        opts: SearchOptions,
    ) -> Result<Vec<SearchHit>, EngineError> {
        let query = query.to_string();
        self.call(Lane::Query, move |w| w.search_page(doc, page, &query, opts))
    }

    fn outline(&self, doc: DocId) -> Result<Vec<OutlineItem>, EngineError> {
        self.call(Lane::Query, move |w| w.outline(doc))
    }

    fn page_links(&self, doc: DocId, page: PageIndex) -> Result<Vec<PageLink>, EngineError> {
        self.call(Lane::Query, move |w| w.page_links(doc, page))
    }

    fn properties(&self, doc: DocId) -> Result<DocProperties, EngineError> {
        self.call(Lane::Query, move |w| w.properties(doc))
    }

    fn annotations(&self, doc: DocId, page: PageIndex) -> Result<Vec<Annotation>, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        Ok(self.edit_state(doc, &mut file)?.annotations(page))
    }

    fn all_annotations(&self, doc: DocId) -> Result<Vec<Annotation>, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        Ok(self.edit_state(doc, &mut file)?.all_annotations())
    }

    fn text_under(
        &self,
        doc: DocId,
        page: PageIndex,
        rects: &[Rect],
    ) -> Result<String, EngineError> {
        let areas = {
            let file = self.file(doc)?;
            let mut file = lock(&file);
            self.edit_state(doc, &mut file)?.page_areas(page, rects)?
        };
        self.call(Lane::Query, move |w| w.text_inside(doc, page, &areas))
    }

    fn export_xfdf(&self, doc: DocId) -> Result<String, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let name = file
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(self.edit_state(doc, &mut file)?.export_xfdf(&name))
    }

    fn apply(&self, doc: DocId, op: EngineOp) -> Result<Applied, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let (annotations, undo) = self.edit_state(doc, &mut file)?.apply(op)?;
        if let Err(err) = self.show_changes(doc, &file) {
            self.edit_state(doc, &mut file)?.swap(undo);
            return Err(err);
        }
        Ok(Applied { annotations, undo })
    }

    fn restore(&self, doc: DocId, patch: ObjectPatch) -> Result<ObjectPatch, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        self.swap_and_show(doc, &mut file, patch)
    }

    fn save(&self, doc: DocId) -> Result<(), EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let Some(state) = &file.edit else {
            return Ok(());
        };
        if state.appended_bytes()?.is_empty() {
            return state.check_unchanged_on_disk();
        }
        let path = file.path.clone();
        self.write_to(doc, &mut file, &path)
    }

    fn save_as(&self, doc: DocId, path: &Path) -> Result<(), EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        self.edit_state(doc, &mut file)?;
        self.write_to(doc, &mut file, path)
    }

    fn unsaved_changes(&self, doc: DocId) -> Result<Option<UnsavedChanges>, EngineError> {
        let file = self.file(doc)?;
        let file = lock(&file);
        file.edit.as_ref().map_or(Ok(None), EditState::unsaved)
    }

    fn recover(&self, doc: DocId, changes: UnsavedChanges) -> Result<Applied, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let password = file.password.clone();
        let patch = self
            .edit_state(doc, &mut file)?
            .recovered(&changes, password.as_deref())?;
        let annotations = vec!["recovered".to_string()];
        let undo = self.swap_and_show(doc, &mut file, patch)?;
        Ok(Applied { annotations, undo })
    }
}

impl Drop for PdfiumEngine {
    fn drop(&mut self) {
        // Closing the channels ends the worker loop; it then drops every document and PDFium.
        self.lanes = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = panic.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}
