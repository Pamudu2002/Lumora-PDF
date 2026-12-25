//! Integration tests for compressing: files get smaller and still look the same.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{engine, repo_root, temp_dir};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use lumora_engine::{
    CompressPreset, Compressed, EngineError, OpenOptions, PdfEngine, PdfiumEngine,
};

const PRESETS: [CompressPreset; 3] = [
    CompressPreset::HighQuality,
    CompressPreset::Balanced,
    CompressPreset::Smallest,
];

/// Writes a one-page Letter PDF with these resources and content.
fn one_page(
    path: &Path,
    content: &str,
    resources: impl FnOnce(&mut Document) -> Dictionary,
) -> ObjectId {
    let mut document = Document::with_version("1.7");
    let resources = resources(&mut document);
    let content = document.add_object(Stream::new(Dictionary::new(), content.into()));
    let tree = document.new_object_id();
    let page = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => tree,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Contents" => content,
        "Resources" => resources,
    });
    let pages = dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 };
    document.objects.insert(tree, pages.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    document.trailer.set("Root", catalog);
    document.save(path).unwrap();
    page
}

/// A colorful picture with soft shapes and some grain, like a photo.
fn photo(side: u32) -> Vec<u8> {
    let mut noise = 1_u32;
    (0..side * side)
        .flat_map(|i| {
            let (x, y) = (
                (i % side) as f32 / side as f32,
                (i / side) as f32 / side as f32,
            );
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = (noise >> 28) as f32;
            [
                (x * 6.0).sin() * 100.0 + 130.0 + grain,
                (y * 9.0).cos() * 100.0 + 130.0 + grain,
                (x * y * 12.0).sin() * 100.0 + 130.0 + grain,
            ]
            .map(|v| v.clamp(0.0, 255.0) as u8)
        })
        .collect()
}

fn picture(side: u32, space: &str, data: Vec<u8>) -> Stream {
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => i64::from(side),
        "Height" => i64::from(side),
        "ColorSpace" => space,
        "BitsPerComponent" => 8,
    };
    let mut stream = Stream::new(dict, data);
    stream.compress().unwrap();
    stream
}

fn pictures_in(path: &Path) -> Vec<Stream> {
    let document = Document::load(path).unwrap();
    let mut found: Vec<Stream> = document
        .objects
        .into_values()
        .filter_map(|object| match object {
            Object::Stream(stream) if stream.dict.has(b"Width") => Some(stream),
            _ => None,
        })
        .collect();
    found.sort_by_key(|stream| std::cmp::Reverse(width(stream)));
    found
}

fn width(stream: &Stream) -> i64 {
    stream.dict.get(b"Width").unwrap().as_i64().unwrap()
}

/// Compresses a file and returns the outcome with the average difference of each page's pixels.
fn compressed(
    engine: &PdfiumEngine,
    path: &Path,
    preset: CompressPreset,
    target: &Path,
) -> Result<(Compressed, Vec<f64>), EngineError> {
    let (doc, info) = engine.open(path, OpenOptions::default())?;
    let result = engine.compress(doc, preset, target, &|_, _| true)?;
    let (copy, _) = engine.open(target, OpenOptions::default())?;
    let mut differences = Vec::new();
    for page in 0..info.page_count.min(4) {
        // Some damaged pages can't even be shown in the original.
        let Ok(before) = engine.render_thumbnail(doc, page, 600) else {
            continue;
        };
        let after = engine.render_thumbnail(copy, page, 600)?;
        assert_eq!((before.width, before.height), (after.width, after.height));
        let sum: u64 = before
            .pixels
            .iter()
            .zip(&after.pixels)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        differences.push(sum as f64 / before.pixels.len() as f64);
        assert_eq!(
            engine.page_text(doc, page).unwrap(),
            engine.page_text(copy, page).unwrap()
        );
    }
    engine.close(copy)?;
    engine.close(doc)?;
    Ok((result, differences))
}

