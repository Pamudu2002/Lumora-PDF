//! Making new files: merging, splitting, extracting pages and compressing. They run as jobs that
//! report progress and can be cancelled.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumora_core::{copy_into_place, free_path};
use lumora_engine::{
    CompressPreset, Compressed, DocId, EngineError, OpenOptions, PageIndex, Part, PartSource,
    Piece, Progress, SplitBy, SplitGroup,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::blocking;
use super::editing::read_limited;
use crate::error::AppError;
use crate::state::AppState;

/// Largest picture accepted as a page.
const MAX_PICTURE_BYTES: u64 = 100 * 1024 * 1024;
/// Shortest time between two progress events.
const PROGRESS_EVERY: Duration = Duration::from_millis(80);

/// How far a job is.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
pub struct JobProgressEvent {
    /// The number the UI gave the job.
    pub job_id: u32,
    /// Steps done.
    pub done: u32,
    /// Steps in total.
    pub total: u32,
}

/// Runs `work` off the UI thread as job `job_id`, passing on its progress.
pub(super) async fn run_job<T, F>(
    app: AppHandle,
    state: &State<'_, AppState>,
    job_id: u32,
    work: F,
) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(Progress<'_>) -> Result<T, EngineError> + Send + 'static,
{
    let job = state.jobs().start(job_id);
    blocking(move || {
        let last_sent = Mutex::new(None::<Instant>);
        let report = |done: u32, total: u32| {
            let mut last = last_sent.lock().unwrap_or_else(|e| e.into_inner());
            if last.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
                *last = Some(Instant::now());
                let event = JobProgressEvent {
                    job_id,
                    done,
                    total,
                };
                if let Err(err) = event.emit(&app) {
                    tracing::warn!(%err, "could not send job progress");
                }
            }
            !job.token().is_cancelled()
        };
        work(&report).map_err(AppError::from)
    })
    .await
}

/// Stops a job. The command that started it then fails with `cancelled`.
#[tauri::command]
#[specta::specta]
pub fn cancel_job(state: State<'_, AppState>, job_id: u32) {
    state.jobs().cancel(job_id);
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ["png", "jpg", "jpeg"]
            .iter()
            .any(|kind| ext.eq_ignore_ascii_case(kind))
    })
}

/// What a file that can be merged or inserted holds.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileSummary {
    /// Its pages; one for a picture.
    pub page_count: u32,
    /// True for a picture.
    pub is_picture: bool,
    /// Its size in bytes.
    pub file_size: f64,
}

/// Looks into a PDF or picture file without opening it in a tab. Fails with `passwordRequired` or
/// `wrongPassword` for protected files.
#[tauri::command]
#[specta::specta]
pub async fn inspect_file(
    state: State<'_, AppState>,
    path: String,
    password: Option<String>,
) -> Result<FileSummary, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || {
        let file = PathBuf::from(&path);
        let is_picture = is_picture(&file);
        let page_count = if is_picture {
            lumora_engine::picture_size(&read_limited(&path, MAX_PICTURE_BYTES)?)?;
            1
        } else {
            let (doc, info) = engine.open(&file, OpenOptions { password })?;
            engine.close(doc)?;
            info.page_count
        };
        let file_size = std::fs::metadata(&file).map_or(0.0, |meta| meta.len() as f64);
        Ok(FileSummary {
            page_count,
            is_picture,
            file_size,
        })
    })
    .await
}

/// A file or open document to merge.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MergeSource {
    /// An open document, with its unsaved changes.
    Open {
        /// The document.
        doc_id: DocId,
    },
    /// A PDF or picture file.
    File {
        /// Where it is.
        path: String,
        /// Its password, if it needs one.
        password: Option<String>,
    },
}

/// A part of a merged document.
#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct MergePart {
    /// Where its pages come from.
    pub source: MergeSource,
    /// The bookmark that leads to it.
    pub bookmark: Option<String>,
}

impl From<MergePart> for Part {
    fn from(MergePart { source, bookmark }: MergePart) -> Self {
        let source = match source {
            MergeSource::Open { doc_id } => PartSource::Open(doc_id),
            MergeSource::File { path, password } => {
                let path = PathBuf::from(path);
                if is_picture(&path) {
                    PartSource::Picture(path)
                } else {
                    PartSource::Pdf { path, password }
                }
            }
        };
        Self {
            source,
            pages: None,
            bookmark,
        }
    }
}

