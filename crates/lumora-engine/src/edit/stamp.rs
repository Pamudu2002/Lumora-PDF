//! Stamps: the built-in ones, and pictures.
//!
//! A stamp's appearance is an outer form that sets the opacity and shows an inner form with the
//! artwork. Changing the opacity only replaces the outer one, which also works for stamps made by
//! other programs.

use std::fmt::Write;

use lopdf::{Dictionary, Object, Stream, dictionary};

use super::appearance::{form, graphics_state};
use super::draw::{font, rounded, show_text};
use super::metrics::{Face, encode};
use crate::annotation::Color;
use crate::error::EngineError;

/// The name given to picture stamps.
pub(super) const IMAGE_STAMP: &str = "Image";

/// The built-in stamps: their PDF name and the text on them.
const BUILT_IN: [(&str, &str); 10] = [
    ("Approved", "APPROVED"),
    ("NotApproved", "NOT APPROVED"),
    ("Draft", "DRAFT"),
    ("Final", "FINAL"),
    ("Completed", "COMPLETED"),
    ("Confidential", "CONFIDENTIAL"),
    ("ForComment", "FOR COMMENT"),
    ("ForPublicRelease", "FOR PUBLIC RELEASE"),
    ("NotForPublicRelease", "NOT FOR PUBLIC RELEASE"),
    ("Void", "VOID"),
];

/// The artwork of a built-in stamp, `w` by `h`; `None` when there is no such stamp.
pub(super) fn built_in(name: &str, color: Color, w: f64, h: f64) -> Option<Stream> {
    let (_, label) = BUILT_IN.iter().find(|(known, _)| *known == name)?;
    let text = encode(label);
    let face = Face::HelveticaBold;
    let border = h * 0.07;
    let inset = border / 2.0;
    let size = (h * 0.52).min((w - h * 0.5).max(1.0) / face.width(&text));
    let [r, g, b] = [color.r, color.g, color.b].map(|c| f64::from(c) / 255.0);
    let mut ops = String::new();
    // Writing to a String can't fail.
    let _ = writeln!(
        ops,
        "{r:.4} {g:.4} {b:.4} RG {r:.4} {g:.4} {b:.4} rg {border:.3} w"
    );
    rounded(&mut ops, [inset, inset, w - inset, h - inset], h * 0.16);
    let _ = writeln!(ops, "S\nBT /{} {size:.3} Tf", face.resource_name());
    // Capitals are 0.718 of the text size high.
    show_text(
        &mut ops,
        (w - face.width(&text) * size) / 2.0,
        (h - 0.718 * size) / 2.0,
        &text,
    );
    ops.push_str("ET");
    let resources = dictionary! {
        "Font" => dictionary! { face.resource_name() => font(face) },
    };
    Some(grouped(form([0.0, 0.0, w, h], None, resources, ops)))
}

/// The artwork of a picture stamp showing the image object `image`.
pub(super) fn picture(image: lopdf::ObjectId, w: f64, h: f64) -> Stream {
    let resources = dictionary! {
        "XObject" => dictionary! { "Im0" => Object::Reference(image) },
    };
    let ops = format!("q {w:.3} 0 0 {h:.3} 0 0 cm /Im0 Do Q");
    grouped(form([0.0, 0.0, w, h], None, resources, ops))
}

/// Makes opacity apply to the artwork as a whole.
fn grouped(mut stream: Stream) -> Stream {
    let group: Dictionary = dictionary! { "Type" => "Group", "S" => "Transparency" };
    stream.dict.set("Group", group);
    stream
}

/// The outer form: shows `inner`, which covers `bbox`, with an opacity.
pub(super) fn outer(
    inner: lopdf::ObjectId,
    bbox: [f64; 4],
    matrix: Option<[f64; 6]>,
    opacity: f32,
) -> Stream {
    let mut resources = graphics_state(opacity, "Normal");
    resources.set(
        "XObject",
        dictionary! { "LmStamp" => Object::Reference(inner) },
    );
    form(bbox, matrix, resources, "/G0 gs /LmStamp Do".into())
}

