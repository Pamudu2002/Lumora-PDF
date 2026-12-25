//! Editing PDFs without PDFium: a parsed copy of the file plus the objects changed since.
//!
//! The file's own bytes are never rewritten. Changes are kept as whole objects and written as one
//! incremental update, which PDFium renders as part of the file and saving appends to it. Undo puts
//! back the exact objects a change replaced.

mod appearance;
mod draw;
mod geometry;
mod incremental;
mod metrics;
mod ops;
mod read;
mod stamp;
mod time;
mod xfdf;

pub use stamp::picture_size;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lopdf::{Dictionary, Document, EncryptionState, LoadOptions, Object, ObjectId, encryption};

use crate::annotation::Annotation;
use crate::content::Rect;
use crate::engine::UnsavedChanges;
use crate::error::EngineError;
use crate::types::{PageIndex, PageSize};
use geometry::PageGeometry;

/// References followed before giving up (hostile files contain loops).
const MAX_REFERENCE_DEPTH: usize = 32;
/// Page tree levels searched for inherited attributes.
const MAX_TREE_DEPTH: usize = 64;

/// The objects one change replaced, with their previous values. Opaque outside the engine; giving
/// it back undoes the change.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPatch(Vec<(ObjectId, Object)>);

/// The size and time of a file, to notice changes made by other programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
}

