//! Filling in and designing forms, and exchanging their data.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lumora_core::free_path;
use lumora_engine::{
    DocId, EngineError, EngineOp, FieldChanges, FieldValue, FilledCopy, Form, FormDataFormat,
    FormOp, FormTable, NewField, WidgetPlace, parse_form_data, parse_form_table,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::blocking;
use super::editing::{EditOutcome, edit, read_limited};
use super::files::run_job;
use crate::error::AppError;
use crate::state::AppState;

/// Largest file with form data accepted.
const MAX_DATA_BYTES: u64 = 50 * 1024 * 1024;
/// Most copies made from one table.
const MAX_COPIES: usize = 10_000;

/// The document's form.
#[tauri::command]
#[specta::specta]
pub async fn get_form(state: State<'_, AppState>, doc_id: DocId) -> Result<Form, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || engine.form(doc_id).map_err(AppError::from)).await
}

/// One change to a document's form.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FormEdit {
    /// Fills in fields. Fails with `invalidValue` when a value doesn't fit its field.
    Fill {
        /// The values.
        values: Vec<FieldValue>,
    },
    /// Puts back default values: of these fields, or of all when null.
    Reset {
        /// The fields.
        fields: Option<Vec<String>>,
    },
    /// Empties these fields, or all when null.
    Clear {
        /// The fields.
        fields: Option<Vec<String>>,
    },
    /// Adds fields.
    Add {
        /// The fields.
        fields: Vec<NewField>,
    },
    /// Changes a field.
    Update {
        /// Its id.
        id: String,
        /// What to change.
        changes: FieldChanges,
    },
    /// Changes the value that turns on a radio button or checkbox.
    SetState {
        /// The widget.
        widget: String,
        /// The value.
        state: String,
    },
    /// Moves and resizes widgets.
    Place {
        /// Where they go.
        places: Vec<WidgetPlace>,
    },
    /// Removes widgets, and fields that have none left.
    Delete {
        /// The widgets.
        widgets: Vec<String>,
    },
    /// Turns fields into page contents: these, or all but signatures when null.
    Flatten {
        /// The fields.
        fields: Option<Vec<String>>,
    },
}

impl From<FormEdit> for FormOp {
    fn from(edit: FormEdit) -> Self {
        match edit {
            FormEdit::Fill { values } => Self::Fill(values),
            FormEdit::Reset { fields } => Self::Reset(fields),
            FormEdit::Clear { fields } => Self::Clear(fields),
            FormEdit::Add { fields } => Self::Add(fields),
            FormEdit::Update { id, changes } => Self::Update { id, changes },
            FormEdit::SetState { widget, state } => Self::SetState { widget, state },
            FormEdit::Place { places } => Self::Place(places),
            FormEdit::Delete { widgets } => Self::Delete(widgets),
            FormEdit::Flatten { fields } => Self::Flatten(fields),
        }
    }
}

/// Changes the form, as one step for undo. The outcome lists the widgets that changed.
#[tauri::command]
#[specta::specta]
pub async fn edit_form(
    state: State<'_, AppState>,
    doc_id: DocId,
    edit: FormEdit,
) -> Result<EditOutcome, AppError> {
    self::edit(state, doc_id, EngineOp::Form(edit.into())).await
}

/// Writes the values of the form to a file the user picked.
#[tauri::command]
#[specta::specta]
pub async fn export_form_data(
    state: State<'_, AppState>,
    doc_id: DocId,
    path: String,
    format: FormDataFormat,
) -> Result<(), AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    blocking(move || {
        let bytes = engine.export_form(doc_id, format)?;
        std::fs::write(&path, bytes).map_err(|e| EngineError::Save(e.to_string()).into())
    })
    .await
}

/// Fills in the form with the values of an FDF, XFDF, JSON or CSV file.
#[tauri::command]
#[specta::specta]
pub async fn import_form_data(
    state: State<'_, AppState>,
    doc_id: DocId,
    path: String,
) -> Result<EditOutcome, AppError> {
    let data = blocking(move || {
        let bytes = read_limited(&path, MAX_DATA_BYTES)?;
        parse_form_data(&bytes).map_err(AppError::from)
    })
    .await?;
    edit(state, doc_id, EngineOp::Form(FormOp::Import(data))).await
}

/// What a table with values holds.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TableSummary {
    /// The names in its first line.
    pub columns: Vec<String>,
    /// The first few lines of values.
    pub sample: Vec<Vec<String>>,
    /// How many lines of values there are.
    pub row_count: u32,
}

fn read_table(path: &str) -> Result<FormTable, AppError> {
    let table = parse_form_table(&read_limited(path, MAX_DATA_BYTES)?)?;
    if table.rows.len() > MAX_COPIES {
        return Err(EngineError::InvalidRequest("the table has too many lines".into()).into());
    }
    Ok(table)
}

/// Looks into a CSV file with values for a form.
#[tauri::command]
#[specta::specta]
pub async fn inspect_form_table(path: String) -> Result<TableSummary, AppError> {
    blocking(move || {
        let mut table = read_table(&path)?;
        let row_count = table.rows.len() as u32;
        table.rows.truncate(3);
        Ok(TableSummary {
            columns: table.columns,
            sample: table.rows,
            row_count,
        })
    })
    .await
}

/// Filled copies to make from a table.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TableCopies {
    /// The CSV file with the values.
    pub table: String,
    /// Where the copies go.
    pub folder: String,
    /// What to call them, with a number after it.
    pub name: String,
    /// The column with their names, if there is one.
    pub name_column: Option<u32>,
}

/// Makes a filled copy of the document for each line of a CSV file. Returns the new files.
#[tauri::command]
#[specta::specta]
pub async fn fill_from_table(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    doc_id: DocId,
    copies: TableCopies,
) -> Result<Vec<String>, AppError> {
    let TableCopies {
        table,
        folder,
        name,
        name_column,
    } = copies;
    let engine = Arc::clone(state.core()?.tiles.engine());
    let table = blocking(move || read_table(&table)).await?;
    run_job(app, &state, job_id, move |progress| {
        let mut targets: Vec<PathBuf> = Vec::with_capacity(table.rows.len());
        for (at, row) in table.rows.iter().enumerate() {
            let own = name_column
                .and_then(|column| row.get(column as usize))
                .map(|value| value.trim())
                .filter(|value| !value.is_empty());
            let name = own.map_or_else(|| format!("{name} {}", at + 1), str::to_string);
            targets.push(free_path(Path::new(&folder), &name, &targets));
        }
        let copies = targets.iter().enumerate().map(|(row, target)| FilledCopy {
            data: table.data(row),
            target: target.clone(),
        });
        engine.fill_copies(doc_id, copies.collect(), progress)?;
        Ok(targets
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect())
    })
    .await
}

/// Suggests fields for places in the document that look like ones. Changes nothing.
#[tauri::command]
#[specta::specta]
pub async fn detect_form_fields(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: u32,
    doc_id: DocId,
) -> Result<Vec<NewField>, AppError> {
    let engine = Arc::clone(state.core()?.tiles.engine());
    run_job(app, &state, job_id, move |progress| {
        engine.detect_fields(doc_id, progress)
    })
    .await
}