/// Largest picture accepted, in bytes and in pixels per side.
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_IMAGE_SIDE: u32 = 10_000;
const MAX_IMAGE_PIXELS: u64 = 50_000_000;

/// A picture as PDF objects: the image, and its transparency if it has any.
pub(super) struct Picture {
    pub image: Stream,
    pub mask: Option<Stream>,
}

fn unusable(why: &str) -> EngineError {
    EngineError::InvalidRequest(format!("the picture can't be used: {why}"))
}

fn check_size(width: u32, height: u32) -> Result<(), EngineError> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 {
        Err(unusable("it is empty"))
    } else if width.max(height) > MAX_IMAGE_SIDE || pixels > MAX_IMAGE_PIXELS {
        Err(unusable("it is too large"))
    } else {
        Ok(())
    }
}

/// Width and height of a PNG or JPEG file.
pub fn picture_size(bytes: &[u8]) -> Result<(u32, u32), EngineError> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(unusable("it is too large"));
    }
    let (width, height) = if is_png(bytes) {
        let reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .map_err(|e| unusable(&e.to_string()))?;
        reader.info().size()
    } else {
        let jpeg = jpeg_info(bytes).ok_or_else(|| unusable("it isn't a PNG or JPEG file"))?;
        (jpeg.width, jpeg.height)
    };
    check_size(width, height)?;
    Ok((width, height))
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

fn image_dict(width: u32, height: u32, space: &str) -> Dictionary {
    dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => i64::from(width),
        "Height" => i64::from(height),
        "ColorSpace" => space,
        "BitsPerComponent" => 8,
    }
}

/// Reads a PNG or JPEG file.
pub(super) fn read_picture(bytes: &[u8]) -> Result<Picture, EngineError> {
    let (width, height) = picture_size(bytes)?;
    if is_png(bytes) {
        return read_png(bytes, width, height);
    }
    let jpeg = jpeg_info(bytes).ok_or_else(|| unusable("it isn't a PNG or JPEG file"))?;
    let space = match jpeg.components {
        1 => "DeviceGray",
        3 => "DeviceRGB",
        _ => return Err(unusable("its colors are made for print (CMYK)")),
    };
    let mut dict = image_dict(width, height, space);
    dict.set("Filter", "DCTDecode");
    Ok(Picture {
        image: Stream::new(dict, bytes.to_vec()).with_compression(false),
        mask: None,
    })
}

fn read_png(bytes: &[u8], width: u32, height: u32) -> Result<Picture, EngineError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| unusable(&e.to_string()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| unusable("it is too large"))?;
    let mut data = vec![0; size];
    let info = reader
        .next_frame(&mut data)
        .map_err(|e| unusable(&e.to_string()))?;
    data.truncate(info.buffer_size());
    let (channels, alpha) = match info.color_type {
        png::ColorType::Grayscale => (1, false),
        png::ColorType::GrayscaleAlpha => (2, true),
        png::ColorType::Rgb => (3, false),
        png::ColorType::Rgba => (4, true),
        png::ColorType::Indexed => return Err(unusable("its palette can't be read")),
    };
    let colors = if alpha { channels - 1 } else { channels };
    let mut mask = Vec::new();
    if alpha {
        mask = data
            .iter()
            .skip(colors)
            .step_by(channels)
            .copied()
            .collect();
        data = data
            .chunks(channels)
            .flat_map(|pixel| &pixel[..colors.min(pixel.len())])
            .copied()
            .collect();
    }
    let space = if colors == 1 {
        "DeviceGray"
    } else {
        "DeviceRGB"
    };
    let packed = |dict, data| {
        let mut stream = Stream::new(dict, data);
        stream
            .compress()
            .map_err(|e| unusable(&e.to_string()))
            .map(|()| stream)
    };
    // A mask that hides nothing is left out.
    let mask = if mask.iter().any(|a| *a != 255) {
        Some(packed(image_dict(width, height, "DeviceGray"), mask)?)
    } else {
        None
    };
    Ok(Picture {
        image: packed(image_dict(width, height, space), data)?,
        mask,
    })
}

