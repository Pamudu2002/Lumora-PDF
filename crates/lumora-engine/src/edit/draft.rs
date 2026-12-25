//! Objects being made: on top of an open document, or for a new one.

use std::collections::BTreeMap;

use lopdf::{Dictionary, Object, ObjectId, dictionary};

use super::EditState;
use super::store::ObjectStore;
use crate::error::EngineError;

/// Page attributes that can come from the page tree.
const INHERITED: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

/// New and changed objects, over those of a document (if any).
pub(super) struct Draft<'a> {
    base: Option<&'a EditState>,
    pub objects: BTreeMap<ObjectId, Object>,
    next_id: u32,
}

impl ObjectStore for Draft<'_> {
    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects
            .get(&id)
            .or_else(|| self.base.and_then(|base| base.object(id)))
    }
}

impl<'a> Draft<'a> {
    /// A draft of changes to a document.
    pub(super) fn over(base: &'a EditState) -> Self {
        Self {
            base: Some(base),
            objects: BTreeMap::new(),
            next_id: base.next_id,
        }
    }

    /// The objects and the first number that is still free.
    pub(super) fn finish(self) -> (BTreeMap<ObjectId, Object>, u32) {
        (self.objects, self.next_id)
    }

    pub(super) fn allocate(&mut self) -> Result<ObjectId, EngineError> {
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| EngineError::NotEditable("no free object numbers".into()))?;
        Ok((id, 0))
    }

    pub(super) fn add(&mut self, object: impl Into<Object>) -> Result<ObjectId, EngineError> {
        let id = self.allocate()?;
        self.objects.insert(id, object.into());
        Ok(id)
    }

    pub(super) fn set(&mut self, id: ObjectId, object: impl Into<Object>) {
        self.objects.insert(id, object.into());
    }

    /// Changes a dictionary, wherever it is now. A missing one starts out empty.
    pub(super) fn change(&mut self, id: ObjectId, f: impl FnOnce(&mut Dictionary)) {
        let mut dict = self.dict_at(id).cloned().unwrap_or_default();
        f(&mut dict);
        self.set(id, dict);
    }

    /// Makes an entry of a dictionary its own object, creating it if needed, so it can be changed.
    pub(super) fn own_entry(
        &mut self,
        parent: ObjectId,
        key: &str,
    ) -> Result<ObjectId, EngineError> {
        let current = self
            .dict_at(parent)
            .and_then(|d| d.get(key.as_bytes()).ok());
        if let Some(Object::Reference(id)) = current
            && self.dict_at(*id).is_some()
        {
            return Ok(*id);
        }
        let value = current
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        let id = self.add(value)?;
        self.change(parent, |d| d.set(key, Object::Reference(id)));
        Ok(id)
    }

    /// Makes `pages` the pages of the document: one flat list under the root of the page tree.
    /// What pages inherited from nodes in between is written into them.
    pub(super) fn set_pages(&mut self, tree: ObjectId, pages: &[ObjectId]) {
        for id in pages {
            let Some(page) = self.dict_at(*id) else {
                // Shown as an empty page, like viewers do.
                let page = dictionary! {
                    "Type" => "Page",
                    "Parent" => Object::Reference(tree),
                    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                };
                self.set(*id, page);
                continue;
            };
            let moved = !page
                .get(b"Parent")
                .and_then(Object::as_reference)
                .is_ok_and(|parent| parent == tree);
            let missing: Vec<(&str, Object)> = INHERITED
                .iter()
                .filter(|key| !page.has(key.as_bytes()))
                .filter_map(|key| Some((*key, self.inherited_raw(*id, key.as_bytes())?.clone())))
                .collect();
            if moved || !missing.is_empty() {
                let mut page = page.clone();
                page.set("Parent", Object::Reference(tree));
                for (key, value) in missing {
                    page.set(key, value);
                }
                self.set(*id, page);
            }
        }
        let kids: Vec<Object> = pages.iter().map(|id| Object::Reference(*id)).collect();
        self.change(tree, |root| {
            for key in INHERITED {
                root.remove(key.as_bytes());
            }
            root.remove(b"Parent");
            root.set("Type", "Pages");
            root.set("Count", kids.len() as i64);
            root.set("Kids", kids);
        });
    }
}

impl Draft<'static> {
    /// A draft of a new document.
    pub(super) fn new() -> Self {
        Self {
            base: None,
            objects: BTreeMap::new(),
            next_id: 1,
        }
    }
}
