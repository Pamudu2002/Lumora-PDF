//! Has qpdf check the files Lumora writes. qpdf is a tool for development only: set `LUMORA_QPDF`
//! to its program to run these tests (CI does); without it they pass without checking anything.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{engine, repo_root, temp_dir};
use lumora_engine::{
    CompressPreset, EngineOp, OpenOptions, PageOp, Part, PartSource, PdfEngine, Piece, SplitBy,
};

fn qpdf() -> Option<OsString> {
    let program = std::env::var_os("LUMORA_QPDF").filter(|p| !p.is_empty());
    if program.is_none() {
        eprintln!("LUMORA_QPDF isn't set, so nothing was checked");
    }
    program
}

/// What qpdf finds wrong with a file; `None` when it is fine.
fn problems(program: &OsString, file: &Path) -> Option<String> {
    let output = Command::new(program)
        .arg("--check")
        .arg(file)
        .output()
        .expect("qpdf should start");
    (!output.status.success()).then(|| {
        let text = [output.stdout, output.stderr].concat();
        String::from_utf8_lossy(&text).into_owned()
    })
}

/// Test files that qpdf has no complaints about and Lumora can edit.
fn sound_files(program: &OsString) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for folder in ["pdfium", "generated"] {
        for entry in std::fs::read_dir(repo_root().join("tests/corpus").join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "pdf") && problems(program, &path).is_none() {
                files.push(path);
            }
        }
    }
    files
}

#[test]
fn files_with_changed_pages_are_valid() {
    let Some(program) = qpdf() else { return };
    let engine = engine();
    let dir = temp_dir("qpdf-pages");
    let mut checked = 0;
    let mut wrong = Vec::new();
    for source in sound_files(&program) {
        let copy = dir.join(source.file_name().unwrap());
        std::fs::copy(&source, &copy).unwrap();
        let Ok((doc, info)) = engine.open(&copy, OpenOptions::default()) else {
            continue;
        };
        let last = info.page_count - 1;
        let mut ops = vec![
            PageOp::Rotate {
                pages: vec![0],
                degrees: 90,
            },
            PageOp::Duplicate { pages: vec![0] },
            PageOp::Move {
                pages: vec![last + 1],
                before: 0,
            },
        ];
        if last > 0 {
            ops.push(PageOp::Delete { pages: vec![1] });
        }
        if !ops
            .into_iter()
            .all(|op| engine.apply(doc, EngineOp::Pages(op)).is_ok())
        {
            continue;
        }
        engine.save(doc).unwrap();
        wrong.extend(problems(&program, &copy));
        checked += 1;
        engine.close(doc).unwrap();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(checked > 5, "only {checked} files checked");
}

#[test]
fn new_files_are_valid() {
    let Some(program) = qpdf() else { return };
    let engine = engine();
    let dir = temp_dir("qpdf-new");
    let mut parts = Vec::new();
    let mut wrong = Vec::new();
    for source in sound_files(&program) {
        let Ok((doc, _)) = engine.open(&source, OpenOptions::default()) else {
            continue;
        };
        let small = dir.join("small.pdf");
        let always = |_, _| true;
        if engine
            .compress(doc, CompressPreset::Balanced, &small, &always)
            .is_ok()
        {
            wrong.extend(problems(&program, &small));
        }
        parts.push(Part {
            source: PartSource::Pdf {
                path: source,
                password: None,
            },
            pages: None,
            bookmark: Some("File".into()),
        });
        engine.close(doc).unwrap();
    }
    assert!(parts.len() > 5, "only {} files to merge", parts.len());
    parts.retain(|part| {
        let alone = dir.join("alone.pdf");
        engine
            .merge(std::slice::from_ref(part), &alone, &|_, _| true)
            .is_ok()
    });
    let merged = dir.join("merged.pdf");
    engine.merge(&parts, &merged, &|_, _| true).unwrap();
    wrong.extend(problems(&program, &merged));

    let (doc, _) = engine.open(&merged, OpenOptions::default()).unwrap();
    let pieces: Vec<Piece> = engine
        .plan_split(doc, &SplitBy::Pages { count: 60 })
        .unwrap()
        .into_iter()
        .enumerate()
        .map(|(i, group)| Piece {
            pages: group.pages,
            target: dir.join(format!("piece-{i}.pdf")),
        })
        .collect();
    engine.split(doc, &pieces, &|_, _| true).unwrap();
    for piece in &pieces {
        wrong.extend(problems(&program, &piece.target));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