#[test]
fn pictures_get_the_pixels_they_need() {
    let engine = engine();
    let dir = temp_dir("compress-pictures");
    let path = dir.join("photo.pdf");
    // Shown 144 points (2 inches) wide once, and smaller a second time.
    let content = "q 144 0 0 144 72 500 cm /Photo Do Q q 20 0 0 20 300 500 cm /Photo Do Q";
    one_page(&path, content, |document| {
        let mask = document.add_object(picture(900, "DeviceGray", {
            (0..900_u32 * 900).map(|i| (i % 900 / 4) as u8).collect()
        }));
        let mut photo = picture(900, "DeviceRGB", photo(900));
        photo.dict.set("SMask", mask);
        let photo = document.add_object(photo);
        dictionary! { "XObject" => dictionary! { "Photo" => photo } }
    });

    let mut last = u32::MAX;
    for (preset, side) in PRESETS.into_iter().zip([600, 300, 192]) {
        let target = dir.join(format!("{side}.pdf"));
        let (result, differences) = compressed(&engine, &path, preset, &target).unwrap();
        assert_eq!(u64::from(result.before), path.metadata().unwrap().len());
        assert_eq!(u64::from(result.after), target.metadata().unwrap().len());
        assert!(result.after < last && result.after < result.before / 4);
        last = result.after;
        assert_eq!(result.pictures, 2);
        assert!(differences[0] < 1.0, "{differences:?}");
        let pictures = pictures_in(&target);
        assert_eq!(pictures.iter().map(width).collect::<Vec<_>>(), [side, side]);
        // The photo is a JPEG now, its transparency stays exact.
        let jpegs = pictures
            .iter()
            .filter(|p| p.dict.get(b"Filter").unwrap().as_name().unwrap() == b"DCTDecode");
        assert_eq!(jpegs.count(), 1);
    }
}

#[test]
fn drawings_and_small_pictures_keep_their_edges() {
    let engine = engine();
    let dir = temp_dir("compress-drawing");
    let path = dir.join("drawing.pdf");
    // Few colors, and no more pixels than the page needs.
    let mut noise = 1_u32;
    let data: Vec<u8> = (0..400 * 400)
        .flat_map(|_| {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if noise >> 31 == 0 {
                [255, 255, 255]
            } else {
                [200, 0, 0]
            }
        })
        .collect();
    one_page(&path, "q 288 0 0 288 72 400 cm /Chart Do Q", |document| {
        let chart = document.add_object(picture(400, "DeviceRGB", data.clone()));
        dictionary! { "XObject" => dictionary! { "Chart" => chart } }
    });
    let target = dir.join("out.pdf");
    let balanced = compressed(&engine, &path, CompressPreset::Balanced, &target).unwrap();
    assert_eq!(balanced.0.pictures, 0);
    assert_eq!(balanced.1, [0.0]);
    assert_eq!(
        pictures_in(&target)[0].decompressed_content().unwrap(),
        data
    );
}

#[test]
fn equal_pictures_are_kept_once() {
    let engine = engine();
    let dir = temp_dir("compress-twice");
    let path = dir.join("twice.pdf");
    let content = "q 99 0 0 99 72 500 cm /A Do Q q 99 0 0 99 300 500 cm /B Do Q";
    one_page(&path, content, |document| {
        let a = document.add_object(picture(120, "DeviceRGB", photo(120)));
        let b = document.add_object(picture(120, "DeviceRGB", photo(120)));
        let unused = document.add_object(picture(120, "DeviceRGB", photo(120)));
        document.add_object(dictionary! { "Nobody" => unused });
        dictionary! { "XObject" => dictionary! { "A" => a, "B" => b } }
    });
    let target = dir.join("out.pdf");
    let (result, differences) =
        compressed(&engine, &path, CompressPreset::HighQuality, &target).unwrap();
    assert_eq!(pictures_in(&target).len(), 1);
    assert!(result.after < result.before / 2);
    // Stored without loss before, the photo is a JPEG of high quality now.
    assert!(differences[0] < 0.1, "{differences:?}");
}

#[test]
fn signatures_are_taken_out() {
    let engine = engine();
    let path = repo_root().join("tests/corpus/pdfium/two_signatures.pdf");
    let target = temp_dir("compress-signed").join("out.pdf");
    let (result, _) = compressed(&engine, &path, CompressPreset::Balanced, &target).unwrap();
    assert_eq!(result.signatures, 2);
    let bytes = Document::load(&target).unwrap();
    let left = bytes.objects.values().filter_map(|o| o.as_dict().ok());
    assert!(!left.into_iter().any(|dict| dict.has(b"ByteRange")));
}