impl FileStamp {
    fn read(path: &Path) -> Result<Self, EngineError> {
        let meta = std::fs::metadata(path).map_err(io_error)?;
        Ok(Self {
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }

    fn modified_ms(self) -> Option<u64> {
        let since = self.modified?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        u64::try_from(since.as_millis()).ok()
    }
}

/// A document's parsed objects and unsaved changes.
pub(crate) struct EditState {
    path: PathBuf,
    stamp: FileStamp,
    /// The file's objects. Stream data is dropped after parsing: only dictionaries are needed.
    base: BTreeMap<ObjectId, Object>,
    /// Objects changed since the last save. `Null` means removed.
    changed: BTreeMap<ObjectId, Object>,
    trailer: Dictionary,
    encryption: Option<EncryptionState>,
    /// Why the file can be read but not changed, if so.
    read_only: Option<&'static str>,
    header_offset: u64,
    ends_with_newline: bool,
    prev_xref: u64,
    xref_stream: bool,
    next_id: u32,
    pages: Vec<ObjectId>,
    sizes: Vec<PageSize>,
}

pub(crate) fn io_error(e: std::io::Error) -> EngineError {
    if e.kind() == std::io::ErrorKind::NotFound {
        EngineError::FileNotFound
    } else {
        EngineError::Io(e.to_string())
    }
}

/// Parses a whole PDF file.
fn parse(bytes: &[u8], password: Option<&str>) -> Result<Document, EngineError> {
    let options = LoadOptions {
        password: password.map(str::to_string),
        ..LoadOptions::default()
    };
    // The parser reads untrusted input; a panic in it must not take the caller down.
    catch_unwind(AssertUnwindSafe(|| {
        Document::load_mem_with_options(bytes, options)
    }))
    .map_err(|_| EngineError::NotEditable("the parser failed on this file".into()))?
    .map_err(|e| EngineError::NotEditable(format!("the file could not be parsed: {e}")))
}

impl EditState {
    /// Parses the file at `path`. `sizes` are PDFium's display sizes of the pages.
    pub(crate) fn load(
        path: &Path,
        password: Option<&str>,
        sizes: Vec<PageSize>,
    ) -> Result<Self, EngineError> {
        let stamp = FileStamp::read(path)?;
        let bytes = std::fs::read(path).map_err(io_error)?;
        if bytes.len() as u64 != stamp.len {
            return Err(EngineError::ChangedOnDisk);
        }
        let document = parse(&bytes, password)?;

        let pages: Vec<ObjectId> = document.get_pages().into_values().collect();
        let encrypt_id = document
            .encryption_state
            .as_ref()
            .and_then(EncryptionState::encrypt_object_id);
        let read_only = if document.xref_recovery.is_some() || document.xref_start == 0 {
            Some("the file is damaged")
        } else if document.is_encrypted()
            || (document.encryption_state.is_some() && encrypt_id.is_none())
        {
            Some("the file's encryption is not supported for editing")
        } else if pages.len() != sizes.len() {
            Some("the page tree is damaged")
        } else {
            None
        };

        let xref_stream = matches!(
            document.reference_table.cross_reference_type,
            lopdf::xref::XrefType::CrossReferenceStream
        );
        let size_entry = document
            .trailer
            .get(b"Size")
            .and_then(Object::as_i64)
            .ok()
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        let mut base = document.objects;
        for object in base.values_mut() {
            if let Object::Stream(stream) = object {
                stream.content = Vec::new();
            }
        }
        Ok(Self {
            path: path.to_path_buf(),
            stamp,
            changed: BTreeMap::new(),
            trailer: incremental::carried_trailer(&document.trailer, encrypt_id),
            encryption: document.encryption_state,
            read_only,
            header_offset: bytes
                .windows(5)
                .position(|w| w == b"%PDF-")
                .unwrap_or_default() as u64,
            ends_with_newline: bytes.last() == Some(&b'\n'),
            prev_xref: document.xref_start as u64,
            xref_stream,
            next_id: document.max_id.saturating_add(1).max(size_entry),
            base,
            pages,
            sizes,
        })
    }

    /// Length of the file the changes are appended to.
    pub(crate) fn base_len(&self) -> u64 {
        self.stamp.len
    }

    /// Fails when the file on disk is not the one that was parsed.
    pub(crate) fn check_unchanged_on_disk(&self) -> Result<(), EngineError> {
        if FileStamp::read(&self.path)? == self.stamp {
            Ok(())
        } else {
            Err(EngineError::ChangedOnDisk)
        }
    }

    fn check_editable(&self) -> Result<(), EngineError> {
        match self.read_only {
            Some(reason) => Err(EngineError::NotEditable(reason.into())),
            None => Ok(()),
        }
    }

    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.changed.get(&id).or_else(|| self.base.get(&id))
    }

    /// Follows references; anything missing or circular is `Null`.
    fn resolve<'a>(&'a self, mut object: &'a Object) -> &'a Object {
        const NULL: &Object = &Object::Null;
        for _ in 0..MAX_REFERENCE_DEPTH {
            match object {
                Object::Reference(id) => match self.object(*id) {
                    Some(next) => object = next,
                    None => return NULL,
                },
                _ => return object,
            }
        }
        NULL
    }

    fn page_id(&self, page: PageIndex) -> Option<ObjectId> {
        self.pages.get(page as usize).copied()
    }

    /// The entries of a page's /Annots.
    fn annots(&self, page_id: ObjectId) -> &[Object] {
        self.object(page_id)
            .and_then(|o| o.as_dict().ok())
            .and_then(|page| page.get(b"Annots").ok())
            .and_then(|annots| self.resolve(annots).as_array().ok())
            .map_or(&[], Vec::as_slice)
    }

    /// A page attribute, looked up through the page tree.
    fn inherited(&self, page_id: ObjectId, key: &[u8]) -> Option<&Object> {
        let mut dict = self.object(page_id)?.as_dict().ok()?;
        for _ in 0..MAX_TREE_DEPTH {
            if let Ok(value) = dict.get(key) {
                return Some(self.resolve(value));
            }
            dict = self.resolve(dict.get(b"Parent").ok()?).as_dict().ok()?;
        }
        None
    }

    /// A page box, normalized; `None` when missing or empty.
    fn page_box(&self, page_id: ObjectId, key: &[u8]) -> Option<[f64; 4]> {
        let values = self.inherited(page_id, key)?.as_array().ok()?;
        let mut v = [0.0; 4];
        for (slot, value) in v.iter_mut().zip(values.get(..4)?) {
            *slot = self.resolve(value).as_float_f64().ok()?;
        }
        let out = [
            v[0].min(v[2]),
            v[1].min(v[3]),
            v[0].max(v[2]),
            v[1].max(v[3]),
        ];
        (out.iter().all(|c| c.is_finite()) && out[2] > out[0] && out[3] > out[1]).then_some(out)
    }

    /// How display points map to page space, using the same box rules as PDFium.
    fn geometry(&self, page: PageIndex) -> Option<PageGeometry> {
        let page_id = self.page_id(page)?;
        let size = *self.sizes.get(page as usize)?;
        let media = self
            .page_box(page_id, b"MediaBox")
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let shown = match self.page_box(page_id, b"CropBox") {
            Some(crop) => {
                let both = [
                    media[0].max(crop[0]),
                    media[1].max(crop[1]),
                    media[2].min(crop[2]),
                    media[3].min(crop[3]),
                ];
                if both[2] > both[0] && both[3] > both[1] {
                    both
                } else {
                    media
                }
            }
            None => media,
        };
        let rotate = self
            .inherited(page_id, b"Rotate")
            .and_then(|o| o.as_float_f64().ok())
            .unwrap_or(0.0) as i64;
        Some(PageGeometry::new(shown, rotate, size))
    }

    /// Sets objects and returns what they replaced. Swapping the result back undoes it.
    pub(crate) fn swap(&mut self, patch: ObjectPatch) -> ObjectPatch {
        let mut previous = Vec::with_capacity(patch.0.len());
        for (id, object) in patch.0 {
            previous.push((id, self.object(id).cloned().unwrap_or(Object::Null)));
            self.changed.insert(id, object);
        }
        // Undone in reverse, in case one id appears twice.
        previous.reverse();
        ObjectPatch(previous)
    }

    /// The changed objects that differ from the file.
    fn pending(&self) -> impl Iterator<Item = (ObjectId, &Object)> {
        self.changed.iter().filter_map(|(id, object)| {
            let same = match self.base.get(id) {
                Some(original) => original == object,
                None => *object == Object::Null,
            };
            (!same).then_some((*id, object))
        })
    }

    /// The bytes to append to the file for the current changes; empty when there are none.
    pub(crate) fn appended_bytes(&self) -> Result<Vec<u8>, EngineError> {
        Ok(self.section()?.map_or_else(Vec::new, |s| s.bytes))
    }

    fn section(&self) -> Result<Option<incremental::Section>, EngineError> {
        let mut objects = Vec::new();
        for (id, object) in self.pending() {
            let mut object = object.clone();
            if let Some(state) = &self.encryption {
                encryption::encrypt_object(state, id, &mut object)
                    .map_err(|e| EngineError::NotEditable(format!("could not encrypt: {e}")))?;
            }
            objects.push((id, object));
        }
        if objects.is_empty() {
            return Ok(None);
        }
        let append = incremental::Append {
            base_len: self.stamp.len,
            header_offset: self.header_offset,
            ends_with_newline: self.ends_with_newline,
            prev_xref: self.prev_xref,
            stream: self.xref_stream,
            next_id: self.next_id,
            trailer: &self.trailer,
        };
        incremental::section(&append, &objects).map(Some)
    }

    /// Records that the file at `path` now holds the current changes.
    pub(crate) fn mark_saved(&mut self, path: &Path) -> Result<(), EngineError> {
        if let Some(section) = self.section()? {
            self.prev_xref = section.xref;
            self.ends_with_newline = true;
            // The cross-reference stream took this number.
            self.next_id = self.next_id.saturating_add(u32::from(self.xref_stream));
        }
        self.base.append(&mut self.changed);
        self.path = path.to_path_buf();
        self.stamp = FileStamp::read(&self.path)?;
        Ok(())
    }

    /// The annotations of every page.
    pub(crate) fn all_annotations(&self) -> Vec<Annotation> {
        (0..self.pages.len() as PageIndex)
            .flat_map(|page| self.annotations(page))
            .collect()
    }

    /// Display rectangles of a page in page space.
    pub(crate) fn page_areas(
        &self,
        page: PageIndex,
        rects: &[Rect],
    ) -> Result<Vec<[f64; 4]>, EngineError> {
        let geometry = self.geometry(page).ok_or(EngineError::PageOutOfRange {
            page,
            page_count: self.pages.len() as u32,
        })?;
        Ok(rects
            .iter()
            .filter(|r| r.is_finite())
            .map(|r| geometry.rect_to_page(r))
            .collect())
    }

    /// The changes since the last save, for crash recovery.
    pub(crate) fn unsaved(&self) -> Result<Option<UnsavedChanges>, EngineError> {
        let bytes = self.appended_bytes()?;
        Ok((!bytes.is_empty()).then(|| UnsavedChanges {
            base_len: self.stamp.len,
            base_modified_ms: self.stamp.modified_ms(),
            bytes,
        }))
    }

    /// The patch that brings back unsaved changes kept by [`EditState::unsaved`]: every object
    /// that differs between the file and the file with those bytes appended.
    pub(crate) fn recovered(
        &mut self,
        changes: &UnsavedChanges,
        password: Option<&str>,
    ) -> Result<ObjectPatch, EngineError> {
        self.check_editable()?;
        self.check_unchanged_on_disk()?;
        if changes.base_len != self.stamp.len
            || changes.base_modified_ms != self.stamp.modified_ms()
        {
            return Err(EngineError::ChangedOnDisk);
        }
        let mut bytes = std::fs::read(&self.path).map_err(io_error)?;
        let before = parse(&bytes, password)?;
        bytes.extend_from_slice(&changes.bytes);
        let after = parse(&bytes, password)?;
        if after.xref_recovery.is_some() {
            return Err(EngineError::NotEditable(
                "the recovery data is damaged".into(),
            ));
        }
        self.next_id = self.next_id.max(after.max_id.saturating_add(1));
        let mut patch: Vec<(ObjectId, Object)> = before
            .objects
            .keys()
            .filter(|id| !after.objects.contains_key(id))
            .map(|id| (*id, Object::Null))
            .collect();
        for (id, object) in after.objects {
            // The cross-reference stream belongs to the bytes, not to the document.
            let is_xref = matches!(&object, Object::Stream(s) if s.dict.has_type(b"XRef"));
            if !is_xref && before.objects.get(&id) != Some(&object) {
                patch.push((id, object));
            }
        }
        Ok(ObjectPatch(patch))
    }
}
