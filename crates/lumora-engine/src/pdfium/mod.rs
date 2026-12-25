//! [`PdfiumEngine`]: the PDFium-backed engine, running as an actor on one worker thread.

mod appended;
mod extract;
mod save;
mod shapes;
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
use crate::edit::{
    Assembly, EditState, ObjectPatch, Source, compress, detect_fields, io_error, number_names,
    parse_unlocked, plan, write_document, write_form_data,
};
use crate::engine::{Applied, PdfEngine, StillNeeded, UnsavedChanges};
use crate::error::EngineError;
use crate::form::{FilledCopy, Form, FormDataFormat, FormOp, NewField};
use crate::pages::{
    CompressPreset, Compressed, Part, PartSource, Piece, Progress, SplitBy, SplitGroup,
};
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

impl DocFile {
    fn name(&self) -> String {
        let name = self.path.file_name();
        name.map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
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

    /// Makes PDFium show the file with the current changes. `pages` tells that they are about
    /// pages.
    fn show_changes(&self, doc: DocId, file: &mut DocFile, pages: bool) -> Result<(), EngineError> {
        let Some(state) = &mut file.edit else {
            return Ok(());
        };
        state.check_unchanged_on_disk()?;
        let (path, password) = (file.path.clone(), file.password.clone());
        let (base_len, tail) = (state.base_len(), state.appended_bytes()?);
        let page_count = state.page_count();
        let sizes = self.call(Lane::Query, move |w| {
            let new = w.load_appended(&path, password.as_deref(), base_len, tail)?;
            w.show(doc, new, page_count, pages)
        })?;
        if let Some(sizes) = sizes {
            state.set_sizes(sizes);
        }
        Ok(())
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

    /// The bytes of a document as it is now, with its unsaved changes, and its password.
    fn bytes(&self, doc: DocId) -> Result<(Vec<u8>, Option<String>), EngineError> {
        let file = self.file(doc)?;
        let file = lock(&file);
        let mut bytes = std::fs::read(&file.path).map_err(io_error)?;
        if let Some(state) = &file.edit {
            state.check_unchanged_on_disk()?;
            bytes.extend(state.appended_bytes()?);
        }
        Ok((bytes, file.password.clone()))
    }

    /// A document as it is now, with its unsaved changes, for copying from it.
    fn source(&self, doc: DocId) -> Result<Source, EngineError> {
        let (bytes, password) = self.bytes(doc)?;
        let source = Source::parse(&bytes, password.as_deref())?;
        complete(source, self.page_sizes(doc)?.len())
    }

    /// Writes a new document to `target`, once it is complete and PDFium can open it.
    fn write_new(
        &self,
        write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
        page_count: usize,
        password: Option<String>,
        target: &Path,
    ) -> Result<(), EngineError> {
        let open = lock(&self.files)
            .values()
            .any(|file| lock(file).path == target);
        if open {
            return Err(EngineError::Save("the file is open in Lumora".into()));
        }
        let temp = save::write_new(target, write)?;
        let path = temp.path().to_path_buf();
        let written = self.call(Lane::Query, move |w| {
            w.count_pages(&path, password.as_deref())
        })?;
        if written != page_count {
            return Err(EngineError::Save("the new file is incomplete".into()));
        }
        temp.replace(target)
    }

    fn write_assembly(&self, assembly: Assembly, target: &Path) -> Result<(), EngineError> {
        let page_count = assembly.page_count();
        let mut document = assembly.finish()?;
        let write = |file: &mut std::fs::File| write_document(&mut document, file);
        self.write_new(write, page_count, None, target)
    }

    /// Reads a PDF file for copying from it.
    fn source_file(&self, path: &Path, password: Option<&str>) -> Result<Source, EngineError> {
        let source = Source::parse(&std::fs::read(path).map_err(io_error)?, password)?;
        let (path, password) = (path.to_path_buf(), password.map(str::to_string));
        let shown = self.call(Lane::Query, move |w| {
            w.count_pages(&path, password.as_deref())
        })?;
        complete(source, shown)
    }

    /// Swaps in `patch` and shows the result; puts everything back if PDFium can't open it.
    fn swap_and_show(
        &self,
        doc: DocId,
        file: &mut DocFile,
        patch: ObjectPatch,
    ) -> Result<ObjectPatch, EngineError> {
        let undo = self.edit_state(doc, file)?.swap(patch);
        if let Err(err) = self.show_changes(doc, file, undo.changes_pages()) {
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
        let name = file.name();
        Ok(self.edit_state(doc, &mut file)?.export_xfdf(&name))
    }

    fn form(&self, doc: DocId) -> Result<Form, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        Ok(self.edit_state(doc, &mut file)?.form())
    }

    fn export_form(&self, doc: DocId, format: FormDataFormat) -> Result<Vec<u8>, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let name = file.name();
        write_form_data(&self.edit_state(doc, &mut file)?.form(), format, &name)
    }

    fn detect_fields(
        &self,
        doc: DocId,
        progress: Progress<'_>,
    ) -> Result<Vec<NewField>, EngineError> {
        let form = self.form(doc)?;
        let sizes = self.page_sizes(doc)?;
        let total = sizes.len() as u32;
        let mut fields = Vec::new();
        for (page, size) in sizes.into_iter().enumerate() {
            let page = page as PageIndex;
            step(progress, page, total)?;
            let mut shapes = self.call(Lane::Query, move |w| w.shapes(doc, page))?;
            shapes.text = self.page_text(doc, page)?.runs;
            let widgets = form.fields.iter().flat_map(|field| &field.widgets);
            let taken: Vec<Rect> = widgets.filter(|w| w.page == page).map(|w| w.rect).collect();
            fields.extend(detect_fields(page, size, &shapes, &taken));
        }
        number_names(&mut fields);
        progress(total, total);
        Ok(fields)
    }

    fn fill_copies(
        &self,
        doc: DocId,
        copies: Vec<FilledCopy>,
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        let total = copies.len() as u32;
        step(progress, 0, total)?;
        let file = self.file(doc)?;
        let page_count = self.page_sizes(doc)?.len();
        // Works on a copy of the document as it is now, so it can be changed in the meantime.
        let (original, password, mut state) = {
            let mut file = lock(&file);
            let original = std::fs::read(&file.path).map_err(io_error)?;
            let state = self.edit_state(doc, &mut file)?;
            state.check_unchanged_on_disk()?;
            let state = state.snapshot();
            (original, file.password.clone(), state)
        };
        for (done, copy) in copies.into_iter().enumerate() {
            step(progress, done as u32, total)?;
            let applied = state.apply(EngineOp::Form(FormOp::Import(copy.data)))?;
            let tail = state.appended_bytes()?;
            state.swap(applied.undo);
            let write = |file: &mut std::fs::File| {
                std::io::Write::write_all(file, &original)?;
                std::io::Write::write_all(file, &tail)
            };
            self.write_new(write, page_count, password.clone(), &copy.target)?;
        }
        progress(total, total);
        Ok(())
    }

    fn apply(&self, doc: DocId, op: EngineOp) -> Result<Applied, EngineError> {
        let file = self.file(doc)?;
        let mut file = lock(&file);
        let applied = self.edit_state(doc, &mut file)?.apply(op)?;
        if let Err(err) = self.show_changes(doc, &mut file, applied.undo.changes_pages()) {
            self.edit_state(doc, &mut file)?.swap(applied.undo);
            return Err(err);
        }
        Ok(applied)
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

    fn merge(
        &self,
        parts: &[Part],
        target: &Path,
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        if parts.is_empty() {
            return Err(EngineError::InvalidRequest("nothing to merge".into()));
        }
        // Writing the result takes about as long as reading a few files; one step stands for it.
        let total = parts.len() as u32 + 1;
        let mut assembly = Assembly::new()?;
        for (done, part) in parts.iter().enumerate() {
            step(progress, done as u32, total)?;
            let (pages, bookmark) = (part.pages.as_deref(), part.bookmark.as_deref());
            match &part.source {
                PartSource::Open(doc) => {
                    assembly.add_pages(&self.source(*doc)?, pages, bookmark)?;
                }
                PartSource::Pdf { path, password } => {
                    let source = self.source_file(path, password.as_deref())?;
                    assembly.add_pages(&source, pages, bookmark)?;
                }
                PartSource::Picture(path) => {
                    let bytes = std::fs::read(path).map_err(io_error)?;
                    assembly.add_picture(&bytes, bookmark)?;
                }
            }
        }
        step(progress, total - 1, total)?;
        self.write_assembly(assembly, target)?;
        progress(total, total);
        Ok(())
    }

    fn plan_split(&self, doc: DocId, by: &SplitBy) -> Result<Vec<SplitGroup>, EngineError> {
        plan(&self.source(doc)?, by)
    }

    fn split(
        &self,
        doc: DocId,
        pieces: &[Piece],
        progress: Progress<'_>,
    ) -> Result<(), EngineError> {
        let total = pieces.len() as u32;
        step(progress, 0, total)?;
        let source = self.source(doc)?;
        for (done, piece) in pieces.iter().enumerate() {
            step(progress, done as u32, total)?;
            let mut assembly = Assembly::new()?;
            assembly.add_pages(&source, Some(&piece.pages), None)?;
            self.write_assembly(assembly, &piece.target)?;
        }
        progress(total, total);
        Ok(())
    }

    fn compress(
        &self,
        doc: DocId,
        preset: CompressPreset,
        target: &Path,
        progress: Progress<'_>,
    ) -> Result<Compressed, EngineError> {
        step(progress, 0, 1)?;
        let (original, password) = self.bytes(doc)?;
        let mut document = parse_unlocked(&original, password.as_deref())?;
        let encryption = document.encryption_state.clone();
        let reduced = compress(&mut document, preset, progress)?;
        if let Some(state) = &encryption {
            document
                .encrypt(state)
                .map_err(|e| EngineError::NotEditable(format!("could not encrypt: {e}")))?;
        }
        let mut bytes = Vec::new();
        write_document(&mut document, &mut bytes).map_err(|e| EngineError::Save(e.to_string()))?;
        drop(document);
        let size = |bytes: &[u8]| u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let smaller = bytes.len() < original.len();
        let result = Compressed {
            before: size(&original),
            after: size(if smaller { &bytes } else { &original }),
            pictures: if smaller { reduced.pictures } else { 0 },
            fonts: if smaller { reduced.fonts } else { 0 },
            signatures: if smaller { reduced.signatures } else { 0 },
        };
        let best = if smaller { bytes } else { original };
        let page_count = self.page_sizes(doc)?.len();
        let write = |file: &mut std::fs::File| std::io::Write::write_all(file, &best);
        self.write_new(write, page_count, password, target)?;
        Ok(result)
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
        Ok(Applied {
            annotations,
            pages: None,
            undo,
        })
    }
}

/// Makes sure that no page goes missing: in damaged files the parser can find fewer pages than
/// PDFium shows.
fn complete(source: Source, shown: usize) -> Result<Source, EngineError> {
    if source.page_count() == shown {
        Ok(source)
    } else {
        Err(EngineError::NotEditable("the page tree is damaged".into()))
    }
}

/// Reports progress; fails when the caller wants to stop.
fn step(progress: Progress<'_>, done: u32, total: u32) -> Result<(), EngineError> {
    if progress(done, total) {
        Ok(())
    } else {
        Err(EngineError::Cancelled)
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
