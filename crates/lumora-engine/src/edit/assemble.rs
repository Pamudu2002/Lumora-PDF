//! Making new documents out of pages of others: merging, splitting and extracting.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;

use lopdf::{Dictionary, Document, Object, ObjectId, SaveOptions, dictionary, text_string};

use super::copy::{Copier, Source, empty_document, is_elsewhere};
use super::draft::Draft;
use super::ops::invalid;
use super::outline::{self, Bookmark};
use super::store::ObjectStore;
use super::time::pdf_now;
use crate::error::EngineError;
use crate::pages::{SplitBy, SplitGroup};
use crate::types::PageIndex;

/// The longer side of a picture's page when no page comes before it: A4.
const LONG_SIDE: f64 = 842.0;
/// Bytes a file needs besides its objects, and per object for the table that finds it.
const FILE_OVERHEAD: u64 = 2_048;
const OBJECT_OVERHEAD: u64 = 24;

/// A new document in the making.
pub(crate) struct Assembly {
    draft: Draft<'static>,
    root: ObjectId,
    tree: ObjectId,
    pages: Vec<ObjectId>,
    bookmarks: Vec<Bookmark>,
    version: String,
}

impl Assembly {
    pub(crate) fn new() -> Result<Self, EngineError> {
        let (draft, root, tree) = empty_document()?;
        Ok(Self {
            draft,
            root,
            tree,
            pages: Vec::new(),
            bookmarks: Vec::new(),
            version: "1.7".into(),
        })
    }

    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Adds pages of a document with the bookmarks that lead to them, under a bookmark of their
    /// own if `bookmark` names one.
    pub(crate) fn add_pages(
        &mut self,
        source: &Source,
        pages: Option<&[PageIndex]>,
        bookmark: Option<&str>,
    ) -> Result<(), EngineError> {
        let chosen = source.chosen(pages)?;
        if chosen.is_empty() {
            return Err(invalid("no pages were given"));
        }
        let mut copier = Copier::new(source);
        let new = copier.pages(&mut self.draft, self.root, &chosen)?;
        let bookmarks = outline::copy(source, &mut copier, &mut self.draft)?;
        self.add(new, bookmark, bookmarks);
        if source.version.as_str() > self.version.as_str() {
            self.version.clone_from(&source.version);
        }
        // The language of the first document, for screen readers.
        if let Ok(language) = source.entry(source.root(), b"Lang").as_str()
            && self.pages.len() == chosen.len()
        {
            let language = Object::string_literal(language.to_vec());
            self.draft.change(self.root, |d| d.set("Lang", language));
        }
        Ok(())
    }

    /// Adds a page that shows a picture.
    pub(crate) fn add_picture(
        &mut self,
        bytes: &[u8],
        bookmark: Option<&str>,
    ) -> Result<(), EngineError> {
        let long = self.pages.last().map_or(LONG_SIDE, |page| {
            let shown = self.draft.shown_box(*page);
            (shown[2] - shown[0]).max(shown[3] - shown[1])
        });
        let page = super::pages::picture_page(&mut self.draft, bytes, long)?;
        self.add(vec![page], bookmark, Vec::new());
        Ok(())
    }

    fn add(&mut self, pages: Vec<ObjectId>, title: Option<&str>, below: Vec<Bookmark>) {
        if let (Some(title), Some(first)) = (title, pages.first()) {
            self.bookmarks.push(Bookmark {
                title: text_string(title),
                target: Some(("Dest", vec![Object::Reference(*first), "Fit".into()].into())),
                style: Vec::new(),
                open: false,
                children: below,
            });
        } else {
            self.bookmarks.extend(below);
        }
        self.pages.extend(pages);
    }

    /// The finished document.
    pub(crate) fn finish(mut self) -> Result<Document, EngineError> {
        self.draft.set_pages(self.tree, &self.pages);
        outline::write(&mut self.draft, self.root, self.bookmarks)?;
        let now = pdf_now();
        let info = self.draft.add(dictionary! {
            "Producer" => text_string("Lumora PDF"),
            "CreationDate" => Object::string_literal(now.clone()),
            "ModDate" => Object::string_literal(now),
        })?;
        let (objects, next_id) = self.draft.finish();
        let mut document = Document::new();
        document.version = self.version;
        document.objects = objects;
        document.max_id = next_id - 1;
        document.trailer = dictionary! {
            "Root" => Object::Reference(self.root),
            "Info" => Object::Reference(info),
            "ID" => file_id(&document),
        };
        Ok(document)
    }
}

/// An identifier for a new file: different for every file, but not a secret.
fn file_id(document: &Document) -> Object {
    let mut hasher = DefaultHasher::new();
    std::time::SystemTime::now().hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    document.max_id.hash(&mut hasher);
    let first = hasher.finish();
    first.hash(&mut hasher);
    let mut bytes = first.to_be_bytes().to_vec();
    bytes.extend(hasher.finish().to_be_bytes());
    let id = Object::String(bytes, lopdf::StringFormat::Hexadecimal);
    vec![id.clone(), id].into()
}

