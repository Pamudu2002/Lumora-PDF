//! Applying [`PageOp`]s.

use std::collections::BTreeSet;

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};

use super::appearance::numbers;
use super::copy::{Copier, Source};
use super::draft::Draft;
use super::geometry::PageGeometry;
use super::ops::invalid;
use super::store::ObjectStore;
use super::{EditState, ObjectPatch, stamp};
use crate::content::Rect;
use crate::error::EngineError;
use crate::pages::{Margins, PageOp};
use crate::types::{PageIndex, PageSize};

/// Smallest page side that cropping leaves, in points.
const MIN_SIDE: f32 = 9.0;
/// The size of a page next to nothing: A4.
const A4: PageSize = PageSize {
    width_pt: 595.0,
    height_pt: 842.0,
};

/// Adds a copy of a page. Contents, fonts and pictures are shared; annotations are copied, so
/// changing them on one page leaves the other alone.
pub(super) fn duplicate(draft: &mut Draft<'_>, page: ObjectId) -> Result<ObjectId, EngineError> {
    let mut copy = draft.dict_at(page).cloned().unwrap_or_default();
    let new = draft.allocate()?;
    copy.remove(b"StructParents");
    copy.remove(b"B");
    let mut entries = draft.array(&copy, b"Annots").to_vec();
    let mut twins: Vec<(ObjectId, ObjectId)> = Vec::new();
    for entry in &entries {
        if let Ok(id) = entry.as_reference() {
            twins.push((id, draft.allocate()?));
        }
    }
    let twin = |object: &Object| -> Option<Object> {
        let id = object.as_reference().ok()?;
        let (_, copy) = twins.iter().find(|(old, _)| *old == id)?;
        Some(Object::Reference(*copy))
    };
    for (old, id) in &twins {
        let Some(annotation) = draft.dict_at(*old) else {
            continue;
        };
        let mut annotation = annotation.clone();
        annotation.remove(b"StructParent");
        for key in ["IRT", "Popup", "Parent"] {
            if let Some(copy) = annotation.get(key.as_bytes()).ok().and_then(twin) {
                annotation.set(key, copy);
            }
        }
        if annotation.has(b"P") {
            annotation.set("P", Object::Reference(new));
        }
        if annotation.has(b"NM") {
            annotation.set(
                "NM",
                Object::string_literal(format!("lumora-copy-{}", id.0)),
            );
        }
        draft.set(*id, annotation);
    }
    for entry in &mut entries {
        if let Some(copy) = twin(entry) {
            *entry = copy;
        }
    }
    if !entries.is_empty() {
        copy.set("Annots", entries);
    }
    draft.set(new, copy);
    Ok(new)
}

/// A page that shows one picture. Its longer side is `long` points.
pub(super) fn picture_page(
    draft: &mut Draft<'_>,
    bytes: &[u8],
    long: f64,
) -> Result<ObjectId, EngineError> {
    let mut picture = stamp::read_picture(bytes)?;
    let side = |key: &[u8]| {
        let pixels = picture.image.dict.get(key).and_then(Object::as_float_f64);
        pixels.unwrap_or(1.0).max(1.0)
    };
    let (w, h) = (side(b"Width"), side(b"Height"));
    let scale = long / w.max(h);
    // A page side has to be at least 3 points, even for a very thin picture.
    let (w, h) = ((w * scale).max(3.0), (h * scale).max(3.0));
    if let Some(mask) = picture.mask {
        let mask = draft.add(mask)?;
        picture.image.dict.set("SMask", Object::Reference(mask));
    }
    let image = draft.add(picture.image)?;
    let contents = format!("q {w:.3} 0 0 {h:.3} 0 0 cm /Im0 Do Q");
    let contents = draft.add(Stream::new(Dictionary::new(), contents.into_bytes()))?;
    let mut page = dictionary! {
        "Type" => "Page",
        "MediaBox" => numbers([0.0, 0.0, w, h]),
        "Resources" => dictionary! {
            "XObject" => dictionary! { "Im0" => Object::Reference(image) },
        },
        "Contents" => Object::Reference(contents),
    };
    let turn = stamp::upright_turn(bytes);
    if turn != 0 {
        page.set("Rotate", turn);
    }
    draft.add(page)
}

