//! Annotating documents: reading and changing annotations, undo, redo and save.

use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use lumora_core::{Comment, CommentFormat, DocSummary, EditStatus};
use lumora_engine::{
    Annotation, AnnotationChanges, DocId, EngineError, EngineOp, NewAnnotation, PageIndex, Rect,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::state::AppState;

/// Largest picture accepted as a stamp.
const MAX_PICTURE_BYTES: u64 = 20 * 1024 * 1024;
/// Largest XFDF file accepted.
const MAX_XFDF_BYTES: u64 = 50 * 1024 * 1024;

/// The outcome of a change to annotations.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditOutcome {
    /// The annotations that were added, changed or removed. Empty when nothing changed.
    pub annotations: Vec<String>,
    /// The document's state after the change.
    pub status: EditStatus,
}

pub(super) async fn edit(
    state: State<'_, AppState>,
    doc_id: DocId,
    op: EngineOp,
) -> Result<EditOutcome, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || {
        let (annotations, status) = documents.edit(doc_id, op)?;
        Ok(EditOutcome {
            annotations,
            status,
        })
    })
    .await
}

/// The annotations on one page.
#[tauri::command]
#[specta::specta]
pub async fn get_annotations(
    state: State<'_, AppState>,
    doc_id: DocId,
    page: PageIndex,
) -> Result<Vec<Annotation>, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || engine.annotations(doc_id, page).map_err(AppError::from)).await
}

/// One change to a document's annotations.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AnnotationEdit {
    /// Adds an annotation.
    Add {
        /// The page.
        page: PageIndex,
        /// What to add.
        annotation: NewAnnotation,
        /// For a stamp: the picture file it shows.
        image_path: Option<String>,
    },
    /// Changes an annotation.
    Update {
        /// The page it is on.
        page: PageIndex,
        /// Its id.
        id: String,
        /// What to change.
        changes: AnnotationChanges,
    },
    /// Deletes an annotation with its popup and replies.
    Delete {
        /// The page it is on.
        page: PageIndex,
        /// Its id.
        id: String,
    },
}

impl AnnotationEdit {
    fn into_op(self) -> Result<EngineOp, AppError> {
        Ok(match self {
            Self::Add {
                page,
                annotation,
                image_path,
            } => EngineOp::AddAnnotation {
                page,
                annotation,
                image: image_path.map(|p| read_picture(&p)).transpose()?,
            },
            Self::Update { page, id, changes } => EngineOp::UpdateAnnotation { page, id, changes },
            Self::Delete { page, id } => EngineOp::DeleteAnnotation { page, id },
        })
    }
}

/// Reads a picture file, refusing anything too large to be one.
fn read_picture(path: &str) -> Result<Vec<u8>, AppError> {
    read_limited(path, MAX_PICTURE_BYTES)
}

/// Reads a file, refusing one that is larger than `limit` bytes.
pub(super) fn read_limited(path: &str, limit: u64) -> Result<Vec<u8>, AppError> {
    let failed = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => AppError::from(EngineError::FileNotFound),
        _ => EngineError::Io(e.to_string()).into(),
    };
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(failed)?;
    if bytes.len() as u64 > limit {
        return Err(EngineError::InvalidRequest("the file is too large".into()).into());
    }
    Ok(bytes)
}

/// The size of a PNG or JPEG file in pixels.
#[derive(Debug, Clone, Copy, Serialize, specta::Type)]
pub struct PictureSize {
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// Checks that a file is a picture that can be used as a stamp, and returns its size.
#[tauri::command]
#[specta::specta]
pub async fn get_picture_size(path: String) -> Result<PictureSize, AppError> {
    blocking(move || {
        let (width, height) = lumora_engine::picture_size(&read_picture(&path)?)?;
        Ok(PictureSize { width, height })
    })
    .await
}

/// Adds, changes and deletes annotations: all of `edits` as one step for undo, or none of them.
#[tauri::command]
#[specta::specta]
pub async fn edit_annotations(
    state: State<'_, AppState>,
    doc_id: DocId,
    edits: Vec<AnnotationEdit>,
) -> Result<EditOutcome, AppError> {
    let ops = blocking(move || edits.into_iter().map(AnnotationEdit::into_op).collect()).await?;
    edit(state, doc_id, EngineOp::Batch(ops)).await
}

/// Every comment in the document with its replies, status and the text it marks.
#[tauri::command]
#[specta::specta]
pub async fn get_comments(
    state: State<'_, AppState>,
    doc_id: DocId,
) -> Result<Vec<Comment>, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || documents.comments(doc_id).map_err(AppError::from)).await
}

