//! Windows printing: the printer list (winspool) and WebView2's print API.
//!
//! This is the one module in the workspace allowed to use `unsafe` (approved for printing; see
//! the Decision log). Every block calls a documented Windows or WebView2 API with arguments built
//! right here, and no PDF-derived data reaches these calls.
#![allow(unsafe_code)]

use std::sync::mpsc;
use std::time::Duration;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PRINT_COLLATION_COLLATED, COREWEBVIEW2_PRINT_COLOR_MODE_COLOR,
    COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE, COREWEBVIEW2_PRINT_DUPLEX_ONE_SIDED,
    COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_LONG_EDGE, COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_SHORT_EDGE,
    COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
    COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE, COREWEBVIEW2_PRINT_STATUS_SUCCEEDED,
    ICoreWebView2_16, ICoreWebView2Environment6, ICoreWebView2PrintSettings2,
};
use webview2_com::PrintCompletedHandler;
use windows::Win32::Graphics::Printing::{
    EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL,
    PRINTER_INFO_4W,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::{Duplex, PrintJob, PrintOutcome, PrinterInfo};

/// How long to wait for the printer to accept a job before giving up on it.
const PRINT_TIMEOUT: Duration = Duration::from_secs(300);

/// The local and connected (network) printers.
pub(super) fn printers() -> Vec<PrinterInfo> {
    let default = default_printer();
    printer_names()
        .into_iter()
        .map(|name| PrinterInfo {
            is_default: default.as_deref() == Some(name.as_str()),
            name,
        })
        .collect()
}

fn printer_names() -> Vec<String> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    // The list can grow between the size query and the read; try a few times.
    for _ in 0..3 {
        let mut needed = 0u32;
        let mut returned = 0u32;
        // SAFETY: a size query (no buffer); both out-pointers point at live u32s.
        let _ =
            unsafe { EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut needed, &mut returned) };
        if needed == 0 {
            return Vec::new();
        }
        // u64 storage keeps the PRINTER_INFO_4W records (pointer-sized fields) aligned.
        let words = (needed as usize).div_ceil(8);
        let mut storage = vec![0u64; words];
        // SAFETY: the byte view covers exactly the u64 buffer we own for the rest of this loop.
        let bytes =
            unsafe { std::slice::from_raw_parts_mut(storage.as_mut_ptr().cast::<u8>(), words * 8) };
        // SAFETY: `bytes` is writable and at least `needed` long; out-pointers are live u32s.
        let read = unsafe {
            EnumPrintersW(
                flags,
                PCWSTR::null(),
                4,
                Some(bytes),
                &mut needed,
                &mut returned,
            )
        };
        if read.is_err() {
            continue;
        }
        // SAFETY: on success Windows wrote `returned` PRINTER_INFO_4W records at the start of
        // the buffer; their string pointers point into the same buffer, which is still alive.
        let records = unsafe {
            std::slice::from_raw_parts(
                storage.as_ptr().cast::<PRINTER_INFO_4W>(),
                returned as usize,
            )
        };
        return records
            .iter()
            .filter(|r| !r.pPrinterName.is_null())
            // SAFETY: a non-null, NUL-terminated UTF-16 string inside `storage`.
            .filter_map(|r| unsafe { r.pPrinterName.to_string() }.ok())
            .collect();
    }
    Vec::new()
}

fn default_printer() -> Option<String> {
    let mut len = 0u32;
    // SAFETY: a size query (no buffer); `len` is a live u32.
    let _ = unsafe { GetDefaultPrinterW(None, &mut len) };
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: `buf` holds `len` UTF-16 units, as `len` tells Windows.
    let ok = unsafe { GetDefaultPrinterW(Some(PWSTR(buf.as_mut_ptr())), &mut len) };
    if !ok.as_bool() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16(&buf[..end]).ok()
}

/// Prints the window through WebView2 with the job's settings and waits for the result.
pub(super) fn print(window: &tauri::WebviewWindow, job: &PrintJob) -> PrintOutcome {
    let (tx, rx) = mpsc::channel::<PrintOutcome>();
    let job = job.clone();
    let started = window.with_webview(move |webview| {
        let done = tx.clone();
        let result = (|| -> windows::core::Result<()> {
            // SAFETY: COM calls on the WebView2 objects Tauri hands us, on its UI thread.
            let core =
                unsafe { webview.controller().CoreWebView2()? }.cast::<ICoreWebView2_16>()?;
            let env = webview.environment().cast::<ICoreWebView2Environment6>()?;
            // SAFETY: as above.
            let settings = unsafe { env.CreatePrintSettings()? };
            let orientation = if job.landscape {
                COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE
            } else {
                COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT
            };
            // SAFETY: setters on the settings object created above.
            unsafe {
                settings.SetOrientation(orientation)?;
                settings.SetScaleFactor(1.0)?;
                settings.SetMarginTop(0.0)?;
                settings.SetMarginBottom(0.0)?;
                settings.SetMarginLeft(0.0)?;
                settings.SetMarginRight(0.0)?;
                settings.SetShouldPrintBackgrounds(true)?;
                settings.SetShouldPrintHeaderAndFooter(false)?;
            }
            let more = settings.cast::<ICoreWebView2PrintSettings2>()?;
            let duplex = match job.duplex {
                Duplex::OneSided => COREWEBVIEW2_PRINT_DUPLEX_ONE_SIDED,
                Duplex::LongEdge => COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_LONG_EDGE,
                Duplex::ShortEdge => COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_SHORT_EDGE,
            };
            let color = if job.color {
                COREWEBVIEW2_PRINT_COLOR_MODE_COLOR
            } else {
                COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE
            };
            let copies = i32::try_from(job.copies).unwrap_or(1);
            // SAFETY: setters on the settings object; the HSTRING outlives the call.
            unsafe {
                more.SetPrinterName(&HSTRING::from(job.printer.as_str()))?;
                more.SetCopies(copies)?;
                more.SetCollation(COREWEBVIEW2_PRINT_COLLATION_COLLATED)?;
                more.SetColorMode(color)?;
                more.SetDuplex(duplex)?;
            }
            let handler = PrintCompletedHandler::create(Box::new(move |error, status| {
                let outcome = match error {
                    Err(err) => {
                        tracing::warn!(%err, "printing failed");
                        PrintOutcome::Failed
                    }
                    Ok(()) if status == COREWEBVIEW2_PRINT_STATUS_SUCCEEDED => {
                        PrintOutcome::Printed
                    }
                    Ok(()) if status == COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE => {
                        PrintOutcome::PrinterUnavailable
                    }
                    Ok(()) => {
                        tracing::warn!(status = status.0, "printing did not succeed");
                        PrintOutcome::Failed
                    }
                };
                let _ = done.send(outcome);
                Ok(())
            }));
            // SAFETY: Print on the WebView2 we got above; settings and handler are COM objects
            // that WebView2 keeps alive until the handler runs.
            unsafe { core.Print(&settings, &handler) }
        })();
        if let Err(err) = result {
            tracing::warn!(%err, "could not start printing");
            let _ = tx.send(PrintOutcome::Failed);
        }
    });
    if let Err(err) = started {
        tracing::warn!(%err, "could not reach the webview to print");
        return PrintOutcome::Failed;
    }
    rx.recv_timeout(PRINT_TIMEOUT)
        .unwrap_or(PrintOutcome::Failed)
}