impl EditState {
    /// Checks page numbers and puts them in order, each once.
    fn chosen_pages(&self, pages: &[PageIndex]) -> Result<Vec<usize>, EngineError> {
        let chosen: BTreeSet<PageIndex> = pages.iter().copied().collect();
        match chosen.last() {
            None => Err(invalid("no pages were given")),
            Some(last) if *last as usize >= self.pages.len() => Err(EngineError::PageOutOfRange {
                page: *last,
                page_count: self.pages.len() as u32,
            }),
            Some(_) => Ok(chosen.into_iter().map(|page| page as usize).collect()),
        }
    }

    fn position(&self, before: PageIndex) -> Result<usize, EngineError> {
        let position = before as usize;
        if position <= self.pages.len() {
            Ok(position)
        } else {
            Err(EngineError::PageOutOfRange {
                page: before,
                page_count: self.pages.len() as u32,
            })
        }
    }

    /// The longer side of the page a new one goes next to.
    fn long_side(&self, position: usize) -> f64 {
        let neighbor = self
            .sizes
            .get(position.saturating_sub(1))
            .copied()
            .unwrap_or(A4);
        f64::from(neighbor.width_pt.max(neighbor.height_pt))
    }

    /// The catalog and the root of the page tree.
    pub(super) fn root_ids(&self) -> Result<(ObjectId, ObjectId), EngineError> {
        let damaged = || EngineError::NotEditable("the page tree is damaged".into());
        let root = self
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .map_err(|_| damaged())?;
        let tree = self
            .dict_at(root)
            .and_then(|catalog| catalog.get(b"Pages").ok()?.as_reference().ok())
            .ok_or_else(damaged)?;
        Ok((root, tree))
    }