/// Degrees a photo has to be turned clockwise to be upright: cameras store that in the EXIF data
/// instead of turning the picture. Mirrored pictures don't come from cameras and are left alone.
pub(super) fn upright_turn(bytes: &[u8]) -> i64 {
    match exif_orientation(bytes) {
        Some(3) => 180,
        Some(6) => 90,
        Some(8) => 270,
        _ => 0,
    }
}

fn exif_orientation(bytes: &[u8]) -> Option<u16> {
    let mut rest = bytes.strip_prefix(b"\xff\xd8")?;
    // The EXIF segment is one of the first; the picture itself starts at DA.
    let tiff = loop {
        let [0xff, marker, high, low] = *rest.first_chunk::<4>()? else {
            return None;
        };
        let length = usize::from(u16::from_be_bytes([high, low])).max(2);
        if marker == 0xda {
            return None;
        }
        let segment = rest.get(4..length + 2)?;
        if marker == 0xe1
            && let Some(tiff) = segment.strip_prefix(b"Exif\0\0")
        {
            break tiff;
        }
        rest = rest.get(length + 2..)?;
    };
    let little = match tiff.first_chunk::<2>()? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let pair = *tiff.get(at..)?.first_chunk::<2>()?;
        Some(if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    };
    let long = |at: usize| {
        let four = *tiff.get(at..)?.first_chunk::<4>()?;
        usize::try_from(if little {
            u32::from_le_bytes(four)
        } else {
            u32::from_be_bytes(four)
        })
        .ok()
    };
    let directory = long(4)?;
    let count = usize::from(short(directory)?);
    (0..count)
        .map(|i| directory + 2 + i * 12)
        .find(|entry| short(*entry) == Some(0x0112))
        .and_then(|entry| short(entry + 8))
}

struct JpegInfo {
    width: u32,
    height: u32,
    components: u8,
}

/// Reads the size from a JPEG's frame header.
fn jpeg_info(bytes: &[u8]) -> Option<JpegInfo> {
    let mut rest = bytes.strip_prefix(b"\xff\xd8")?;
    loop {
        // Markers may be padded with extra 0xFF bytes.
        let marker = *rest.iter().find(|b| **b != 0xff)?;
        let start = rest.iter().position(|b| *b != 0xff)?;
        if start == 0 {
            return None;
        }
        rest = rest.get(start + 1..)?;
        if matches!(marker, 0x01 | 0xd0..=0xd8) {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([*rest.first()?, *rest.get(1)?]));
        let segment = rest.get(2..length.max(2))?;
        // Every start-of-frame marker; C4, C8 and CC mean something else.
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let number = |i: usize| -> Option<u32> {
                Some(u32::from(u16::from_be_bytes([
                    *segment.get(i)?,
                    *segment.get(i + 1)?,
                ])))
            };
            return (segment.first() == Some(&8)).then_some(JpegInfo {
                height: number(1)?,
                width: number(3)?,
                components: *segment.get(5)?,
            });
        }
        if marker == 0xda || marker == 0xd9 {
            return None;
        }
        rest = rest.get(length.max(2)..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_which_way_up_a_photo_is() {
        let mut jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xe1\0\x22Exif\0\0II*\0\x08\0\0\0".to_vec();
        // One entry: orientation, a short, one value, 6.
        jpeg.extend([1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0]);
        jpeg.extend(b"\xff\xda\0\x02");
        assert_eq!(upright_turn(&jpeg), 90);
        for cut in 0..jpeg.len() {
            let _ = upright_turn(&jpeg[..cut]);
        }
        assert_eq!(upright_turn(b"\x89PNG\r\n\x1a\n"), 0);
    }

    #[test]
    fn reads_jpeg_headers_and_rejects_junk() {
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xff, 0xc2, 0, 11, 8, 0, 20, 0, 30, 1, 1,
            0x11, 0,
        ];
        assert_eq!(picture_size(&jpeg).unwrap(), (30, 20));
        for cut in 0..jpeg.len() {
            let _ = picture_size(&jpeg[..cut]);
        }
        assert!(picture_size(b"GIF89a").is_err());
        assert!(picture_size(b"\x89PNG\r\n\x1a\nnope").is_err());
        assert!(picture_size(&[]).is_err());
    }
}
