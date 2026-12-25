//! Editing PDFs without PDFium: a parsed copy of the file plus the objects changed since.
//!
//! The file's own bytes are never rewritten. Changes are kept as whole objects and written as one
//! incremental update, which PDFium renders as part of the file and saving appends to it. Undo puts
//! back the exact objects a change replaced.

mod appearance;
mod assemble;
mod compress;
mod copy;
mod draft;
mod draw;
mod forms;
mod geometry;
mod incremental;
mod metrics;
mod ops;
mod outline;
mod pages;
mod read;
mod stamp;
mod store;
mod time;
mod xfdf;

pub(crate) use assemble::{Assembly, plan, write as write_document};
pub(crate) use compress::compress;
pub(crate) use copy::Source;
pub use forms::{FormTable, parse_form_data, parse_form_table};
pub(crate) use forms::{Shapes, detect as detect_fields, number_names, write_form_data};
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
use store::ObjectStore;

/// The objects one change replaced, with their previous values. Opaque outside the engine; giving
/// it back undoes the change.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPatch {
    objects: Vec<(ObjectId, Object)>,
    /// The pages before the change, when it was about pages.
    pages: Option<Vec<ObjectId>>,
}

impl ObjectPatch {
    /// A change that isn't about pages.
    fn new(objects: Vec<(ObjectId, Object)>) -> Self {
        Self {
            objects,
            pages: None,
        }
    }

    /// True when the change adds, removes, reorders, turns or crops pages.
    pub fn changes_pages(&self) -> bool {
        self.pages.is_some()
    }
}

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
#[derive(Clone)]
pub(crate) struct EditState {
    path: PathBuf,
    stamp: FileStamp,
    /// The file's objects. Stream data other than scripts is dropped after
    /// parsing: only dictionaries are needed.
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
    .map_err(|e| match e {
        lopdf::Error::InvalidPassword if password.is_some() => EngineError::WrongPassword,
        lopdf::Error::InvalidPassword => EngineError::PasswordRequired,
        e => EngineError::NotEditable(format!("the file could not be parsed: {e}")),
    })
}

/// Parses a PDF whose contents are about to be used, which a password may prevent.
pub(crate) fn parse_unlocked(
    bytes: &[u8],
    password: Option<&str>,
) -> Result<Document, EngineError> {
    let mut document = parse(bytes, password)?;
    if document.is_encrypted() {
        return Err(if password.is_some() {
            EngineError::WrongPassword
        } else {
            EngineError::PasswordRequired
        });
    }
    if document.encryption_state.is_none() {
        find_lost_streams(&mut document, bytes);
    }
    Ok(document)
}

/// Fills in streams whose length is missing or wrong, which the parser leaves empty. Like viewers,
/// takes everything up to `endstream`.
fn find_lost_streams(document: &mut Document, bytes: &[u8]) {
    const END: &[u8] = b"endstream";
    for object in document.objects.values_mut() {
        let Object::Stream(stream) = object else {
            continue;
        };
        let empty_on_purpose = stream.dict.get(b"Length").and_then(Object::as_i64).ok() == Some(0);
        if !stream.content.is_empty() || empty_on_purpose {
            continue;
        }
        let Some(rest) = stream.start_position.and_then(|start| bytes.get(start..)) else {
            continue;
        };
        let Some(end) = rest.windows(END.len()).position(|w| w == END) else {
            continue;
        };
        let content = &rest[..end];
        let content = content.strip_suffix(b"\n").unwrap_or(content);
        let content = content.strip_suffix(b"\r").unwrap_or(content);
        if !content.is_empty() {
            stream.set_content(content.to_vec());
        }
    }
}

impl ObjectStore for EditState {
    fn object(&self, id: ObjectId) -> Option<&Object> {
        self.changed.get(&id).or_else(|| self.base.get(&id))
    }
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

        let catalog = document.catalog().cloned().unwrap_or_default();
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
        let scripts = forms::script_streams(&base);
        for (id, object) in &mut base {
            if let Object::Stream(stream) = object
                && !scripts.contains(id)
            {
                stream.content = Vec::new();
            }
        }
        let mut state = Self {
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
            pages: Vec::new(),
            sizes,
        };
        state.pages = state.pages_of(&catalog);
        if state.pages.len() != state.sizes.len() {
            state.read_only = Some("the page tree is damaged");
        }
        Ok(state)
    }

    /// The document as it is now, to change without changing this one.
    pub(crate) fn snapshot(&self) -> Self {
        self.clone()
    }

    /// Number of pages with the current changes.
    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Takes over PDFium's display sizes after a change to the pages.
    pub(crate) fn set_sizes(&mut self, sizes: Vec<PageSize>) {
        self.sizes = sizes;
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

    /// How display points map to page space, using the same box rules as PDFium.
    fn geometry(&self, page: PageIndex) -> Option<PageGeometry> {
        let page_id = self.page_id(page)?;
        let size = *self.sizes.get(page as usize)?;
        let shown = self.shown_box(page_id);
        let rotate = self.rotation(page_id);
        Some(PageGeometry::new(shown, rotate, size))
    }

    /// Sets objects and returns what they replaced. Swapping the result back undoes it.
    pub(crate) fn swap(&mut self, patch: ObjectPatch) -> ObjectPatch {
        let mut previous = Vec::with_capacity(patch.objects.len());
        for (id, object) in patch.objects {
            previous.push((id, self.object(id).cloned().unwrap_or(Object::Null)));
            self.changed.insert(id, object);
        }
        // Undone in reverse, in case one id appears twice.
        previous.reverse();
        ObjectPatch {
            objects: previous,
            pages: patch
                .pages
                .map(|pages| std::mem::replace(&mut self.pages, pages)),
        }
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
        let after = copy::Source::new(after)?;
        let pages = after.page_ids().to_vec();
        let mut patch: Vec<(ObjectId, Object)> = before
            .objects
            .keys()
            .filter(|id| after.object(**id).is_none())
            .map(|id| (*id, Object::Null))
            .collect();
        for (id, object) in after.into_objects() {
            // The cross-reference stream belongs to the bytes, not to the document.
            let is_xref = matches!(&object, Object::Stream(s) if s.dict.has_type(b"XRef"));
            if !is_xref && before.objects.get(&id) != Some(&object) {
                patch.push((id, object));
            }
        }
        Ok(ObjectPatch {
            objects: patch,
            pages: Some(pages),
        })
    }
}