    /// Applies a change to the pages. Returns where the moved, turned, copied or added pages are
    /// now, and the patch that undoes the change.
    pub(super) fn apply_pages(
        &mut self,
        op: PageOp,
    ) -> Result<(Vec<PageIndex>, ObjectPatch), EngineError> {
        let (root, tree) = self.root_ids()?;
        let mut draft = Draft::over(self);
        let mut pages = self.pages.clone();
        let result: Vec<usize> = match op {
            PageOp::Move {
                pages: from,
                before,
            } => {
                let chosen = self.chosen_pages(&from)?;
                let before = self.position(before)?;
                let moved: Vec<ObjectId> = chosen.iter().map(|i| pages[*i]).collect();
                let at = before - chosen.iter().filter(|i| **i < before).count();
                let mut index = 0;
                pages.retain(|_| {
                    index += 1;
                    chosen.binary_search(&(index - 1)).is_err()
                });
                pages.splice(at..at, moved);
                (at..at + chosen.len()).collect()
            }
            PageOp::Rotate { pages, degrees } => {
                if degrees % 90 != 0 {
                    return Err(invalid("pages turn in steps of 90 degrees"));
                }
                let chosen = self.chosen_pages(&pages)?;
                for index in &chosen {
                    let id = self.pages[*index];
                    let turned = self.rotation(id).div_euclid(90) * 90 + i64::from(degrees);
                    draft.change(id, |page| page.set("Rotate", turned.rem_euclid(360)));
                }
                chosen
            }
            PageOp::Delete { pages: gone } => {
                let chosen = self.chosen_pages(&gone)?;
                if chosen.len() == pages.len() {
                    return Err(invalid("a document needs at least one page"));
                }
                for index in chosen.iter().rev() {
                    pages.remove(*index);
                }
                Vec::new()
            }
            PageOp::Duplicate { pages: originals } => {
                let chosen = self.chosen_pages(&originals)?;
                let at = chosen.last().map_or(0, |last| last + 1);
                let copies = chosen
                    .iter()
                    .map(|index| duplicate(&mut draft, self.pages[*index]))
                    .collect::<Result<Vec<_>, _>>()?;
                insert(&mut pages, at, copies)
            }
            PageOp::InsertBlank {
                before,
                width_pt,
                height_pt,
            } => {
                let at = self.position(before)?;
                let fits = |side: f32| (3.0..=PageSize::MAX_PT).contains(&side);
                if !fits(width_pt) || !fits(height_pt) {
                    return Err(invalid("the page size is out of range"));
                }
                let page = draft.add(dictionary! {
                    "Type" => "Page",
                    "MediaBox" => numbers([0.0, 0.0, f64::from(width_pt), f64::from(height_pt)]),
                    "Resources" => Dictionary::new(),
                })?;
                insert(&mut pages, at, vec![page])
            }
            PageOp::InsertPictures { before, pictures } => {
                let at = self.position(before)?;
                if pictures.is_empty() {
                    return Err(invalid("no pictures were given"));
                }
                let long = self.long_side(at);
                let new = pictures
                    .iter()
                    .map(|bytes| picture_page(&mut draft, bytes, long))
                    .collect::<Result<Vec<_>, _>>()?;
                insert(&mut pages, at, new)
            }
            PageOp::InsertPdf {
                before,
                pdf,
                password,
                pages: wanted,
            } => {
                let at = self.position(before)?;
                let source = Source::parse(&pdf, password.as_deref())?;
                drop(pdf);
                let wanted = source.chosen(wanted.as_deref())?;
                if wanted.is_empty() {
                    return Err(invalid("no pages were given"));
                }
                let new = Copier::new(&source).pages(&mut draft, root, &wanted)?;
                insert(&mut pages, at, new)
            }
            PageOp::Crop { pages, margins } => {
                let chosen = self.chosen_pages(&pages)?;
                for index in &chosen {
                    self.crop(&mut draft, *index, margins)?;
                }
                chosen
            }
        };
        if pages != self.pages {
            draft.set_pages(tree, &pages);
        }
        let (objects, next_id) = draft.finish();
        self.next_id = next_id;
        let undo = self.swap(ObjectPatch {
            objects: objects.into_iter().collect(),
            pages: Some(pages),
        });
        Ok((
            result.into_iter().map(|index| index as PageIndex).collect(),
            undo,
        ))
    }

    fn crop(
        &self,
        draft: &mut Draft<'_>,
        index: usize,
        margins: Option<Margins>,
    ) -> Result<(), EngineError> {
        let (id, size) = (self.pages[index], self.sizes[index]);
        let Some(m) = margins else {
            let media = self.page_box(id, b"MediaBox");
            draft.change(id, |page| {
                // Other boxes only matter for printing presses, but must not exceed the page.
                page.remove(b"CropBox");
            });
            if draft.inherited_raw(id, b"CropBox").is_some()
                && let Some(media) = media
            {
                draft.change(id, |page| page.set("CropBox", numbers(media)));
            }
            return Ok(());
        };
        let sides = [m.left, m.top, m.right, m.bottom];
        if sides.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(invalid("margins can't be negative"));
        }
        let shown = Rect {
            x: m.left,
            y: m.top,
            width: size.width_pt - m.left - m.right,
            height: size.height_pt - m.top - m.bottom,
        };
        if shown.width < MIN_SIDE || shown.height < MIN_SIDE {
            return Err(EngineError::InvalidRequest(format!(
                "nothing would be left of page {}",
                index + 1
            )));
        }
        let geometry = PageGeometry::new(self.shown_box(id), self.rotation(id), size);
        let crop = numbers(geometry.rect_to_page(&shown));
        draft.change(id, |page| page.set("CropBox", crop));
        Ok(())
    }
}

fn insert(pages: &mut Vec<ObjectId>, at: usize, new: Vec<ObjectId>) -> Vec<usize> {
    let end = at + new.len();
    pages.splice(at..at, new);
    (at..end).collect()
}
