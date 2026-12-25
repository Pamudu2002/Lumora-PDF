//! Applying [`EngineOp`]s: each one becomes a set of new object values.

use std::mem::discriminant;

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary, text_string};

use super::appearance::{Quad, ap_dict, numbers, real};
use super::draw::{self, STALE, Subject, color_array};
use super::geometry::PageGeometry;
use super::read::{format_id, parse_id};
use super::store::ObjectStore;
use super::time::pdf_now;
use super::{EditState, ObjectPatch, stamp};
use crate::annotation::{
    Annotation, AnnotationChanges, AnnotationKind, Color, EngineOp, MarkupStyle, NewAnnotation,
    Point,
};
use crate::content::Rect;
use crate::engine::Applied;
use crate::error::EngineError;
use crate::types::PageIndex;

/// Annotation flags: hidden, printed with the page, fixed size, not turned with the page.
const FLAG_HIDDEN: i64 = 1 << 1;
const FLAG_PRINT: i64 = 1 << 2;
const FLAG_NO_ZOOM: i64 = 1 << 3;
const FLAG_NO_ROTATE: i64 = 1 << 4;

/// The color of markup that doesn't name one (PDFium and Acrobat draw it black).
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

/// Size of a note icon in points.
const NOTE_SIZE: f32 = 24.0;

/// New object values.
pub(super) type Objects = Vec<(ObjectId, Object)>;

pub(super) fn invalid(what: &str) -> EngineError {
    EngineError::InvalidRequest(what.into())
}

fn check_opacity(opacity: f32) -> Result<f32, EngineError> {
    if (0.0..=1.0).contains(&opacity) {
        Ok(opacity)
    } else {
        Err(invalid("opacity is outside 0..=1"))
    }
}

/// The PDF subtype of a kind Lumora can make.
fn subtype_name(kind: &AnnotationKind) -> Option<&'static str> {
    Some(match kind {
        AnnotationKind::Markup { style, .. } => match style {
            MarkupStyle::Highlight => "Highlight",
            MarkupStyle::Underline => "Underline",
            MarkupStyle::StrikeOut => "StrikeOut",
            MarkupStyle::Squiggly => "Squiggly",
        },
        AnnotationKind::Note { .. } => "Text",
        AnnotationKind::FreeText { .. } => "FreeText",
        AnnotationKind::Ink { .. } => "Ink",
        AnnotationKind::Square { .. } => "Square",
        AnnotationKind::Circle { .. } => "Circle",
        AnnotationKind::Line { .. } => "Line",
        AnnotationKind::Polygon { .. } => "Polygon",
        AnnotationKind::PolyLine { .. } => "PolyLine",
        AnnotationKind::Stamp { .. } => "Stamp",
        AnnotationKind::Other { .. } => return None,
    })
}

/// The review model a state belongs to.
fn state_model(state: &str) -> Result<&'static str, EngineError> {
    match state {
        "Accepted" | "Rejected" | "Cancelled" | "Completed" | "None" => Ok("Review"),
        "Marked" | "Unmarked" => Ok("Marked"),
        _ => Err(invalid("unknown review state")),
    }
}

/// The outcome of a change to annotations.
fn annotated((annotations, undo): (Vec<String>, ObjectPatch)) -> Applied {
    Applied {
        annotations,
        pages: None,
        undo,
    }
}

impl ObjectPatch {
    /// Undoes several changes, given their patches in the order they were made.
    fn joined(patches: Vec<Self>) -> Self {
        // The pages as they were before the first change.
        let pages = patches.iter().find_map(|p| p.pages.clone());
        Self {
            objects: patches.into_iter().rev().flat_map(|p| p.objects).collect(),
            pages,
        }
    }
}

