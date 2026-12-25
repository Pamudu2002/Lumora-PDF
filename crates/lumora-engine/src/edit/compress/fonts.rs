//! Leaves out the characters of embedded fonts that no page uses.
//!
//! Only TrueType fonts whose text names glyphs directly (Identity encoding) are touched: for those
//! it is certain which glyphs are used. They are the ones that tend to be embedded whole.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use subsetter::GlyphRemapper;

use super::super::assemble::references;
use super::super::store::{ObjectStore, is_name};
use super::usage::{Usage, plain};

/// A font whose glyphs in use are known.
struct Font {
    /// The /Type0 font.
    id: ObjectId,
    /// Its /CIDFontType2 descendant.
    descendant: ObjectId,
    descriptor: ObjectId,
    /// Character ids in use.
    used: BTreeSet<u16>,
}

/// Reduces fonts to what is used. Returns how many.
pub(super) fn reduce(document: &mut Document, usage: &Usage) -> u32 {
    if !usage.complete {
        return 0;
    }
    let typed = fonts_for_typing(document);
    let mut by_file: BTreeMap<ObjectId, Vec<Font>> = BTreeMap::new();
    for (id, texts) in &usage.text {
        if !typed.contains(id)
            && let Some((file, font)) = read(document, *id, texts)
        {
            by_file.entry(file).or_default().push(font);
        }
    }
    let uses = count_references(document);
    let mut reduced = 0;
    for (file, fonts) in by_file {
        // Everything that leads to the font file has to be among the fonts found, or characters
        // that something else needs would be lost.
        let once = |ids: BTreeSet<ObjectId>, users: usize| {
            ids.iter()
                .map(|id| uses.get(id).copied().unwrap_or(0))
                .sum::<usize>()
                == users
        };
        let descendants: BTreeSet<ObjectId> = fonts.iter().map(|f| f.descendant).collect();
        let descriptors: BTreeSet<ObjectId> = fonts.iter().map(|f| f.descriptor).collect();
        let whole = once(BTreeSet::from([file]), descriptors.len())
            && once(descriptors, descendants.len())
            && once(descendants.clone(), fonts.len());
        if whole && subset(document, file, &fonts).is_some() {
            reduced += 1;
        }
    }
    reduced
}

/// Fonts that form fields write with: any character can be typed later.
fn fonts_for_typing(document: &Document) -> BTreeSet<ObjectId> {
    let mut found = BTreeSet::new();
    let form = document
        .catalog()
        .ok()
        .and_then(|catalog| document.entry_dict(catalog, b"AcroForm"));
    if let Some(form) = form
        && let Some(resources) = document.entry_dict(form, b"DR")
    {
        let mut queue = Vec::new();
        for (_, value) in resources {
            references(document.resolve(value), &mut |id| queue.push(id));
        }
        while let Some(id) = queue.pop() {
            if found.insert(id)
                && let Some(object) = document.object(id)
            {
                references(object, &mut |id| queue.push(id));
            }
        }
    }
    found
}

fn count_references(document: &Document) -> BTreeMap<ObjectId, usize> {
    let mut counts = BTreeMap::new();
    for object in document.objects.values() {
        references(object, &mut |id| *counts.entry(id).or_insert(0) += 1);
    }
    counts
}

fn read(document: &Document, id: ObjectId, texts: &[Vec<u8>]) -> Option<(ObjectId, Font)> {
    let font = document.dict_at(id)?;
    let identity = |dict: &Dictionary, key: &[u8]| {
        matches!(
            document.entry(dict, key),
            Object::Name(name) if name == b"Identity-H" || name == b"Identity-V" || name == b"Identity"
        )
    };
    if !is_name(font, b"Subtype", b"Type0") || !identity(font, b"Encoding") {
        return None;
    }
    let descendant = document
        .array(font, b"DescendantFonts")
        .first()?
        .as_reference()
        .ok()?;
    let dict = document.dict_at(descendant)?;
    let direct = !dict.has(b"CIDToGIDMap") || identity(dict, b"CIDToGIDMap");
    if !is_name(dict, b"Subtype", b"CIDFontType2") || !direct {
        return None;
    }
    let descriptor = dict.get(b"FontDescriptor").ok()?.as_reference().ok()?;
    let file = document
        .dict_at(descriptor)?
        .get(b"FontFile2")
        .ok()?
        .as_reference()
        .ok()?;
    let used = texts
        .iter()
        .flat_map(|text| text.as_chunks::<2>().0)
        .map(|pair| u16::from_be_bytes(*pair))
        .collect();
    Some((
        file,
        Font {
            id,
            descendant,
            descriptor,
            used,
        },
    ))
}

fn subset(document: &mut Document, file: ObjectId, fonts: &[Font]) -> Option<()> {
    let old = document.object(file)?.as_stream().ok()?;
    let data = plain(old)?;
    let used: BTreeSet<u16> = fonts.iter().flat_map(|f| &f.used).copied().collect();
    let glyphs: Vec<u16> = used.iter().copied().collect();
    let mapper = GlyphRemapper::new_from_glyphs_sorted(&glyphs);
    // Fonts are untrusted input; a panic only means that the font stays.
    let new = catch_unwind(AssertUnwindSafe(|| subsetter::subset(&data, 0, &mapper)))
        .ok()?
        .ok()?;

    // Glyphs have new numbers in the smaller font, while the text on the pages stays as it is.
    let mut map = vec![0_u8; (usize::from(*glyphs.last()?) + 1) * 2];
    for glyph in &glyphs {
        let at = usize::from(*glyph) * 2;
        map[at..at + 2].copy_from_slice(&mapper.get(*glyph)?.to_be_bytes());
    }
    let mut map = Stream::new(Dictionary::new(), map);
    map.compress().ok()?;
    let mut dict = Dictionary::new();
    dict.set("Length1", new.len() as i64);
    let mut new = Stream::new(dict, new);
    new.compress().ok()?;
    if (new.content.len() + map.content.len()) * 10 > old.content.len() * 9 {
        return None;
    }

    document.objects.insert(file, new.into());
    let map = document.add_object(map);
    for font in fonts {
        for id in [font.id, font.descendant] {
            mark_as_subset(document, id, b"BaseFont");
        }
        mark_as_subset(document, font.descriptor, b"FontName");
        let descriptor = document.get_dictionary_mut(font.descriptor).ok()?;
        // Lists the characters in the font, which are fewer now.
        descriptor.remove(b"CIDSet");
        let descendant = document.get_dictionary_mut(font.descendant).ok()?;
        descendant.set("CIDToGIDMap", Object::Reference(map));
    }
    Some(())
}

/// Names of reduced fonts start with six letters and a plus sign.
fn mark_as_subset(document: &mut Document, id: ObjectId, key: &[u8]) {
    let Ok(dict) = document.get_dictionary_mut(id) else {
        return;
    };
    let Ok(name) = dict.get(key).and_then(Object::as_name) else {
        return;
    };
    if name.get(6) == Some(&b'+') {
        return;
    }
    let mut tag: Vec<u8> = (0..6)
        .map(|place| b'A' + (id.0 / 26_u32.pow(place) % 26) as u8)
        .collect();
    tag.push(b'+');
    tag.extend(name);
    dict.set(key.to_vec(), Object::Name(tag));
}