/// Arial comes with Windows; there is no font file in the repository.
#[cfg(windows)]
#[test]
fn fonts_keep_the_characters_in_use() {
    let engine = engine();
    let dir = temp_dir("compress-font");
    let path = dir.join("font.pdf");
    let font_file = std::fs::read("C:/Windows/Fonts/arial.ttf").unwrap();
    // Arial's glyphs follow ASCII, 29 lower.
    let text: String = "Hello, Lumora"
        .bytes()
        .map(|b| format!("{:04X}", b - 29))
        .collect();
    let content = format!("BT /F 40 Tf 72 500 Td <{text}> Tj ET");
    one_page(&path, &content, |document| {
        let length = font_file.len() as i64;
        let mut file = Stream::new(dictionary! { "Length1" => length }, font_file);
        file.compress().unwrap();
        let file = document.add_object(file);
        let descriptor = document.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => "Arial", "Flags" => 32, "FontFile2" => file,
            "FontBBox" => vec![(-665).into(), (-325).into(), 2000.into(), 1006.into()],
            "ItalicAngle" => 0, "Ascent" => 905, "Descent" => -212, "CapHeight" => 716,
            "StemV" => 80,
        });
        let descendant = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "Arial",
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"),
                "Supplement" => 0,
            },
            "FontDescriptor" => descriptor, "DW" => 600,
        });
        let font = document.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "Arial",
            "Encoding" => "Identity-H", "DescendantFonts" => vec![descendant.into()],
        });
        dictionary! { "Font" => dictionary! { "F" => font } }
    });

    let target = dir.join("out.pdf");
    let (result, differences) =
        compressed(&engine, &path, CompressPreset::HighQuality, &target).unwrap();
    assert_eq!(result.fonts, 1);
    assert!(result.after < 60_000, "{result:?}");
    assert_eq!(differences, [0.0]);
    let names = Document::load(&target).unwrap();
    let subset = names.objects.values().any(|object| {
        object
            .as_dict()
            .and_then(|dict| dict.get(b"FontName")?.as_name())
            .is_ok_and(|name| name.ends_with(b"+Arial"))
    });
    assert!(subset);
}

#[test]
fn protected_files_stay_protected() {
    let engine = engine();
    let dir = temp_dir("compress-locked");
    let folder = repo_root().join("tests/corpus/pdfium");
    let mut checked = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("encrypted_hello_world") || !name.ends_with(".pdf") {
            continue;
        }
        for password in ["age", "hôtel", "hotel"] {
            let opts = || OpenOptions {
                password: Some(password.into()),
            };
            let Ok((doc, _)) = engine.open(&path, opts()) else {
                continue;
            };
            let target = dir.join(&name);
            engine
                .compress(doc, CompressPreset::Balanced, &target, &|_, _| true)
                .unwrap();
            assert!(matches!(
                engine.open(&target, OpenOptions::default()),
                Err(EngineError::PasswordRequired)
            ));
            let (copy, info) = engine.open(&target, opts()).unwrap();
            assert!(info.is_encrypted);
            assert_eq!(
                engine.page_text(copy, 0).unwrap(),
                engine.page_text(doc, 0).unwrap()
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn compressing_can_be_stopped() {
    let engine = engine();
    let dir = temp_dir("compress-stop");
    let path = repo_root().join("tests/corpus/generated/scanned-image-only.pdf");
    let (doc, _) = engine.open(&path, OpenOptions::default()).unwrap();
    let target = dir.join("out.pdf");
    let result = engine.compress(doc, CompressPreset::Smallest, &target, &|_, _| false);
    assert!(matches!(result, Err(EngineError::Cancelled)));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

/// Compresses every test file and compares what PDFium draws and reads.
#[test]
fn compressed_files_look_the_same() {
    let engine = engine();
    let dir = temp_dir("compress-corpus");
    let mut files: Vec<PathBuf> = Vec::new();
    for folder in ["pdfium", "generated"] {
        let folder = repo_root().join("tests/corpus").join(folder);
        files.extend(
            std::fs::read_dir(folder)
                .unwrap()
                .map(|e| e.unwrap().path()),
        );
    }
    files.retain(|path| path.extension().is_some_and(|e| e == "pdf"));
    let mut different = Vec::new();
    let mut compared = 0;
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let target = dir.join(&*name);
        match compressed(&engine, path, CompressPreset::Smallest, &target) {
            Ok((result, differences)) => {
                assert!(result.after <= result.before, "{name}");
                eprintln!("{name}: {result:?}");
                compared += differences.len();
                // Pictures lose detail at this preset; everything else stays exactly the same.
                let allowed = if result.pictures > 0 { 4.0 } else { 0.02 };
                if differences.iter().any(|d| *d > allowed) {
                    different.push(format!("{name}: {differences:?}"));
                }
            }
            Err(
                EngineError::NotEditable(_)
                | EngineError::Malformed
                | EngineError::PasswordRequired
                | EngineError::UnsupportedSecurity,
            ) => eprintln!("skipped {name}"),
            Err(err) => panic!("{name}: {err}"),
        }
    }
    assert!(different.is_empty(), "{different:#?}");
    assert!(compared > 40, "only {compared} pages compared");
}