/// Writes a document as a new file, with its small objects compressed.
pub(crate) fn write(document: &mut Document, target: &mut dyn Write) -> std::io::Result<()> {
    let options = SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .compression_level(6)
        .build();
    let mut target = std::io::BufWriter::with_capacity(1 << 20, target);
    document.save_with_options(&mut target, options)?;
    target.flush()
}

/// Divides a document's pages into the files of a split.
pub(crate) fn plan(source: &Source, by: &SplitBy) -> Result<Vec<SplitGroup>, EngineError> {
    let total = source.page_count();
    let starts: Vec<(usize, Option<String>)> = match by {
        SplitBy::Pages { count: 0 } => return Err(invalid("a file needs at least one page")),
        SplitBy::Pages { count } => (0..total)
            .step_by(*count as usize)
            .map(|start| (start, None))
            .collect(),
        SplitBy::Bookmarks => bookmark_starts(source)?,
        SplitBy::Size { max_bytes } => size_starts(source, u64::from(*max_bytes)),
    };
    let ends = starts
        .iter()
        .skip(1)
        .map(|(start, _)| *start)
        .chain([total]);
    Ok(starts
        .iter()
        .zip(ends)
        .map(|((start, title), end)| SplitGroup {
            pages: (*start..end).map(|page| page as PageIndex).collect(),
            title: title.clone(),
        })
        .collect())
}

fn bookmark_starts(source: &Source) -> Result<Vec<(usize, Option<String>)>, EngineError> {
    let mut starts: Vec<(usize, Option<String>)> = outline::first_level(source)
        .into_iter()
        .filter_map(|(title, page)| {
            let index = source.page_ids().iter().position(|id| *id == page)?;
            Some((index, Some(title)))
        })
        .collect();
    if starts.is_empty() {
        return Err(invalid("the document has no bookmarks"));
    }
    // Stable, so the first bookmark of a page names its file.
    starts.sort_by_key(|(page, _)| *page);
    starts.dedup_by_key(|(page, _)| *page);
    if starts[0].0 > 0 {
        starts.insert(0, (0, None));
    }
    Ok(starts)
}

/// Fills each file with pages until the next one wouldn't fit. Sizes are counted without the
/// compression that writing adds, so files come out a little smaller than allowed, never larger.
fn size_starts(source: &Source, max_bytes: u64) -> Vec<(usize, Option<String>)> {
    let mut starts = vec![(0, None)];
    let mut used: BTreeSet<ObjectId> = BTreeSet::new();
    let mut size = FILE_OVERHEAD;
    for (index, page) in source.page_ids().iter().enumerate() {
        let (added, objects) = new_bytes(source, *page, &used);
        if size + added > max_bytes && !used.is_empty() {
            starts.push((index, None));
            used.clear();
            let (all, objects) = new_bytes(source, *page, &used);
            size = FILE_OVERHEAD + all;
            used.extend(objects);
        } else {
            size += added;
            used.extend(objects);
        }
    }
    starts
}

/// Bytes a page adds to a file that already has some objects, and the objects it brings.
fn new_bytes(
    source: &Source,
    page: ObjectId,
    used: &BTreeSet<ObjectId>,
) -> (u64, BTreeSet<ObjectId>) {
    let mut found = BTreeSet::from([page]);
    let mut queue = vec![page];
    let mut size = 0;
    while let Some(id) = queue.pop() {
        let Some(object) = source.object(id) else {
            continue;
        };
        size += OBJECT_OVERHEAD + written_length(object);
        let mut refer = |target: ObjectId| {
            let skip = used.contains(&target)
                || source.dict_at(target).is_some_and(is_elsewhere)
                || !found.insert(target);
            if !skip {
                queue.push(target);
            }
        };
        references(object, &mut refer);
        if id == page {
            for key in [&b"Resources"[..], b"MediaBox", b"CropBox"] {
                if let Some(value) = source.inherited_raw(page, key) {
                    references(value, &mut refer);
                    size += written_length(value);
                }
            }
        }
    }
    (size, found)
}

fn written_length(object: &Object) -> u64 {
    match object {
        Object::Stream(stream) => {
            stream.content.len() as u64
                + 32
                + written_length(&Object::Dictionary(stream.dict.clone()))
        }
        other => {
            let mut bytes = Vec::new();
            // Writing to memory can't fail.
            let _ = lopdf::Writer::write_object(&mut bytes, other);
            bytes.len() as u64
        }
    }
}

/// Calls `found` with every reference in an object.
pub(super) fn references(object: &Object, found: &mut impl FnMut(ObjectId)) {
    let mut in_dict = |dict: &Dictionary| {
        for (_, value) in dict {
            references(value, found);
        }
    };
    match object {
        Object::Reference(id) => found(*id),
        Object::Array(items) => items.iter().for_each(|item| references(item, found)),
        Object::Dictionary(dict) => in_dict(dict),
        Object::Stream(stream) => in_dict(&stream.dict),
        _ => {}
    }
}
