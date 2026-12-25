//! Printing straight to a printer from Lumora's own print dialog. The pages are already laid out
//! as 300 dpi images in the page's print-only container; this hands that page to WebView2's print
//! API with the user's printer, copies, orientation, colour and duplex choices, so no second
//! (system) print window appears.
//!
//! The Windows calls live in [`win`], the only place in the workspace allowed to use `unsafe`
//! (see the Decision log, task 1.15 follow-up).

#[cfg(windows)]
mod win;

use serde::{Deserialize, Serialize};

/// A printer the user can choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PrinterInfo {
    /// Name as Windows shows it (also how it is chosen when printing).
    pub name: String,
    /// The Windows default printer.
    pub is_default: bool,
}

/// Printing on both sides of the paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Duplex {
    /// One side only.
    OneSided,
    /// Both sides, flipped on the long edge (like a book).
    LongEdge,
    /// Both sides, flipped on the short edge (like a notepad).
    ShortEdge,
}

/// The user's choices in the print dialog.
#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PrintJob {
    /// Printer name, from [`list_printers`].
    pub printer: String,
    /// Number of copies (1–999).
    pub copies: u32,
    /// Landscape paper instead of portrait.
    pub landscape: bool,
    /// Colour, or black and white when false.
    pub color: bool,
    /// Both sides of the paper.
    pub duplex: Duplex,
}

/// How a print job ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PrintOutcome {
    /// Sent to the printer.
    Printed,
    /// The printer is offline, missing or out of reach.
    PrinterUnavailable,
    /// Something else went wrong (details are in the log).
    Failed,
}

/// Most copies accepted in one job.
pub const MAX_COPIES: u32 = 999;

/// The printers installed for this user, the default one first.
pub fn list_printers() -> Vec<PrinterInfo> {
    #[cfg(windows)]
    {
        let mut printers = win::printers();
        printers.sort_by(|a, b| b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)));
        printers
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Prints the window's print-only content with the job's settings. Returns once the printer has
/// accepted the job (or it failed).
pub fn print(window: &tauri::WebviewWindow, job: &PrintJob) -> PrintOutcome {
    if job.printer.trim().is_empty() || job.copies == 0 || job.copies > MAX_COPIES {
        return PrintOutcome::Failed;
    }
    #[cfg(windows)]
    {
        win::print(window, job)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        PrintOutcome::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_printers_default_first() {
        let printers = list_printers();
        // Every machine differs; check the shape, and print what was found for the log.
        for p in &printers {
            println!("printer: {} (default: {})", p.name, p.is_default);
            assert!(!p.name.is_empty());
        }
        assert!(printers.iter().filter(|p| p.is_default).count() <= 1);
        if let Some(pos) = printers.iter().position(|p| p.is_default) {
            assert_eq!(pos, 0);
        }
    }
}