impl EditState {
    /// Applies a change. When it fails, nothing has changed.
    pub(crate) fn apply(&mut self, op: EngineOp) -> Result<Applied, EngineError> {
        self.check_editable()?;
        let (id, objects) = match op {
            EngineOp::AddAnnotation {
                page,
                annotation,
                image,
            } => self.add(page, &annotation, image.as_deref())?,
            EngineOp::UpdateAnnotation { page, id, changes } => {
                let (object_id, current) = self.find(page, &id)?;
                (object_id, self.update(page, object_id, &current, changes)?)
            }
            EngineOp::DeleteAnnotation { page, id } => {
                let (object_id, _) = self.find(page, &id)?;
                (object_id, self.delete(page, object_id)?)
            }
            EngineOp::ImportXfdf { xfdf } => return self.import_xfdf(&xfdf).map(annotated),
            EngineOp::Pages(op) => {
                let (pages, undo) = self.apply_pages(op)?;
                return Ok(Applied {
                    pages: Some(pages),
                    annotations: Vec::new(),
                    undo,
                });
            }
            EngineOp::Form(op) => return self.apply_form(op).map(annotated),
            EngineOp::Batch(ops) => {
                // Annotations are placed using the page sizes PDFium reports, which are only known
                // again after the whole step.
                if ops.iter().any(|op| matches!(op, EngineOp::Pages(_))) {
                    return Err(invalid("changes to pages are steps of their own"));
                }
                let done = self.all_or_nothing(|state, done| {
                    for op in ops {
                        let applied = state.apply(op)?;
                        done.push((applied.annotations, applied.undo));
                    }
                    Ok(())
                });
                return done.map(annotated);
            }
        };
        let undo = self.swap(ObjectPatch::new(objects));
        Ok(annotated((vec![format_id(id)], undo)))
    }

    /// Runs several changes as one; undoes the ones already made when one fails.
    pub(super) fn all_or_nothing(
        &mut self,
        run: impl FnOnce(&mut Self, &mut Vec<(Vec<String>, ObjectPatch)>) -> Result<(), EngineError>,
    ) -> Result<(Vec<String>, ObjectPatch), EngineError> {
        let mut done = Vec::new();
        let result = run(self, &mut done);
        let (ids, patches): (Vec<_>, Vec<_>) = done.into_iter().unzip();
        let undo = ObjectPatch::joined(patches);
        if let Err(err) = result {
            self.swap(undo);
            return Err(err);
        }
        Ok((ids.into_iter().flatten().collect(), undo))
    }

