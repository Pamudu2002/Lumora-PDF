//! Bookmarks: reading them from a document and writing them into a new one.

use lopdf::{Dictionary, Object, ObjectId, dictionary};

use super::copy::{Copier, Source};
use super::draft::Draft;
use super::store::{ObjectStore, is_name};
use crate::error::EngineError;

/// Limits for hostile files, whose bookmarks can loop.
const MAX_DEPTH: usize = 32;
const MAX_BOOKMARKS: usize = 50_000;

/// A bookmark that is about to be written.
pub(super) struct Bookmark {
    pub title: Object,
    /// Where it leads: a /Dest or an /A entry.
    pub target: Option<(&'static str, Object)>,
    /// Color and text style, as in the original.
    pub style: Vec<(&'static str, Object)>,
    pub open: bool,
    pub children: Vec<Bookmark>,
}

/// The dictionaries of the bookmarks under `parent`, in order.
fn children<'s>(source: &'s Source, parent: &'s Dictionary) -> Vec<&'s Dictionary> {
    let mut found = Vec::new();
    let mut next = source.entry_dict(parent, b"First");
    while let Some(item) = next {
        found.push(item);
        if found.len() >= MAX_BOOKMARKS {
            break;
        }
        next = source.entry_dict(item, b"Next");
    }
    found
}

/// The page a bookmark leads to, and how.
fn destination(source: &Source, item: &Dictionary) -> Option<Vec<Object>> {
    if let Ok(place) = item.get(b"Dest") {
        return source.destination(place);
    }
    let action = source.entry_dict(item, b"A")?;
    if is_name(action, b"S", b"GoTo") {
        source.destination(action.get(b"D").ok()?)
    } else {
        None
    }
}

/// The bookmarks of the first level: their titles and the pages they lead to.
pub(super) fn first_level(source: &Source) -> Vec<(String, ObjectId)> {
    let Some(outline) = source.entry_dict(source.root(), b"Outlines") else {
        return Vec::new();
    };
    children(source, outline)
        .into_iter()
        .filter_map(|item| {
            let title = lopdf::decode_text_string(source.entry(item, b"Title")).ok()?;
            let place = destination(source, item)?;
            Some((title, place.first()?.as_reference().ok()?))
        })
        .collect()
}

/// The bookmarks that lead to copied pages (or to the web), with the ones they are under.
pub(super) fn copy(
    source: &Source,
    copier: &mut Copier<'_>,
    draft: &mut Draft<'_>,
) -> Result<Vec<Bookmark>, EngineError> {
    let Some(outline) = source.entry_dict(source.root(), b"Outlines") else {
        return Ok(Vec::new());
    };
    let mut left = MAX_BOOKMARKS;
    copy_level(source, copier, draft, outline, 0, &mut left)
}

fn copy_level(
    source: &Source,
    copier: &mut Copier<'_>,
    draft: &mut Draft<'_>,
    parent: &Dictionary,
    depth: usize,
    left: &mut usize,
) -> Result<Vec<Bookmark>, EngineError> {
    let mut found = Vec::new();
    if depth > MAX_DEPTH {
        return Ok(found);
    }
    for item in children(source, parent) {
        if *left == 0 {
            break;
        }
        *left -= 1;
        let below = copy_level(source, copier, draft, item, depth + 1, left)?;
        let target = if let Some(place) = destination(source, item) {
            copier
                .destination(draft, &Object::Array(place))?
                .map(|place| ("Dest", place))
        } else if let Some(action) = source
            .entry_dict(item, b"A")
            .filter(|a| is_name(a, b"S", b"URI"))
        {
            let link = source.entry(action, b"URI").clone();
            Some(("A", dictionary! { "S" => "URI", "URI" => link }.into()))
        } else {
            None
        };
        if target.is_none() && below.is_empty() {
            continue;
        }
        let style = ["C", "F"]
            .iter()
            .map(|key| (*key, source.entry(item, key.as_bytes()).clone()))
            .filter(|(_, value)| !value.is_null())
            .collect();
        found.push(Bookmark {
            title: source.entry(item, b"Title").clone(),
            target,
            style,
            open: source
                .entry(item, b"Count")
                .as_i64()
                .is_ok_and(|count| count > 0),
            children: below,
        });
    }
    Ok(found)
}

/// Writes bookmarks into a document that has none.
pub(super) fn write(
    draft: &mut Draft<'_>,
    root: ObjectId,
    bookmarks: Vec<Bookmark>,
) -> Result<(), EngineError> {
    if bookmarks.is_empty() {
        return Ok(());
    }
    let outline = draft.allocate()?;
    let mut entries = dictionary! { "Type" => "Outlines" };
    write_level(draft, outline, &mut entries, true, bookmarks)?;
    draft.set(outline, entries);
    draft.change(root, |d| d.set("Outlines", Object::Reference(outline)));
    Ok(())
}

/// Writes the bookmarks under `parent` and links them. Returns how many show when it is open.
fn write_level(
    draft: &mut Draft<'_>,
    parent: ObjectId,
    entries: &mut Dictionary,
    open: bool,
    bookmarks: Vec<Bookmark>,
) -> Result<i64, EngineError> {
    let ids = bookmarks
        .iter()
        .map(|_| draft.allocate())
        .collect::<Result<Vec<_>, _>>()?;
    let (Some(first), Some(last)) = (ids.first(), ids.last()) else {
        return Ok(0);
    };
    entries.set("First", Object::Reference(*first));
    entries.set("Last", Object::Reference(*last));
    let mut shown = 0;
    for (i, bookmark) in bookmarks.into_iter().enumerate() {
        let mut item = dictionary! {
            "Title" => bookmark.title,
            "Parent" => Object::Reference(parent),
        };
        if i > 0 {
            item.set("Prev", Object::Reference(ids[i - 1]));
        }
        if let Some(next) = ids.get(i + 1) {
            item.set("Next", Object::Reference(*next));
        }
        for (key, value) in bookmark.target.into_iter().chain(bookmark.style) {
            item.set(key, value);
        }
        shown += 1 + write_level(draft, ids[i], &mut item, bookmark.open, bookmark.children)?;
        draft.set(ids[i], item);
    }
    // A negative count means that the ones below are folded away.
    entries.set("Count", if open { shown } else { -shown });
    Ok(if open { shown } else { 0 })
}