/// Puts files together as one new PDF.
#[tauri::command]
#[specta::specta]
pub async fn merge_files(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    parts: Vec<MergePart>,
    target: String,
) -> Result<(), AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    let parts: Vec<Part> = parts.into_iter().map(Part::from).collect();
    run_job(app, &state, job_id, move |progress| {
        engine.merge(&parts, Path::new(&target), progress)
    })
    .await
}

/// Writes pages of a document, in the given order, to a new PDF.
#[tauri::command]
#[specta::specta]
pub async fn extract_pages(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    doc_id: DocId,
    pages: Vec<PageIndex>,
    target: String,
) -> Result<(), AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    let target = PathBuf::from(target);
    run_job(app, &state, job_id, move |progress| {
        engine.split(doc_id, &[Piece { pages, target }], progress)
    })
    .await
}

/// The files a document would be split into.
#[tauri::command]
#[specta::specta]
pub async fn plan_split(
    state: State<'_, AppState>,
    doc_id: DocId,
    by: SplitBy,
) -> Result<Vec<SplitGroup>, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || engine.plan_split(doc_id, &by).map_err(AppError::from)).await
}

/// One file of a split.
#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct SplitFile {
    /// Its pages.
    pub pages: Vec<PageIndex>,
    /// Its name, without the extension. Lumora adjusts names that a file has already.
    pub name: String,
}

/// Splits a document into new files in `folder`. Existing files are never replaced. Returns the
/// new files.
#[tauri::command]
#[specta::specta]
pub async fn split_document(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    doc_id: DocId,
    files: Vec<SplitFile>,
    folder: String,
) -> Result<Vec<String>, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    run_job(app, &state, job_id, move |progress| {
        let mut targets: Vec<PathBuf> = Vec::with_capacity(files.len());
        let mut pieces = Vec::with_capacity(files.len());
        for file in files {
            let target = free_path(Path::new(&folder), &file.name, &targets);
            targets.push(target.clone());
            pieces.push(Piece {
                pages: file.pages,
                target,
            });
        }
        engine.split(doc_id, &pieces, progress)?;
        Ok(targets
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect())
    })
    .await
}

/// Makes a smaller copy of a document and keeps it until [`save_compressed`] or
/// [`discard_compressed`].
#[tauri::command]
#[specta::specta]
pub async fn compress_document(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    doc_id: DocId,
    preset: CompressPreset,
) -> Result<Compressed, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    let target = compressed_file(&state, doc_id)?;
    run_job(app, &state, job_id, move |progress| {
        if let Some(folder) = target.parent() {
            std::fs::create_dir_all(folder).map_err(|e| EngineError::Save(e.to_string()))?;
        }
        engine.compress(doc_id, preset, &target, progress)
    })
    .await
}

/// Saves the smaller copy where the user wants it.
#[tauri::command]
#[specta::specta]
pub async fn save_compressed(
    state: State<'_, AppState>,
    doc_id: DocId,
    target: String,
) -> Result<(), AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    let from = compressed_file(&state, doc_id)?;
    blocking(move || {
        let target = Path::new(&target);
        if documents.is_open(target) {
            return Err(EngineError::Save("the file is open in Lumora".into()).into());
        }
        copy_into_place(&from, target)?;
        remove(&from);
        Ok(())
    })
    .await
}

/// Deletes the smaller copy.
#[tauri::command]
#[specta::specta]
pub async fn discard_compressed(state: State<'_, AppState>, doc_id: DocId) -> Result<(), AppError> {
    let file = compressed_file(&state, doc_id)?;
    blocking(move || {
        remove(&file);
        Ok(())
    })
    .await
}

fn compressed_file(state: &State<'_, AppState>, doc_id: DocId) -> Result<PathBuf, AppError> {
    state
        .compressed_folder()
        .map(|folder| folder.join(format!("{doc_id}.pdf")))
        .ok_or_else(|| EngineError::Save("there is no folder for temporary files".into()).into())
}

fn remove(file: &Path) {
    if let Err(err) = std::fs::remove_file(file)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%err, "could not remove a compressed copy");
    }
}
