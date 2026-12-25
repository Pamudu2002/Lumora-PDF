//! A file on disk followed by bytes in memory, read as one: how PDFium sees unsaved changes.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::edit::io_error;
use crate::error::EngineError;

/// The first `base_len` bytes of a file, then `tail`.
pub(super) struct AppendedFile {
    file: File,
    base_len: u64,
    tail: Vec<u8>,
    pos: u64,
}

impl AppendedFile {
    pub(super) fn open(path: &Path, base_len: u64, tail: Vec<u8>) -> Result<Self, EngineError> {
        let file = File::open(path).map_err(io_error)?;
        Ok(Self {
            file,
            base_len,
            tail,
            pos: 0,
        })
    }
}

impl Read for AppendedFile {
    /// Fills `buf` unless the end is reached: pdfium-render hands PDFium the result of a single
    /// call, so a short read where the file meets the tail would look like missing data.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut filled = 0;
        while filled < buf.len() {
            let rest = &mut buf[filled..];
            let read = if self.pos < self.base_len {
                let left = usize::try_from(self.base_len - self.pos).unwrap_or(usize::MAX);
                let len = rest.len().min(left);
                self.file.seek(SeekFrom::Start(self.pos))?;
                self.file.read(&mut rest[..len])?
            } else {
                let start = usize::try_from(self.pos - self.base_len).unwrap_or(usize::MAX);
                self.tail.get(start..).unwrap_or_default().read(rest)?
            };
            if read == 0 {
                break;
            }
            filled += read;
            self.pos += read as u64;
        }
        Ok(filled)
    }
}

impl Seek for AppendedFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let end = self.base_len + self.tail.len() as u64;
        let target = match to {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(delta) => end.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.pos)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_across_the_seam() {
        let path = std::env::temp_dir().join(format!("lumora-appended-{}", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let mut file = AppendedFile::open(&path, 8, b"abcd".to_vec()).unwrap();

        let mut all = String::new();
        file.read_to_string(&mut all).unwrap();
        assert_eq!(all, "01234567abcd");
        assert_eq!(file.seek(SeekFrom::End(0)).unwrap(), 12);

        file.seek(SeekFrom::Start(6)).unwrap();
        let mut part = [0; 4];
        // In one call: PDFium's reader doesn't ask again.
        assert_eq!(file.read(&mut part).unwrap(), 4);
        assert_eq!(&part, b"67ab");
        file.seek(SeekFrom::Start(99)).unwrap();
        assert_eq!(file.read(&mut part).unwrap(), 0);
        assert!(file.seek(SeekFrom::Current(-100)).is_err());

        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
