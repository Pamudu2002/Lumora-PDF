//! App state shared by commands and the `lumora://` protocol.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lumora_core::{Documents, RecoveryJournal, Searches};
use lumora_engine::{EngineErrorKind, PdfEngine, PdfiumEngine, PdfiumLibrary};
use lumora_jobs::RunningJobs;
use lumora_render::{ImageFormat, TileCache, TileService};
use lumora_store::Store;
use tauri::Manager;
use tauri::path::BaseDirectory;

use crate::error::AppError;

/// The Rust core, available once PDFium has loaded.
pub struct Core {
    /// Open documents.
    pub documents: Arc<Documents>,
    /// Cached, encoded tiles and thumbnails.
    pub tiles: Arc<TileService>,
    /// Running find-in-document searches.
    pub searches: Arc<Searches>,
}

/// Managed Tauri state. If PDFium failed to load, the app still starts and every document command
/// reports the error, so the UI can explain it.
pub struct AppState {
    core: Result<Core, String>,
    /// Recent files and saved views. None if the database couldn't be opened; the app then works
    /// without remembering anything.
    store: Option<Arc<Store>>,
    /// Unsaved changes, kept in case of a crash. None without a data folder or an engine.
    journal: Option<Arc<RecoveryJournal>>,
    /// Merges, splits and the like that are running.
    jobs: RunningJobs,
    /// Where smaller copies wait until they are saved.
    compressed_folder: Option<PathBuf>,
}

impl AppState {
    /// Loads PDFium and builds the core.
    pub fn new(app: &tauri::AppHandle) -> Self {
        let library = pdfium_library(app);
        let core = PdfiumEngine::start(library.clone())
            .map(|engine| {
                let engine: Arc<dyn PdfEngine> = Arc::new(engine);
                Core {
                    documents: Arc::new(Documents::new(Arc::clone(&engine))),
                    searches: Arc::new(Searches::new(Arc::clone(&engine))),
                    tiles: Arc::new(TileService::new(
                        engine,
                        TileCache::default(),
                        ImageFormat::Png,
                    )),
                }
            })
            .map_err(|err| {
                tracing::error!(?library, %err, "PDF engine unavailable");
                err.to_string()
            });
        let journal = core.as_ref().ok().and_then(|core| {
            let dir = app.path().app_local_data_dir().ok()?.join("recovery");
            let journal = Arc::new(RecoveryJournal::new(Arc::clone(&core.documents), dir));
            keep_changes(Arc::clone(&journal))?;
            Some(journal)
        });
        Self {
            core,
            store: open_store(app),
            journal,
            jobs: RunningJobs::default(),
            compressed_folder: compressed_folder(app),
        }
    }

    /// The recovery journal, if there is a place for it.
    pub fn journal(&self) -> Option<Arc<RecoveryJournal>> {
        self.journal.clone()
    }

    /// The local database, if it opened.
    pub fn store(&self) -> Option<Arc<Store>> {
        self.store.clone()
    }

    /// Merges, splits and the like that are running.
    pub fn jobs(&self) -> &RunningJobs {
        &self.jobs
    }

    /// The folder for compressed copies that aren't saved yet.
    pub fn compressed_folder(&self) -> Option<&Path> {
        self.compressed_folder.as_deref()
    }

    /// The core, or the reason it is unavailable.
    pub fn core(&self) -> Result<&Core, AppError> {
        self.core.as_ref().map_err(|detail| AppError {
            kind: EngineErrorKind::LibraryLoad,
            detail: detail.clone(),
        })
    }
}

/// Seconds between two writes of the recovery journal.
const RECOVERY_SECONDS: u64 = 30;

/// Starts the thread that keeps the journal up to date. `LUMORA_RECOVERY_SECONDS` changes how
/// often, for tests.
fn keep_changes(journal: Arc<RecoveryJournal>) -> Option<()> {
    let seconds = std::env::var("LUMORA_RECOVERY_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|s| (1..=3600).contains(s))
        .unwrap_or(RECOVERY_SECONDS);
    std::thread::Builder::new()
        .name("lumora-recovery".into())
        .spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(seconds));
                journal.update_all();
            }
        })
        .inspect_err(|err| tracing::warn!(%err, "unsaved changes can't be kept for recovery"))
        .ok()
        .map(drop)
}

/// The folder for compressed copies, emptied of what a crash may have left there.
fn compressed_folder(app: &tauri::AppHandle) -> Option<PathBuf> {
    let folder = app.path().app_local_data_dir().ok()?.join("compressed");
    if let Err(err) = std::fs::remove_dir_all(&folder)
        && err.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%err, "could not remove old compressed copies");
    }
    Some(folder)
}

/// Opens `lumora.db` in the app's local data folder.
fn open_store(app: &tauri::AppHandle) -> Option<Arc<Store>> {
    let dir = app.path().app_local_data_dir().ok()?;
    if let Err(err) = std::fs::create_dir_all(&dir) {
        tracing::warn!(%err, "could not create the data folder; recent files are off");
        return None;
    }
    match Store::open(&dir.join("lumora.db")) {
        Ok(store) => Some(Arc::new(store)),
        Err(err) => {
            tracing::warn!(%err, "could not open the database; recent files are off");
            None
        }
    }
}

/// File name of the PDFium library on this platform.
fn pdfium_file_name() -> &'static str {
    if cfg!(windows) {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    }
}

/// Finds PDFium: `LUMORA_PDFIUM_PATH`, then the bundled resource, then (debug builds) the copy that
/// `pnpm fetch-pdfium` put in `src-tauri/resources/`, then the system library path.
fn pdfium_library(app: &tauri::AppHandle) -> PdfiumLibrary {
    if let Some(path) = std::env::var_os("LUMORA_PDFIUM_PATH") {
        return PdfiumLibrary::Path(PathBuf::from(path));
    }
    let name = pdfium_file_name();
    if let Ok(path) = app
        .path()
        .resolve(format!("pdfium/{name}"), BaseDirectory::Resource)
        && path.exists()
    {
        return PdfiumLibrary::Path(path);
    }
    if cfg!(debug_assertions) {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources/pdfium")
            .join(name);
        if dev.exists() {
            return PdfiumLibrary::Path(dev);
        }
    }
    PdfiumLibrary::System
}