    fn allocate(&mut self) -> Result<ObjectId, EngineError> {
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| EngineError::NotEditable("no free object numbers".into()))?;
        Ok((id, 0))
    }

    /// An editable annotation on a page.
    fn find(&self, page: PageIndex, id: &str) -> Result<(ObjectId, Annotation), EngineError> {
        let object_id = parse_id(id).ok_or_else(|| invalid("unknown annotation"))?;
        match self.annotations(page).into_iter().find(|a| a.id == id) {
            Some(a) if a.editable => Ok((object_id, a)),
            Some(_) => Err(EngineError::NotEditable("the annotation is locked".into())),
            None => Err(invalid("unknown annotation")),
        }
    }

    fn page(&self, page: PageIndex) -> Result<(ObjectId, PageGeometry), EngineError> {
        match (self.page_id(page), self.geometry(page)) {
            (Some(id), Some(geometry)) => Ok((id, geometry)),
            _ => Err(EngineError::PageOutOfRange {
                page,
                page_count: self.pages.len() as u32,
            }),
        }
    }

    /// The objects of a new annotation: the first is its dictionary.
    pub(super) fn add(
        &mut self,
        page: PageIndex,
        new: &NewAnnotation,
        image: Option<&[u8]>,
    ) -> Result<(ObjectId, Objects), EngineError> {
        let (page_id, geometry) = self.page(page)?;
        let opacity = check_opacity(new.opacity)?;
        let subtype = subtype_name(&new.kind).ok_or_else(|| invalid("this kind can't be added"))?;
        let mut rect = new.rect;
        let parent = match &new.reply_to {
            Some(parent) if matches!(new.kind, AnnotationKind::Note { .. }) => {
                let (id, at) = self.find_target(page, parent)?;
                // Nobody sees where a reply is, but every annotation needs a place.
                rect = rect.or(Some(Rect {
                    width: NOTE_SIZE,
                    height: NOTE_SIZE,
                    ..at
                }));
                Some(id)
            }
            Some(_) => return Err(invalid("only notes can be replies")),
            None => None,
        };

        let annotation_id = self.allocate()?;
        let mut objects = vec![(annotation_id, Object::Null)];
        let now = pdf_now();
        let flags = if parent.is_some() {
            // Listed with the comments, but never drawn on the page.
            FLAG_HIDDEN | FLAG_PRINT | FLAG_NO_ZOOM | FLAG_NO_ROTATE
        } else {
            FLAG_PRINT
        };
        let mut dict = dictionary! {
            "Type" => "Annot",
            "Subtype" => subtype,
            "C" => color_array(new.color),
            "CA" => real(f64::from(opacity)),
            "F" => flags,
            "P" => Object::Reference(page_id),
            "M" => Object::string_literal(now.clone()),
            "CreationDate" => Object::string_literal(now.clone()),
            // Unique on the page: object numbers are never reused, and the time covers merged files.
            "NM" => Object::string_literal(format!("lumora-{}-{}", annotation_id.0, &now[2..])),
            "Contents" => text_string(&new.contents),
        };
        if let Some(author) = new.author.as_ref().filter(|a| !a.trim().is_empty()) {
            dict.set("T", text_string(author));
        }
        if let Some(parent) = parent {
            dict.set("IRT", Object::Reference(parent));
            dict.set("RT", "R");
        }
        if let Some(state) = &new.state {
            if parent.is_none() {
                return Err(invalid("only replies can set a state"));
            }
            dict.set("StateModel", text_string(state_model(state)?));
            dict.set("State", text_string(state));
        }
        if let AnnotationKind::Stamp { name } = &new.kind {
            objects.extend(self.add_stamp(&mut dict, geometry, name, new, image)?);
        } else {
            let subject = Subject {
                kind: &new.kind,
                rect,
                color: Some(new.color),
                opacity,
                contents: &new.contents,
            };
            objects.push(self.draw_into(&mut dict, geometry, &subject)?);
        }
        objects[0].1 = dict.into();
        let mut entries = self.annots(page_id).to_vec();
        entries.push(Object::Reference(annotation_id));
        objects.push(self.with_annots(page_id, entries)?);
        Ok((annotation_id, objects))
    }

    /// The object a reply points at. Unlike a change, replying to a locked annotation is fine.
    fn find_target(&self, page: PageIndex, id: &str) -> Result<(ObjectId, Rect), EngineError> {
        self.annotations(page)
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| Some((parse_id(&a.id)?, a.rect)))
            .ok_or_else(|| invalid("unknown annotation"))
    }

    /// Draws `subject` and puts everything that describes its look into `dict`. Returns the
    /// appearance object.
    fn draw_into(
        &mut self,
        dict: &mut Dictionary,
        geometry: PageGeometry,
        subject: &Subject<'_>,
    ) -> Result<(ObjectId, Object), EngineError> {
        let drawing = draw::draw(geometry, subject)?;
        for key in STALE {
            dict.remove(key.as_bytes());
        }
        for (key, value) in drawing.entries {
            dict.set(key, value);
        }
        if let AnnotationKind::FreeText { fill, .. } = subject.kind {
            // For text boxes /C is the background; the text color is in /DA.
            dict.set("C", fill.map_or(Object::Array(Vec::new()), color_array));
        } else if let Some(color) = subject.color {
            dict.set("C", color_array(color));
        }
        dict.set("CA", real(f64::from(subject.opacity)));
        dict.set("Rect", numbers(drawing.look.rect));
        let stream_id = self.allocate()?;
        dict.set("AP", ap_dict(stream_id));
        Ok((stream_id, drawing.look.stream.into()))
    }

    fn add_stamp(
        &mut self,
        dict: &mut Dictionary,
        geometry: PageGeometry,
        name: &str,
        new: &NewAnnotation,
        image: Option<&[u8]>,
    ) -> Result<Objects, EngineError> {
        let rect = new
            .rect
            .filter(|r| r.is_finite() && r.width > 0.0 && r.height > 0.0)
            .ok_or_else(|| invalid("a stamp needs a rectangle"))?;
        let (w, h) = (geometry.length(rect.width), geometry.length(rect.height));
        let mut objects = Objects::new();
        let (name, artwork) = if let Some(image) = image {
            let mut picture = stamp::read_picture(image)?;
            if let Some(mask) = picture.mask {
                let mask_id = self.allocate()?;
                objects.push((mask_id, mask.into()));
                picture.image.dict.set("SMask", Object::Reference(mask_id));
            }
            let image_id = self.allocate()?;
            objects.push((image_id, picture.image.into()));
            (stamp::IMAGE_STAMP, stamp::picture(image_id, w, h))
        } else {
            let artwork = stamp::built_in(name, new.color, w, h)
                .ok_or_else(|| invalid("there is no such stamp"))?;
            (name, artwork)
        };
        let inner_id = self.allocate()?;
        objects.push((inner_id, artwork.into()));
        let outer_id = self.allocate()?;
        let outer = stamp::outer(
            inner_id,
            [0.0, 0.0, w, h],
            Some(geometry.upright()),
            new.opacity,
        );
        objects.push((outer_id, outer.into()));
        dict.set("Name", name);
        dict.set("Rect", numbers(geometry.rect_to_page(&rect)));
        dict.set("AP", ap_dict(outer_id));
        Ok(objects)
    }

    /// The object that holds a page's /Annots (the page, or a separate array), with new entries.
    fn with_annots(
        &self,
        page_id: ObjectId,
        entries: Vec<Object>,
    ) -> Result<(ObjectId, Object), EngineError> {
        let page = self.dict(page_id)?;
        if let Ok(Object::Reference(array_id)) = page.get(b"Annots")
            && matches!(self.object(*array_id), Some(Object::Array(_)))
        {
            return Ok((*array_id, Object::Array(entries)));
        }
        let mut page = page.clone();
        page.set("Annots", entries);
        Ok((page_id, page.into()))
    }

    pub(super) fn dict(&self, id: ObjectId) -> Result<&Dictionary, EngineError> {
        self.object(id)
            .and_then(|o| o.as_dict().ok())
            .ok_or_else(|| EngineError::NotEditable("an object is missing".into()))
    }

    fn update(
        &mut self,
        page: PageIndex,
        id: ObjectId,
        current: &Annotation,
        changes: AnnotationChanges,
    ) -> Result<Objects, EngineError> {
        let (_, geometry) = self.page(page)?;
        let mut dict = self.dict(id)?.clone();
        let mut out = Objects::new();
        let opacity = check_opacity(changes.opacity.unwrap_or(current.opacity))?;
        if changes
            .kind
            .as_ref()
            .is_some_and(|kind| discriminant(kind) != discriminant(&current.kind))
        {
            return Err(invalid("an annotation can't become another kind"));
        }
        let is_text_box = matches!(current.kind, AnnotationKind::FreeText { .. });
        let restyled = changes.color.is_some()
            || changes.opacity.is_some()
            || changes.kind.is_some()
            || (is_text_box && changes.contents.is_some());

        if let Some(offset) = changes.offset {
            if restyled || changes.rect.is_some() {
                return Err(invalid("move an annotation on its own"));
            }
            self.translate(&mut dict, geometry, offset)?;
        } else if matches!(current.kind, AnnotationKind::Stamp { .. }) {
            if let Some(rect) = changes.rect {
                if !(rect.is_finite() && rect.width > 0.0 && rect.height > 0.0) {
                    return Err(invalid("the rectangle is empty"));
                }
                // Viewers stretch the appearance to the rectangle.
                dict.set("Rect", numbers(geometry.rect_to_page(&rect)));
            }
            if changes.color.is_some() {
                return Err(invalid("a stamp keeps its own colors"));
            }
            if changes.opacity.is_some() {
                out.extend(self.fade_stamp(&mut dict, opacity)?);
            }
        } else if restyled || changes.rect.is_some() {
            if dict.has(b"CL") {
                return Err(EngineError::NotEditable(
                    "text boxes with a pointer line can only be moved".into(),
                ));
            }
            out.extend(self.unused_after(&dict, None));
            let color = changes.color.or(current.color);
            let marked = match (&current.kind, &changes.kind) {
                // Keep the exact areas: marks on slanted text aren't rectangles.
                (AnnotationKind::Markup { style, .. }, None) => {
                    let quads = self.marked_quads(&dict);
                    if quads.is_empty() {
                        return Err(EngineError::NotEditable("the markup has no areas".into()));
                    }
                    Some(draw::markup(
                        *style,
                        &quads,
                        color.unwrap_or(BLACK),
                        opacity,
                    ))
                }
                _ => None,
            };
            if let Some(drawing) = marked {
                let stream_id = self.allocate()?;
                dict.set("C", color_array(color.unwrap_or(BLACK)));
                dict.set("CA", real(f64::from(opacity)));
                dict.set("Rect", numbers(drawing.look.rect));
                dict.set("AP", ap_dict(stream_id));
                out.push((stream_id, drawing.look.stream.into()));
            } else {
                let subject = Subject {
                    kind: changes.kind.as_ref().unwrap_or(&current.kind),
                    rect: Some(changes.rect.unwrap_or(current.rect)),
                    color,
                    opacity,
                    contents: changes.contents.as_deref().unwrap_or(&current.contents),
                };
                out.push(self.draw_into(&mut dict, geometry, &subject)?);
                // Interactive viewers may prefer other states over the new look.
                dict.remove(b"AS");
            }
        }
        if let Some(contents) = changes.contents {
            dict.set("Contents", text_string(&contents));
            // The rich-text copy would no longer match, and some viewers prefer it.
            dict.remove(b"RC");
        }
        if let Some(author) = changes.author {
            if author.trim().is_empty() {
                dict.remove(b"T");
            } else {
                dict.set("T", text_string(&author));
            }
        }
        dict.set("M", Object::string_literal(pdf_now()));
        out.push((id, dict.into()));
        Ok(out)
    }

    fn marked_quads(&self, dict: &Dictionary) -> Vec<Quad> {
        self.points(dict, b"QuadPoints")
            .as_chunks::<4>()
            .0
            .iter()
            .take(5_000)
            .filter(|q| q.iter().all(|p| p.0.is_finite() && p.1.is_finite()))
            .copied()
            .collect()
    }

    /// Moves every position in an annotation. Its appearance follows /Rect, so it stays as it is.
    fn translate(
        &self,
        dict: &mut Dictionary,
        geometry: PageGeometry,
        offset: Point,
    ) -> Result<(), EngineError> {
        let from = geometry.to_page(0.0, 0.0);
        let to = geometry.to_page(offset.x, offset.y);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        if !dx.is_finite() || !dy.is_finite() || dx.abs().max(dy.abs()) > 100_000.0 {
            return Err(invalid("the move is out of range"));
        }
        let moved = |points: Vec<(f64, f64)>| {
            numbers(points.into_iter().flat_map(|p| [p.0 + dx, p.1 + dy]))
        };
        for key in ["Rect", "L", "Vertices", "CL", "QuadPoints"] {
            if dict.has(key.as_bytes()) {
                let points = self.points(dict, key.as_bytes());
                if points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
                    return Err(EngineError::NotEditable("a position is damaged".into()));
                }
                dict.set(key, moved(points));
            }
        }
        if dict.has(b"InkList") {
            let strokes: Vec<Object> = self
                .array(dict, b"InkList")
                .iter()
                .map(|stroke| {
                    let mut points = self.pairs(self.resolve(stroke));
                    points.retain(|p| p.0.is_finite() && p.1.is_finite());
                    moved(points)
                })
                .collect();
            dict.set("InkList", strokes);
        }
        Ok(())
    }

    /// Shows a stamp's artwork with another opacity.
    fn fade_stamp(&mut self, dict: &mut Dictionary, opacity: f32) -> Result<Objects, EngineError> {
        let no_look = || EngineError::NotEditable("the stamp has no appearance".into());
        let current_id = normal_appearance(dict).ok_or_else(no_look)?;
        let Some(Object::Stream(current)) = self.object(current_id) else {
            return Err(no_look());
        };
        let ours = current
            .dict
            .get(b"Resources")
            .and_then(Object::as_dict)
            .and_then(|r| r.get(b"XObject"))
            .and_then(Object::as_dict)
            .and_then(|x| x.get(b"LmStamp"))
            .and_then(Object::as_reference)
            .ok();
        let quad = |key: &[u8]| -> Option<Vec<f64>> {
            let values: Vec<f64> = self
                .array(&current.dict, key)
                .iter()
                .filter_map(|o| self.resolve(o).as_float_f64().ok())
                .filter(|v| v.is_finite())
                .collect();
            Some(values).filter(|v| v.len() >= 4)
        };
        let b = quad(b"BBox").ok_or_else(no_look)?;
        let bbox = [b[0], b[1], b[2], b[3]];
        let matrix = quad(b"Matrix")
            .filter(|m| m.len() == 6)
            .map(|m| [m[0], m[1], m[2], m[3], m[4], m[5]]);
        let mut out = Objects::new();
        let outer = if let Some(inner) = ours {
            out.extend(self.unused_after(dict, Some(inner)));
            stamp::outer(inner, bbox, matrix, opacity)
        } else {
            // The old form applies its own matrix, so the new one covers the box that results.
            let m = matrix.unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
            let corners = [(0, 1), (2, 1), (2, 3), (0, 3)].map(|(x, y)| {
                let (x, y) = (bbox[x], bbox[y]);
                (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
            });
            let edge = |pick: fn(&(f64, f64)) -> f64, best: fn(f64, f64) -> f64| {
                corners.iter().map(pick).fold(f64::NAN, best)
            };
            let covered = [
                edge(|p| p.0, f64::min),
                edge(|p| p.1, f64::min),
                edge(|p| p.0, f64::max),
                edge(|p| p.1, f64::max),
            ];
            stamp::outer(current_id, covered, None, opacity)
        };
        let outer_id = self.allocate()?;
        dict.set("CA", real(f64::from(opacity)));
        dict.set("AP", ap_dict(outer_id));
        out.push((outer_id, outer.into()));
        Ok(out)
    }

    /// Removes the appearance of an annotation that is about to lose it, where it was made since
    /// the last save, so it doesn't end up unused in the file. `keep` stays, with what it uses.
    fn unused_after(&self, dict: &Dictionary, keep: Option<ObjectId>) -> Objects {
        let mut found: Vec<ObjectId> = Vec::new();
        let mut queue: Vec<ObjectId> = normal_appearance(dict).into_iter().collect();
        while let Some(id) = queue.pop() {
            if Some(id) == keep || found.contains(&id) || self.base.contains_key(&id) {
                continue;
            }
            let Some(Object::Stream(Stream { dict, .. })) = self.object(id) else {
                continue;
            };
            found.push(id);
            queue.extend(dict.get(b"SMask").and_then(Object::as_reference));
            if let Ok(shown) = dict
                .get(b"Resources")
                .and_then(Object::as_dict)
                .and_then(|r| r.get(b"XObject"))
                .and_then(Object::as_dict)
            {
                queue.extend(shown.iter().filter_map(|(_, o)| o.as_reference().ok()));
            }
        }
        found.into_iter().map(|id| (id, Object::Null)).collect()
    }

    fn delete(&self, page: PageIndex, id: ObjectId) -> Result<Objects, EngineError> {
        let page_id = self.page_id(page).ok_or_else(|| invalid("unknown page"))?;
        let entries = self.annots(page_id);
        // The annotation, then everything attached to something already on the list.
        let mut removed = vec![id];
        loop {
            let before = removed.len();
            for entry in entries {
                let Ok(entry_id) = entry.as_reference() else {
                    continue;
                };
                let Some(dict) = self.object(entry_id).and_then(|o| o.as_dict().ok()) else {
                    continue;
                };
                let attached = [&b"IRT"[..], b"Parent"].iter().any(|key| {
                    dict.get(key)
                        .and_then(Object::as_reference)
                        .is_ok_and(|target| removed.contains(&target))
                }) && markup_or_popup(dict);
                if attached && !removed.contains(&entry_id) {
                    removed.push(entry_id);
                }
            }
            if removed.len() == before {
                break;
            }
        }
        let kept = entries
            .iter()
            .filter(|e| !e.as_reference().is_ok_and(|r| removed.contains(&r)))
            .cloned()
            .collect();
        let mut out = vec![self.with_annots(page_id, kept)?];
        for id in removed {
            if let Ok(dict) = self.dict(id) {
                out.extend(self.unused_after(dict, None));
            }
            out.push((id, Object::Null));
        }
        Ok(out)
    }
}

/// The appearance stream an annotation shows, when it has a single one.
fn normal_appearance(dict: &Dictionary) -> Option<ObjectId> {
    let ap = dict.get(b"AP").ok()?.as_dict().ok()?;
    ap.get(b"N").ok()?.as_reference().ok()
}

/// Form fields use /Parent for the field tree, so only comments and popups follow it.
fn markup_or_popup(dict: &Dictionary) -> bool {
    !dict
        .get(b"Subtype")
        .and_then(Object::as_name)
        .is_ok_and(|s| s == b"Widget")
}
