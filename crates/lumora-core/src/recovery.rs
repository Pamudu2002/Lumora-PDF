//! The recovery journal: unsaved changes are written to a folder every so often, so a crash loses
//! seconds of work, not hours.
//!
//! Each changed document has one file, `<session>-<document>.lumora-recovery`: a line of JSON that
//! says which PDF it belongs to, then the bytes a save would have appended. Passwords are never
//! stored; the bytes of a protected document are encrypted like the document itself.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use lumora_engine::{DocId, EngineError, UnsavedChanges};
use serde::{Deserialize, Serialize};

use crate::documents::Documents;
use crate::history::EditStatus;
use crate::session::Revision;

const EXTENSION: &str = "lumora-recovery";

/// The first line of a recovery file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    path: String,
    base_len: u64,
    base_modified_ms: Option<u64>,
    saved_ms: u64,
    /// Number of bytes that follow, to notice files that were cut short.
    len: u64,
}

/// A document with changes that were never saved, from a session that ended unexpectedly.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverableDocument {
    /// Identifies it in the other calls.
    pub id: String,
    /// The PDF.
    pub path: String,
    /// The PDF's file name.
    pub file_name: String,
    /// When its changes were last kept, in seconds since 1970.
    pub saved_at: u32,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or_default()
}

fn io_error(err: io::Error) -> EngineError {
    EngineError::Io(err.to_string())
}

/// Keeps the unsaved changes of every open document in a folder.
pub struct RecoveryJournal {
    documents: Arc<Documents>,
    dir: PathBuf,
    /// Tells this run's files from those of an earlier one.
    session: String,
    /// The revision of each document that is on disk.
    kept: Mutex<HashMap<DocId, Revision>>,
}

impl RecoveryJournal {
    /// A journal in `dir`, which is created when it's first needed.
    pub fn new(documents: Arc<Documents>, dir: PathBuf) -> Self {
        Self {
            documents,
            dir,
            session: now_ms().to_string(),
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, HashMap<DocId, Revision>> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn file(&self, id: DocId) -> PathBuf {
        self.dir.join(format!("{}-{id}.{EXTENSION}", self.session))
    }

    /// Brings the folder up to date with every open document.
    pub fn update_all(&self) {
        for id in self.documents.ids() {
            self.update(id);
        }
    }

    /// Writes a document's unsaved changes, or removes its file when there are none. Failing to
    /// write is only logged: editing goes on.
    pub fn update(&self, id: DocId) {
        let mut kept = self.kept();
        let Some(revision) = self.documents.revision(id) else {
            return;
        };
        let has_file = kept.contains_key(&id);
        match self.documents.unsaved_changes(id) {
            Ok(None) if has_file => self.remove(&mut kept, id),
            Ok(Some(_)) if kept.get(&id) == Some(&revision) => {}
            Ok(Some(changes)) => {
                let Some(summary) = self.documents.summary(id) else {
                    return;
                };
                match self.write(id, summary.path, &changes) {
                    Ok(()) => {
                        kept.insert(id, revision);
                    }
                    Err(err) => tracing::warn!(doc = id, %err, "could not keep recovery data"),
                }
            }
            Ok(None) => {}
            Err(err) => tracing::warn!(doc = id, %err, "could not read unsaved changes"),
        }
    }

    /// Forgets a document that was saved, or closed on purpose.
    pub fn forget(&self, id: DocId) {
        self.remove(&mut self.kept(), id);
    }

    /// Forgets every document of this session, when the app is quit normally.
    pub fn forget_all(&self) {
        let mut kept = self.kept();
        let ids: Vec<DocId> = kept.keys().copied().collect();
        for id in ids {
            self.remove(&mut kept, id);
        }
    }

    fn remove(&self, kept: &mut HashMap<DocId, Revision>, id: DocId) {
        if kept.remove(&id).is_some()
            && let Err(err) = fs::remove_file(self.file(id))
        {
            tracing::warn!(doc = id, %err, "could not remove recovery data");
        }
    }

    fn write(&self, id: DocId, path: String, changes: &UnsavedChanges) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let header = Header {
            path,
            base_len: changes.base_len,
            base_modified_ms: changes.base_modified_ms,
            saved_ms: now_ms(),
            len: changes.bytes.len() as u64,
        };
        let target = self.file(id);
        let temp = target.with_extension("tmp");
        let mut file = fs::File::create(&temp)?;
        serde_json::to_writer(&mut file, &header)?;
        file.write_all(b"\n")?;
        file.write_all(&changes.bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, &target)
    }

    /// What earlier sessions left behind: the newest changes of each PDF, newest first.
    pub fn leftovers(&self) -> Vec<RecoverableDocument> {
        let mut found: Vec<(u64, RecoverableDocument)> = Vec::new();
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != EXTENSION) {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if id.starts_with(&format!("{}-", self.session)) {
                continue;
            }
            match read(&path) {
                Ok((header, _)) => found.push((
                    header.saved_ms,
                    RecoverableDocument {
                        id: id.to_string(),
                        file_name: Path::new(&header.path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| header.path.clone()),
                        path: header.path,
                        saved_at: u32::try_from(header.saved_ms / 1000).unwrap_or(u32::MAX),
                    },
                )),
                Err(err) => tracing::warn!(%err, "skipped unreadable recovery data"),
            }
        }
        found.sort_by_key(|(ms, _)| std::cmp::Reverse(*ms));
        let mut seen: Vec<String> = Vec::new();
        found.retain(|(_, d)| {
            let new = !seen.contains(&d.path);
            seen.push(d.path.clone());
            new
        });
        found.into_iter().map(|(_, d)| d).collect()
    }

    /// The path of a leftover. Ids come from the UI, so anything but a plain name is refused.
    fn leftover(&self, id: &str) -> Result<PathBuf, EngineError> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
            return Err(EngineError::InvalidRequest("unknown recovery data".into()));
        }
        Ok(self.dir.join(format!("{id}.{EXTENSION}")))
    }

    /// Brings a leftover's changes back into its document, which must be open and unchanged. The
    /// leftover is removed once this session has its own copy.
    pub fn recover(&self, leftover: &str, id: DocId) -> Result<EditStatus, EngineError> {
        let path = self.leftover(leftover)?;
        let (header, bytes) = read(&path).map_err(io_error)?;
        let changes = UnsavedChanges {
            base_len: header.base_len,
            base_modified_ms: header.base_modified_ms,
            bytes,
        };
        let status = self.documents.recover(id, changes)?;
        self.update(id);
        if self.kept().contains_key(&id)
            && let Err(err) = fs::remove_file(&path)
        {
            tracing::warn!(%err, "could not remove recovery data");
        }
        tracing::info!(doc = id, "unsaved changes recovered");
        Ok(status)
    }

    /// Deletes a leftover.
    pub fn discard(&self, leftover: &str) -> Result<(), EngineError> {
        match fs::remove_file(self.leftover(leftover)?) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(io_error(err)),
            _ => Ok(()),
        }
    }
}

fn read(path: &Path) -> io::Result<(Header, Vec<u8>)> {
    let mut data = fs::read(path)?;
    let damaged = || io::Error::new(io::ErrorKind::InvalidData, "the file is damaged");
    let end = data.iter().position(|b| *b == b'\n').ok_or_else(damaged)?;
    let header: Header = serde_json::from_slice(&data[..end])?;
    data.drain(..=end);
    if data.len() as u64 == header.len {
        Ok((header, data))
    } else {
        Err(damaged())
    }
}
