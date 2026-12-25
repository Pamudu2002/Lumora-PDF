//! Atomic saving: the new file is written next to the original, flushed to disk, then renamed over
//! it. The original is never opened for writing.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::error::EngineError;

/// A finished temporary file. Removed when dropped, unless it replaced the original.
pub(super) struct TempFile {
    path: PathBuf,
    keep: bool,
}

impl TempFile {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Renames the file over `target`.
    pub(super) fn replace(mut self, target: &Path) -> Result<(), EngineError> {
        fs::rename(&self.path, target).map_err(save_error)?;
        self.keep = true;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.keep
            && let Err(err) = fs::remove_file(&self.path)
        {
            tracing::warn!(%err, "could not remove a temporary file");
        }
    }
}

fn save_error(e: io::Error) -> EngineError {
    EngineError::Save(e.to_string())
}

/// Writes the first `base_len` bytes of `original` and then `tail` to `<target>.lumora-tmp`.
pub(super) fn write_temp(
    original: &Path,
    target: &Path,
    base_len: u64,
    tail: &[u8],
) -> Result<TempFile, EngineError> {
    // Renaming replaces a read-only file on some systems; respect the attribute instead.
    let permissions = match fs::metadata(target) {
        Ok(meta) => Some(meta.permissions()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(save_error(e)),
    };
    if permissions.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err(EngineError::Save("the file is read-only".into()));
    }
    let mut name = target.as_os_str().to_owned();
    name.push(".lumora-tmp");
    let path = PathBuf::from(name);
    let mut source = File::open(original).map_err(save_error)?.take(base_len);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .map_err(save_error)?;
    let temp = TempFile { path, keep: false };

    let copied = io::copy(&mut source, &mut file).map_err(save_error)?;
    if copied != base_len {
        return Err(EngineError::ChangedOnDisk);
    }
    file.write_all(tail).map_err(save_error)?;
    if let Some(permissions) = permissions {
        fs::set_permissions(temp.path(), permissions).map_err(save_error)?;
    }
    file.sync_all().map_err(save_error)?;
    Ok(temp)
}
