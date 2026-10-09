//! Printing from Lumora's print dialog straight to a printer.

use tauri::WebviewWindow;

use super::blocking;
use crate::error::AppError;
use crate::printing::{self, PrintJob, PrintOutcome, PrinterInfo};

/// The printers installed for this user, the default one first.
#[tauri::command]
#[specta::specta]
pub async fn list_printers() -> Result<Vec<PrinterInfo>, AppError> {
    blocking(|| Ok(printing::list_printers())).await
}

/// Prints the pages the UI has laid out for printing, with the user's settings, without showing
/// the system print dialog. Waits until the printer has the job.
#[tauri::command]
#[specta::specta]
pub async fn print_pages(window: WebviewWindow, job: PrintJob) -> Result<PrintOutcome, AppError> {
    blocking(move || Ok(printing::print(&window, &job))).await
}
