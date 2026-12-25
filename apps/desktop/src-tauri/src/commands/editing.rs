//! Annotating documents: reading and changing annotations, undo, redo and save.

use std::sync::Arc;

use lumora_core::EditStatus;
use lumora_engine::{Annotation, AnnotationChanges, DocId, EngineOp, NewMarkup, PageIndex};
use serde::Serialize;
use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::state::AppState;

/// The outcome of a change to an annotation.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditOutcome {
    /// The annotation that was added, changed or removed.
    pub annotation: String,
    /// The document's state after the change.
    pub status: EditStatus,
}

async fn edit(
    state: State<'_, AppState>,
    doc_id: DocId,
    op: EngineOp,
) -> Result<EditOutcome, AppError> {
    let documents = Arc::clone(&state.core()?.documents);
    blocking(move || {
        let (annotation, status) = documents.edit(doc_id, op)?;
        Ok(EditOutcome { annotation, status })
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

/// Highlights, underlines or strikes out text on a page.
#[tauri::command]
#[specta::specta]
pub async fn add_markup(
    state: State<'_, AppState>,
    doc_id: DocId,
    page: PageIndex,
    markup: NewMarkup,
) -> Result<EditOutcome, AppError> {
    edit(state, doc_id, EngineOp::AddMarkup { page, markup }).await
}

/// Changes an annotation's color, opacity or comment.
#[tauri::command]
#[specta::specta]
pub async fn update_annotation(
    state: State<'_, AppState>,
    doc_id: DocId,
    page: PageIndex,
    id: String,
    changes: AnnotationChanges,
) -> Result<EditOutcome, AppError> {
    edit(
        state,
        doc_id,
        EngineOp::UpdateAnnotation { page, id, changes },
    )
    .await
}

/// Deletes an annotation with its popup and replies.
#[tauri::command]
#[specta::specta]
pub async fn delete_annotation(
    state: State<'_, AppState>,
    doc_id: DocId,
    page: PageIndex,
    id: String,
) -> Result<EditOutcome, AppError> {
    edit(state, doc_id, EngineOp::DeleteAnnotation { page, id }).await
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
    blocking(move || documents.save(doc_id).map_err(AppError::from)).await
}
