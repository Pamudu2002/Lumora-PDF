//! Copying pages from one document into another.
//!
//! Everything a page uses comes along: contents, fonts, pictures, annotations, form fields and
//! layers. References to pages that aren't copied are dropped, so a page never drags the rest of
//! its document with it.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary, text_string};

use super::draft::Draft;
use super::store::{ObjectStore, is_name};
use crate::error::EngineError;
use crate::types::PageIndex;

/// Most name tree nodes and form field levels visited (hostile files contain loops).
const MAX_NODES: usize = 100_000;
const MAX_FIELD_DEPTH: usize = 32;

/// A document that pages are copied from.
pub(crate) struct Source {
    objects: BTreeMap<ObjectId, Object>,
    pages: Vec<ObjectId>,
    root: Dictionary,
    pub(super) version: String,
    /// Places in the document that links refer to by name.
    names: BTreeMap<Vec<u8>, Object>,
}

impl ObjectStore for Source {
    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }
}

impl Source {
    /// Reads a PDF file.
    pub(crate) fn parse(bytes: &[u8], password: Option<&str>) -> Result<Self, EngineError> {
        Self::new(super::parse_unlocked(bytes, password)?)
    }

    pub(super) fn new(document: Document) -> Result<Self, EngineError> {
        let root = document.catalog().cloned().unwrap_or_default();
        let mut source = Self {
            pages: Vec::new(),
            root,
            version: document.version,
            objects: document.objects,
            names: BTreeMap::new(),
        };
        source.pages = source.pages_of(&source.root);
        if source.pages.is_empty() {
            return Err(EngineError::Malformed);
        }
        source.names = source.read_names();
        Ok(source)
    }

    pub(super) fn into_objects(self) -> BTreeMap<ObjectId, Object> {
        self.objects
    }

    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(super) fn root(&self) -> &Dictionary {
        &self.root
    }

    pub(super) fn page_ids(&self) -> &[ObjectId] {
        &self.pages
    }

    /// The ids of some pages, or of all.
    pub(super) fn chosen(&self, pages: Option<&[PageIndex]>) -> Result<Vec<ObjectId>, EngineError> {
        let Some(pages) = pages else {
            return Ok(self.pages.clone());
        };
        pages
            .iter()
            .map(|page| {
                self.pages
                    .get(*page as usize)
                    .copied()
                    .ok_or(EngineError::PageOutOfRange {
                        page: *page,
                        page_count: self.pages.len() as u32,
                    })
            })
            .collect()
    }

    fn read_names(&self) -> BTreeMap<Vec<u8>, Object> {
        let mut names = BTreeMap::new();
        // PDF 1.1 kept them in a dictionary, later versions in a tree.
        if let Some(old) = self.entry_dict(&self.root, b"Dests") {
            for (name, place) in old {
                names.insert(name.clone(), self.place(place));
            }
        }
        let tree = self
            .entry_dict(&self.root, b"Names")
            .and_then(|names| self.entry_dict(names, b"Dests"));
        let mut queue: Vec<&Dictionary> = tree.into_iter().collect();
        let mut visited = 0;
        while let Some(node) = queue.pop() {
            visited += 1;
            if visited > MAX_NODES {
                break;
            }
            for pair in self.array(node, b"Names").as_chunks::<2>().0 {
                if let Ok(name) = self.resolve(&pair[0]).as_str() {
                    names.insert(name.to_vec(), self.place(&pair[1]));
                }
            }
            let kids = self.array(node, b"Kids");
            queue.extend(kids.iter().filter_map(|k| self.resolve(k).as_dict().ok()));
        }
        names
    }

    /// A destination, without the dictionary it may be wrapped in.
    fn place(&self, object: &Object) -> Object {
        match self.resolve(object) {
            Object::Dictionary(dict) => self.entry(dict, b"D").clone(),
            other => other.clone(),
        }
    }

    /// A destination as an array that starts with its page; `None` when it leads nowhere.
    pub(super) fn destination(&self, object: &Object) -> Option<Vec<Object>> {
        let place = match self.resolve(object) {
            Object::String(name, _) | Object::Name(name) => self.names.get(name)?,
            other => other,
        };
        let items = place.as_array().ok()?;
        items.first()?.as_reference().ok()?;
        Some(items.clone())
    }
}

