//! Bringing back changes that were never saved because Lumora ended unexpectedly.

use lumora_core::{EditStatus, RecoverableDocument};
use lumora_engine::DocId;
use tauri::State;

use super::blocking;
use crate::error::AppError;
use crate::state::AppState;

/// The documents with changes left behind by an earlier session.
#[tauri::command]
#[specta::specta]
pub async fn list_recoverable(
    state: State<'_, AppState>,
) -> Result<Vec<RecoverableDocument>, AppError> {
    let journal = state.journal();
    blocking(move || Ok(journal.map(|j| j.leftovers()).unwrap_or_default())).await
}

/// Puts left-behind changes back into their document, which was just opened as `doc_id`.
#[tauri::command]
#[specta::specta]
pub async fn recover_changes(
    state: State<'_, AppState>,
    id: String,
    doc_id: DocId,
) -> Result<EditStatus, AppError> {
    let journal = state
        .journal()
        .ok_or_else(|| AppError::internal("there is no recovery data"))?;
    blocking(move || journal.recover(&id, doc_id).map_err(AppError::from)).await
}

/// Deletes left-behind changes.
#[tauri::command]
#[specta::specta]
pub async fn discard_recoverable(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let journal = state.journal();
    blocking(move || match journal {
        Some(journal) => journal.discard(&id).map_err(AppError::from),
        None => Ok(()),
    })
    .await
}