/// The text under some areas of a page, to copy what an annotation marks.
#[tauri::command]
#[specta::specta]
pub async fn get_text_under(
    state: State<'_, AppState>,
    doc_id: DocId,
    page: PageIndex,
    rects: Vec<Rect>,
) -> Result<String, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || {
        engine
            .text_under(doc_id, page, &rects)
            .map_err(AppError::from)
    })
    .await
}

/// Writes the document's comments to a file the user picked.
#[tauri::command]
#[specta::specta]
pub async fn export_comments(
    state: State<'_, AppState>,
    doc_id: DocId,
    path: String,
    format: CommentFormat,
) -> Result<(), AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || {
        let text = documents.export_comments(doc_id, format)?;
        std::fs::write(&path, text).map_err(|e| EngineError::Save(e.to_string()).into())
    })
    .await
}

/// Adds the comments of an XFDF file, skipping ones the document already has.
#[tauri::command]
#[specta::specta]
pub async fn import_comments(
    state: State<'_, AppState>,
    doc_id: DocId,
    path: String,
) -> Result<EditOutcome, AppError> {
    let xfdf = blocking(move || {
        String::from_utf8(read_limited(&path, MAX_XFDF_BYTES)?)
            .map_err(|_| EngineError::InvalidRequest("the file isn't XFDF text".into()).into())
    })
    .await?;
    edit(state, doc_id, EngineOp::ImportXfdf { xfdf }).await
}

/// Undoes the last change.
#[tauri::command]
#[specta::specta]
pub async fn undo_edit(state: State<'_, AppState>, doc_id: DocId) -> Result<EditStatus, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || documents.undo(doc_id).map_err(AppError::from)).await
}

/// Makes the last undone change again.
#[tauri::command]
#[specta::specta]
pub async fn redo_edit(state: State<'_, AppState>, doc_id: DocId) -> Result<EditStatus, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || documents.redo(doc_id).map_err(AppError::from)).await
}

/// Saves the document's changes to its file.
#[tauri::command]
#[specta::specta]
pub async fn save_document(
    state: State<'_, AppState>,
    doc_id: DocId,
) -> Result<EditStatus, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    let journal = state.journal();
    blocking(move || {
        let status = documents.save(doc_id)?;
        if let Some(journal) = journal {
            journal.forget(doc_id);
        }
        Ok(status)
    })
    .await
}

/// A document saved as a new file.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SavedAs {
    /// The document, with its new path and name.
    pub document: DocSummary,
    /// Its state after saving.
    pub status: EditStatus,
}

/// Saves the document with its changes as a new file, which it belongs to from then on.
#[tauri::command]
#[specta::specta]
pub async fn save_document_as(
    state: State<'_, AppState>,
    doc_id: DocId,
    path: String,
) -> Result<SavedAs, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    let (journal, store) = (state.journal(), state.store());
    blocking(move || {
        let status = documents.save_as(doc_id, Path::new(&path))?;
        if let Some(journal) = journal {
            journal.forget(doc_id);
        }
        let document = documents
            .summary(doc_id)
            .ok_or(EngineError::UnknownDocument(doc_id))?;
        if let Some(store) = store
            && let Err(err) =
                store.record_open(&path, &document.file_name, document.info.page_count)
        {
            tracing::warn!(%err, "could not record a recent file");
        }
        Ok(SavedAs { document, status })
    })
    .await
}