/// Copies pages of a [`Source`] into a [`Draft`], each object once.
pub(super) struct Copier<'s> {
    source: &'s Source,
    /// The new id of everything copied or about to be.
    map: BTreeMap<ObjectId, ObjectId>,
    queue: Vec<ObjectId>,
    /// Form fields on the copied pages.
    widgets: BTreeSet<ObjectId>,
}

impl<'s> Copier<'s> {
    pub(super) fn new(source: &'s Source) -> Self {
        Self {
            source,
            map: BTreeMap::new(),
            queue: Vec::new(),
            widgets: BTreeSet::new(),
        }
    }

    /// The copy of an object, if it was copied.
    pub(super) fn copied(&self, id: ObjectId) -> Option<ObjectId> {
        self.map.get(&id).copied()
    }

    /// Copies pages with everything they use, and returns their new ids. `root` is the catalog of
    /// the document they go to; form fields and layers are added to it. Call this once.
    pub(super) fn pages(
        &mut self,
        draft: &mut Draft<'_>,
        root: ObjectId,
        pages: &[ObjectId],
    ) -> Result<Vec<ObjectId>, EngineError> {
        // Every page gets its id first, so links between them survive.
        let mut unique = Vec::new();
        for id in pages {
            if !self.map.contains_key(id) {
                self.map.insert(*id, draft.allocate()?);
                unique.push(*id);
                if let Some(page) = self.source.dict_at(*id) {
                    self.widgets.extend(self.widgets_on(page));
                }
            }
        }
        for id in unique {
            let page = self.page(draft, id)?;
            draft.set(self.map[&id], page);
        }
        self.drain(draft)?;
        self.add_form(draft, root)?;
        self.add_layers(draft, root)?;
        // Form and layer settings can use fonts and the like of their own.
        self.drain(draft)?;

        let mut used = BTreeSet::new();
        pages
            .iter()
            .map(|id| {
                let copy = self.map[id];
                if used.insert(copy) {
                    Ok(copy)
                } else {
                    super::pages::duplicate(draft, copy)
                }
            })
            .collect()
    }

    fn widgets_on(&self, page: &Dictionary) -> Vec<ObjectId> {
        self.source
            .array(page, b"Annots")
            .iter()
            .filter_map(|o| o.as_reference().ok())
            .filter(|id| {
                self.source
                    .dict_at(*id)
                    .is_some_and(|d| is_name(d, b"Subtype", b"Widget"))
            })
            .collect()
    }

