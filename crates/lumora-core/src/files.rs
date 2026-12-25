//! Names and places for files that Lumora writes on its own, such as the parts of a split.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use lumora_engine::EngineError;

/// Longest file name made from a title, in characters, without the extension.
const MAX_NAME: usize = 100;
/// Names Windows keeps for devices.
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

/// A path in `folder` for a new PDF called about `name`, that no file has yet and that isn't in
/// `taken`. Characters that file names can't have are replaced.
pub fn free_path(folder: &Path, name: &str, taken: &[PathBuf]) -> PathBuf {
    let name = file_name(name);
    let mut path = folder.join(format!("{name}.pdf"));
    let mut number = 2_u32;
    while taken.contains(&path) || path.exists() {
        path = folder.join(format!("{name} ({number}).pdf"));
        number += 1;
    }
    path
}

fn file_name(title: &str) -> String {
    let safe: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .take(MAX_NAME)
        .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    let lower = safe.to_lowercase();
    let port = ["com", "lpt"].iter().any(|kind| {
        lower
            .strip_prefix(kind)
            .is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()))
    });
    if safe.is_empty() || port || RESERVED.contains(&lower.as_str()) {
        format!("Document {safe}").trim_end().to_string()
    } else {
        safe.to_string()
    }
}

/// Copies a finished file to `target`. A file that is there already is only replaced once the
/// copy is complete.
pub fn copy_into_place(from: &Path, target: &Path) -> Result<(), EngineError> {
    let failed = |e: io::Error| EngineError::Save(e.to_string());
    if fs::metadata(target).is_ok_and(|meta| meta.permissions().readonly()) {
        return Err(EngineError::Save("the file is read-only".into()));
    }
    let mut temp = target.as_os_str().to_owned();
    temp.push(".lumora-tmp");
    let temp = PathBuf::from(temp);
    let copy = || {
        fs::copy(from, &temp)?;
        fs::OpenOptions::new().write(true).open(&temp)?.sync_all()?;
        fs::rename(&temp, target)
    };
    copy().map_err(|e| {
        let _ = fs::remove_file(&temp);
        failed(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lumora-files-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn names_are_safe_on_every_system() {
        assert_eq!(file_name("1. Costs: A/B?"), "1. Costs- A-B-");
        assert_eq!(file_name(" ends with dots... "), "ends with dots");
        assert_eq!(file_name("CON"), "Document CON");
        assert_eq!(file_name("com1"), "Document com1");
        assert_eq!(file_name("comb"), "comb");
        assert_eq!(file_name("\u{0}"), "Document");
        assert_eq!(file_name(&"x".repeat(400)).len(), MAX_NAME);
    }

    #[test]
    fn names_never_point_to_an_existing_file() {
        let dir = folder("free");
        fs::write(dir.join("Part.pdf"), b"mine").unwrap();
        let second = free_path(&dir, "Part", &[]);
        assert_eq!(second, dir.join("Part (2).pdf"));
        assert_eq!(free_path(&dir, "Part", &[second]), dir.join("Part (3).pdf"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn copies_replace_files_and_leave_nothing_behind() {
        let dir = folder("copy");
        let (from, to) = (dir.join("a"), dir.join("b"));
        fs::write(&from, b"new").unwrap();
        fs::write(&to, b"old").unwrap();
        copy_into_place(&from, &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"new");
        assert!(copy_into_place(&dir.join("missing"), &to).is_err());
        assert_eq!(fs::read(&to).unwrap(), b"new");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
