//! Writes an incremental update (ISO 32000-1, 7.5.6): changed objects, a cross-reference section
//! and a trailer, appended to a file whose existing bytes stay untouched.

use std::io::Write;

use lopdf::{Dictionary, Object, ObjectId, Writer, dictionary};

use crate::error::EngineError;

/// Where and how the update is appended.
pub(super) struct Append<'a> {
    /// Length of the file being extended.
    pub base_len: u64,
    /// Bytes before `%PDF-`; offsets inside a PDF count from the header.
    pub header_offset: u64,
    /// True when the file already ends with a newline.
    pub ends_with_newline: bool,
    /// Offset of the file's current cross-reference section.
    pub prev_xref: u64,
    /// Write a cross-reference stream (the file uses them) instead of a table.
    pub stream: bool,
    /// First object number never used by the file or this update.
    pub next_id: u32,
    /// Trailer entries to carry over: /Root, /Info, /ID and /Encrypt.
    pub trailer: &'a Dictionary,
}

/// The appended bytes, and the offset of the new cross-reference section.
pub(super) struct Section {
    pub bytes: Vec<u8>,
    pub xref: u64,
}

fn write_error(e: impl std::fmt::Display) -> EngineError {
    EngineError::Internal(format!("could not write the update: {e}"))
}

/// Serializes `objects` (sorted by id) as one incremental update.
pub(super) fn section(
    append: &Append<'_>,
    objects: &[(ObjectId, Object)],
) -> Result<Section, EngineError> {
    let mut bytes = Vec::new();
    if !append.ends_with_newline {
        bytes.push(b'\n');
    }
    let start = append.base_len.saturating_sub(append.header_offset);
    let offset = |bytes: &[u8]| start + bytes.len() as u64;

    let mut entries: Vec<(ObjectId, u64)> = Vec::with_capacity(objects.len() + 1);
    for (id, object) in objects {
        entries.push((*id, offset(&bytes)));
        write_object(&mut bytes, *id, object)?;
    }

    let xref = offset(&bytes);
    let mut trailer = append.trailer.clone();
    trailer.set("Prev", as_integer(append.prev_xref));
    if append.stream {
        let id = (append.next_id, 0);
        entries.push((id, xref));
        trailer.set("Type", "XRef");
        trailer.set("Size", i64::from(append.next_id) + 1);
        trailer.set("W", vec![1.into(), 5.into(), 2.into()]);
        let mut index: Vec<Object> = Vec::new();
        let mut table = Vec::new();
        for run in runs(&entries) {
            index.push(i64::from(run[0].0.0).into());
            index.push(as_integer(run.len() as u64));
            for ((_, generation), at) in run {
                table.push(1);
                table.extend_from_slice(&at.to_be_bytes()[3..]);
                table.extend_from_slice(&generation.to_be_bytes());
            }
        }
        trailer.set("Index", index);
        // The cross-reference stream is never encrypted.
        write_object(&mut bytes, id, &lopdf::Stream::new(trailer, table).into())?;
    } else {
        bytes.extend_from_slice(b"xref\n");
        for run in runs(&entries) {
            writeln!(bytes, "{} {}", run[0].0.0, run.len()).map_err(write_error)?;
            for ((_, generation), at) in run {
                writeln!(bytes, "{at:010} {generation:05} n ").map_err(write_error)?;
            }
        }
        trailer.set("Size", i64::from(append.next_id));
        bytes.extend_from_slice(b"trailer\n");
        Writer::write_object(&mut bytes, &Object::Dictionary(trailer)).map_err(write_error)?;
        bytes.push(b'\n');
    }
    write!(bytes, "startxref\n{xref}\n%%EOF\n").map_err(write_error)?;
    Ok(Section { bytes, xref })
}

fn write_object(bytes: &mut Vec<u8>, id: ObjectId, object: &Object) -> Result<(), EngineError> {
    writeln!(bytes, "{} {} obj", id.0, id.1).map_err(write_error)?;
    Writer::write_object(bytes, object).map_err(write_error)?;
    bytes.extend_from_slice(b"\nendobj\n");
    Ok(())
}

fn as_integer(v: u64) -> Object {
    Object::Integer(i64::try_from(v).unwrap_or(i64::MAX))
}

/// Splits entries (sorted by id) into runs of consecutive object numbers.
fn runs(entries: &[(ObjectId, u64)]) -> impl Iterator<Item = &[(ObjectId, u64)]> {
    entries.chunk_by(|a, b| b.0.0 == a.0.0.wrapping_add(1))
}

/// The trailer entries an update carries over from the file.
pub(super) fn carried_trailer(trailer: &Dictionary, encrypt: Option<ObjectId>) -> Dictionary {
    let mut out = dictionary! {};
    for key in ["Root", "Info", "ID"] {
        if let Ok(value) = trailer.get(key.as_bytes()) {
            out.set(key, value.clone());
        }
    }
    if let Some(id) = encrypt {
        out.set("Encrypt", Object::Reference(id));
    }
    out
}