    fn page(&mut self, draft: &mut Draft<'_>, id: ObjectId) -> Result<Dictionary, EngineError> {
        let source = self.source;
        let mut page = source.dict_at(id).cloned().unwrap_or_default();
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if !page.has(key.as_bytes())
                && let Some(value) = source.inherited_raw(id, key.as_bytes())
            {
                page.set(key, value.clone());
            }
        }
        if !page.has(b"MediaBox") {
            page.set("MediaBox", vec![0.into(), 0.into(), 612.into(), 792.into()]);
        }
        // Article threads and the parent run through the whole document.
        for key in [&b"Parent"[..], b"B"] {
            page.remove(key);
        }
        let mut page = self.dict(draft, &page)?;
        page.set("Type", "Page");
        Ok(page)
    }

    /// Copies everything that copied objects refer to.
    fn drain(&mut self, draft: &mut Draft<'_>) -> Result<(), EngineError> {
        while let Some(id) = self.queue.pop() {
            let Some(object) = self.source.object(id) else {
                continue;
            };
            let copy = self.value(draft, object)?;
            draft.set(self.map[&id], copy);
        }
        Ok(())
    }

    pub(super) fn value(
        &mut self,
        draft: &mut Draft<'_>,
        object: &Object,
    ) -> Result<Object, EngineError> {
        Ok(match object {
            Object::Reference(id) => self.reference(draft, *id)?,
            Object::Array(items) => {
                let items: Result<Vec<_>, _> =
                    items.iter().map(|item| self.value(draft, item)).collect();
                Object::Array(items?)
            }
            Object::Dictionary(dict) => self.dict(draft, dict)?.into(),
            Object::Stream(stream) => {
                let mut copy = Stream::new(self.dict(draft, &stream.dict)?, stream.content.clone());
                copy.allows_compression = stream.allows_compression;
                copy.into()
            }
            other => other.clone(),
        })
    }

    fn reference(&mut self, draft: &mut Draft<'_>, id: ObjectId) -> Result<Object, EngineError> {
        if let Some(copy) = self.map.get(&id) {
            return Ok(Object::Reference(*copy));
        }
        match self.source.object(id) {
            None | Some(Object::Null) => return Ok(Object::Null),
            Some(Object::Dictionary(dict)) => {
                let other_widget =
                    is_name(dict, b"Subtype", b"Widget") && !self.widgets.contains(&id);
                if is_elsewhere(dict) || other_widget {
                    return Ok(Object::Null);
                }
            }
            Some(_) => {}
        }
        let copy = draft.allocate()?;
        self.map.insert(id, copy);
        self.queue.push(id);
        Ok(Object::Reference(copy))
    }

    fn dict(
        &mut self,
        draft: &mut Draft<'_>,
        dict: &Dictionary,
    ) -> Result<Dictionary, EngineError> {
        let goes_to = is_name(dict, b"S", b"GoTo");
        // The copy is a changed document, so a signature on it would always show as broken.
        let signed = is_name(dict, b"FT", b"Sig");
        let mut copy = Dictionary::new();
        for (key, value) in dict {
            match key.as_slice() {
                // Numbers in the accessibility tree of the other document.
                b"StructParent" | b"StructParents" => continue,
                b"V" | b"Lock" if signed => continue,
                b"Dest" => {
                    if let Some(place) = self.destination(draft, value)? {
                        copy.set("Dest", place);
                    }
                    continue;
                }
                b"D" if goes_to => {
                    if let Some(place) = self.destination(draft, value)? {
                        copy.set("D", place);
                    }
                    continue;
                }
                _ => {}
            }
            copy.set(key.clone(), self.value(draft, value)?);
        }
        // Fields list their widgets; the ones on other pages are gone.
        if (copy.has(b"FT") || copy.has(b"T"))
            && let Ok(kids) = copy.get_mut(b"Kids").and_then(Object::as_array_mut)
        {
            kids.retain(|kid| !kid.is_null());
        }
        Ok(copy)
    }

    /// A destination in the copy; `None` when it leads to a page that isn't copied.
    pub(super) fn destination(
        &mut self,
        draft: &mut Draft<'_>,
        object: &Object,
    ) -> Result<Option<Object>, EngineError> {
        let Some(place) = self.source.destination(object) else {
            return Ok(None);
        };
        let copy = self.value(draft, &Object::Array(place))?;
        let leads = copy
            .as_array()
            .is_ok_and(|items| items.first().is_some_and(|page| !page.is_null()));
        Ok(leads.then_some(copy))
    }

    /// Adds the fields on the copied pages to the form of the document.
    fn add_form(&mut self, draft: &mut Draft<'_>, root: ObjectId) -> Result<(), EngineError> {
        let source = self.source;
        let mut fields: Vec<ObjectId> = Vec::new();
        for widget in &self.widgets {
            let mut top = *widget;
            for _ in 0..MAX_FIELD_DEPTH {
                let parent = source
                    .dict_at(top)
                    .and_then(|d| d.get(b"Parent").ok()?.as_reference().ok());
                match parent {
                    Some(parent) => top = parent,
                    None => break,
                }
            }
            if let Some(copy) = self.copied(top)
                && !fields.contains(&copy)
            {
                fields.push(copy);
            }
        }
        if fields.is_empty() {
            return Ok(());
        }
        let theirs = source
            .entry_dict(source.root(), b"AcroForm")
            .cloned()
            .unwrap_or_default();
        let form = draft.own_entry(root, "AcroForm")?;
        self.add_defaults(draft, form, &theirs)?;

        let current = draft.dict_at(form).cloned().unwrap_or_default();
        let mut entries = draft.array(&current, b"Fields").to_vec();
        let name = |draft: &Draft<'_>, id: ObjectId| -> Option<Vec<u8>> {
            Some(
                draft
                    .entry(draft.dict_at(id)?, b"T")
                    .as_str()
                    .ok()?
                    .to_vec(),
            )
        };
        let mut taken: BTreeSet<Vec<u8>> = entries
            .iter()
            .filter_map(|o| name(draft, o.as_reference().ok()?))
            .collect();
        for field in fields {
            // Fields with the same name share their value, which would mix up the two forms.
            if let Some(wanted) = name(draft, field)
                && !taken.insert(wanted.clone())
            {
                let text = Object::string_literal(wanted);
                let text = lopdf::decode_text_string(&text).unwrap_or_default();
                let free = (2..)
                    .map(|n| text_string(&format!("{text} ({n})")))
                    .find(|name| {
                        name.as_str()
                            .is_ok_and(|bytes| taken.insert(bytes.to_vec()))
                    });
                if let Some(free) = free {
                    draft.change(field, |d| d.set("T", free));
                }
            }
            entries.push(Object::Reference(field));
        }
        draft.change(form, |d| d.set("Fields", entries));
        Ok(())
    }

    /// Takes over the fonts and settings the copied fields rely on, where the form has none.
    fn add_defaults(
        &mut self,
        draft: &mut Draft<'_>,
        form: ObjectId,
        theirs: &Dictionary,
    ) -> Result<(), EngineError> {
        for key in ["DA", "Q", "NeedAppearances"] {
            if let Ok(value) = theirs.get(key.as_bytes())
                && !draft.dict_at(form).is_some_and(|d| d.has(key.as_bytes()))
            {
                let value = self.value(draft, value)?;
                draft.change(form, |d| d.set(key, value));
            }
        }
        let Some(resources) = self.source.entry_dict(theirs, b"DR") else {
            return Ok(());
        };
        let ours = draft.own_entry(form, "DR")?;
        for (kind, group) in resources {
            let Ok(group) = self.source.resolve(group).as_dict() else {
                continue;
            };
            let kind = String::from_utf8_lossy(kind).into_owned();
            let target = draft.own_entry(ours, &kind)?;
            for (name, value) in group {
                if !draft.dict_at(target).is_some_and(|d| d.has(name)) {
                    let value = self.value(draft, value)?;
                    draft.change(target, |d| d.set(name.clone(), value));
                }
            }
        }
        Ok(())
    }

    /// Adds the layers of the copied pages, so hidden ones stay hidden.
    fn add_layers(&mut self, draft: &mut Draft<'_>, root: ObjectId) -> Result<(), EngineError> {
        let source = self.source;
        let Some(theirs) = source.entry_dict(source.root(), b"OCProperties") else {
            return Ok(());
        };
        let used: Vec<(ObjectId, ObjectId)> = source
            .array(theirs, b"OCGs")
            .iter()
            .filter_map(|o| o.as_reference().ok())
            .filter_map(|id| Some((id, self.copied(id)?)))
            .collect();
        if used.is_empty() {
            return Ok(());
        }
        let no_config = Dictionary::new();
        let config = source.entry_dict(theirs, b"D").unwrap_or(&no_config);
        let listed = |key: &[u8]| -> BTreeSet<ObjectId> {
            source
                .array(config, key)
                .iter()
                .filter_map(|o| o.as_reference().ok())
                .collect()
        };
        let (on, off) = (listed(b"ON"), listed(b"OFF"));
        let all_off = is_name(config, b"BaseState", b"OFF");
        let hidden: Vec<Object> = used
            .iter()
            .filter(|(id, _)| off.contains(id) || (all_off && !on.contains(id)))
            .map(|(_, copy)| Object::Reference(*copy))
            .collect();
        let all: Vec<Object> = used.iter().map(|(_, c)| Object::Reference(*c)).collect();

        let layers = draft.own_entry(root, "OCProperties")?;
        let defaults = draft.own_entry(layers, "D")?;
        let mut append = |id: ObjectId, key: &str, items: Vec<Object>| {
            let dict = draft.dict_at(id).cloned().unwrap_or_default();
            let mut list = draft.array(&dict, key.as_bytes()).to_vec();
            list.extend(items);
            draft.change(id, |d| d.set(key, list));
        };
        append(layers, "OCGs", all.clone());
        append(defaults, "Order", all);
        if !hidden.is_empty() {
            append(defaults, "OFF", hidden);
        }
        Ok(())
    }
}

/// True for the parts of a document that copying a page doesn't bring along.
pub(super) fn is_elsewhere(dict: &Dictionary) -> bool {
    [&b"Page"[..], b"Pages", b"Catalog", b"StructTreeRoot"]
        .iter()
        .any(|kind| is_name(dict, b"Type", kind))
}

/// A new, empty document: its draft, catalog and page tree.
pub(super) fn empty_document() -> Result<(Draft<'static>, ObjectId, ObjectId), EngineError> {
    let mut draft = Draft::new();
    let tree = draft.allocate()?;
    let root = draft.add(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(tree),
    })?;
    Ok((draft, root, tree))
}
