//! Making a document smaller: fewer pixels in pictures, fewer characters in fonts, nothing unused
//! and nothing twice. The pages keep their looks within what the preset allows.

mod duplicates;
mod fonts;
mod pictures;
mod usage;

use std::collections::BTreeSet;

use lopdf::{Document, Object, ObjectId};

use super::store::ObjectStore;
use crate::error::EngineError;
use crate::pages::{CompressPreset, Progress};

impl ObjectStore for Document {
    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }
}

/// What was made smaller.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Reduced {
    pub pictures: u32,
    pub fonts: u32,
    pub signatures: u32,
}

/// Makes a decrypted document smaller. The caller writes it.
pub(crate) fn compress(
    document: &mut Document,
    preset: CompressPreset,
    progress: Progress<'_>,
) -> Result<Reduced, EngineError> {
    let catalog = document.catalog().cloned().unwrap_or_default();
    let pages = document.pages_of(&catalog);
    let signatures = drop_signatures(document);
    drop_leftovers(document, &pages);
    let usage = usage::scan(document, &pages);
    let fonts = fonts::reduce(document, &usage);
    let pictures = pictures::reduce(document, &usage, preset, progress)?;
    for object in document.objects.values_mut() {
        if let Object::Stream(stream) = object
            && !stream.dict.has(b"Filter")
        {
            // Left as it is when that doesn't make it smaller.
            let _ = stream.compress();
        }
    }
    duplicates::remove(document);
    document.prune_objects();
    Ok(Reduced {
        pictures,
        fonts,
        signatures,
    })
}

/// Takes out signatures, which cover the bytes of the file as it was. Left in, they would look as
/// if someone had tampered with the document. What they show on the page stays.
fn drop_signatures(document: &mut Document) -> u32 {
    let is_signature = |object: &Object| object.as_dict().is_ok_and(|dict| dict.has(b"ByteRange"));
    let mut found = 0;
    for object in document.objects.values_mut() {
        if is_signature(object) {
            *object = Object::Null;
            found += 1;
        } else if let Ok(field) = object.as_dict_mut()
            && field.get(b"V").is_ok_and(is_signature)
        {
            field.remove(b"V");
            found += 1;
        }
    }
    if found > 0
        && let Ok(catalog) = document.catalog_mut()
    {
        // What the signatures allowed to be changed.
        catalog.remove(b"Perms");
    }
    found
}

/// Drops deleted pages, which links and bookmarks can still refer to, and things that only the
/// program that made the document needs.
fn drop_leftovers(document: &mut Document, pages: &[ObjectId]) {
    let shown: BTreeSet<ObjectId> = pages.iter().copied().collect();
    let gone: BTreeSet<ObjectId> = document
        .objects
        .iter()
        .filter(|(id, object)| {
            !shown.contains(id)
                && object
                    .as_dict()
                    .is_ok_and(|dict| super::store::is_name(dict, b"Type", b"Page"))
        })
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        document.objects.insert(id, Object::Null);
    }
    for object in document.objects.values_mut() {
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &mut stream.dict,
            _ => continue,
        };
        for key in [&b"PieceInfo"[..], b"Thumb"] {
            dict.remove(key);
        }
    }
}
