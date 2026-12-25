//! Applying [`EngineOp`]s: each one becomes a set of new object values.

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary, text_string};

use super::appearance::{self, Quad, ap_dict, numbers, real};
use super::read::{format_id, markup_style, parse_id};
use super::time::pdf_now;
use super::{EditState, ObjectPatch};
use crate::annotation::{AnnotationChanges, Color, EngineOp, MarkupStyle, NewMarkup};
use crate::content::Rect;
use crate::error::EngineError;
use crate::types::PageIndex;

/// Lines one markup may cover.
const MAX_RECTS: usize = 5_000;
/// Annotation flag: print the annotation with the page.
const FLAG_PRINT: i64 = 1 << 2;

/// The color of markup that doesn't name one (PDFium and Acrobat draw it black).
const BLACK: Color = Color { r: 0, g: 0, b: 0 };

fn invalid(what: &str) -> EngineError {
    EngineError::InvalidRequest(what.into())
}

fn check_opacity(opacity: f32) -> Result<f32, EngineError> {
    if (0.0..=1.0).contains(&opacity) {
        Ok(opacity)
    } else {
        Err(invalid("opacity is outside 0..=1"))
    }
}

fn color_array(color: Color) -> Object {
    numbers([color.r, color.g, color.b].map(|c| f64::from(c) / 255.0))
}

fn subtype_name(style: MarkupStyle) -> &'static str {
    match style {
        MarkupStyle::Highlight => "Highlight",
        MarkupStyle::Underline => "Underline",
        MarkupStyle::StrikeOut => "StrikeOut",
        MarkupStyle::Squiggly => "Squiggly",
    }
}

impl EditState {
    /// Applies a change. Returns the annotation it is about and the patch that undoes it. When it
    /// fails, nothing has changed.
    pub(crate) fn apply(&mut self, op: EngineOp) -> Result<(String, ObjectPatch), EngineError> {
        self.check_editable()?;
        let (id, objects) = match op {
            EngineOp::AddMarkup { page, markup } => self.add_markup(page, markup)?,
            EngineOp::UpdateAnnotation { page, id, changes } => {
                let object_id = self.find(page, &id)?;
                (object_id, self.update(object_id, changes)?)
            }
            EngineOp::DeleteAnnotation { page, id } => {
                let object_id = self.find(page, &id)?;
                (object_id, self.delete(page, object_id)?)
            }
        };
        Ok((format_id(id), self.swap(ObjectPatch(objects))))
    }

    fn allocate(&mut self) -> Result<ObjectId, EngineError> {
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or_else(|| EngineError::NotEditable("no free object numbers".into()))?;
        Ok((id, 0))
    }

    /// The object of an editable annotation on a page.
    fn find(&self, page: PageIndex, id: &str) -> Result<ObjectId, EngineError> {
        let object_id = parse_id(id).ok_or_else(|| invalid("unknown annotation"))?;
        match self.annotations(page).iter().find(|a| a.id == id) {
            Some(a) if a.editable => Ok(object_id),
            Some(_) => Err(EngineError::NotEditable("the annotation is locked".into())),
            None => Err(invalid("unknown annotation")),
        }
    }

    fn add_markup(
        &mut self,
        page: PageIndex,
        markup: NewMarkup,
    ) -> Result<(ObjectId, Vec<(ObjectId, Object)>), EngineError> {
        let out_of_range = EngineError::PageOutOfRange {
            page,
            page_count: self.pages.len() as u32,
        };
        let (Some(page_id), Some(geometry)) = (self.page_id(page), self.geometry(page)) else {
            return Err(out_of_range);
        };
        let opacity = check_opacity(markup.opacity)?;
        if markup.rects.is_empty() || markup.rects.len() > MAX_RECTS {
            return Err(invalid("markup needs between 1 and 5000 areas"));
        }
        let usable = |r: &Rect| r.is_finite() && r.width > 0.0 && r.height > 0.0;
        if !markup.rects.iter().all(usable) {
            return Err(invalid("a marked area is empty"));
        }
        let quads: Vec<Quad> = markup
            .rects
            .iter()
            .map(|r| {
                let (x1, y1) = (r.x + r.width, r.y + r.height);
                [
                    geometry.to_page(r.x, r.y),
                    geometry.to_page(x1, r.y),
                    geometry.to_page(r.x, y1),
                    geometry.to_page(x1, y1),
                ]
            })
            .collect();

        let annotation_id = self.allocate()?;
        let stream_id = self.allocate()?;
        let look = appearance::markup(markup.style, &quads, markup.color, opacity);
        let now = pdf_now();
        let mut dict = dictionary! {
            "Type" => "Annot",
            "Subtype" => subtype_name(markup.style),
            "Rect" => numbers(look.rect),
            "QuadPoints" => numbers(quads.iter().flatten().flat_map(|p| [p.0, p.1])),
            "C" => color_array(markup.color),
            "CA" => real(f64::from(opacity)),
            "F" => FLAG_PRINT,
            "P" => Object::Reference(page_id),
            "M" => Object::string_literal(now.clone()),
            "CreationDate" => Object::string_literal(now.clone()),
            // Unique on the page: object numbers are never reused, and the time covers merged files.
            "NM" => Object::string_literal(format!("lumora-{}-{}", annotation_id.0, &now[2..])),
            "Contents" => text_string(&markup.contents),
            "AP" => ap_dict(stream_id),
        };
        if let Some(author) = markup.author.filter(|a| !a.trim().is_empty()) {
            dict.set("T", text_string(&author));
        }
        let mut entries = self.annots(page_id).to_vec();
        entries.push(Object::Reference(annotation_id));
        Ok((
            annotation_id,
            vec![
                (annotation_id, dict.into()),
                (stream_id, look.stream.into()),
                self.with_annots(page_id, entries)?,
            ],
        ))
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

    fn dict(&self, id: ObjectId) -> Result<&Dictionary, EngineError> {
        self.object(id)
            .and_then(|o| o.as_dict().ok())
            .ok_or_else(|| EngineError::NotEditable("an object is missing".into()))
    }

    fn update(
        &mut self,
        id: ObjectId,
        changes: AnnotationChanges,
    ) -> Result<Vec<(ObjectId, Object)>, EngineError> {
        let mut dict = self.dict(id)?.clone();
        let mut out = Vec::new();
        if changes.color.is_some() || changes.opacity.is_some() {
            let style = dict
                .get(b"Subtype")
                .and_then(Object::as_name)
                .ok()
                .and_then(markup_style)
                .ok_or_else(|| {
                    EngineError::NotEditable("only text markup can be recolored".into())
                })?;
            let color = changes
                .color
                .or_else(|| self.color(&dict, b"C"))
                .unwrap_or(BLACK);
            let current = self.number(&dict, b"CA").unwrap_or(1.0).clamp(0.0, 1.0) as f32;
            let opacity = check_opacity(changes.opacity.unwrap_or(current))?;
            let quads: Vec<Quad> = self
                .points(&dict, b"QuadPoints")
                .as_chunks::<4>()
                .0
                .iter()
                .take(MAX_RECTS)
                .filter(|q| q.iter().all(|p| p.0.is_finite() && p.1.is_finite()))
                .map(|q| [q[0], q[1], q[2], q[3]])
                .collect();
            if quads.is_empty() {
                return Err(EngineError::NotEditable("the markup has no areas".into()));
            }
            let look = appearance::markup(style, &quads, color, opacity);
            if let Some(old) = self.unsaved_appearance(&dict) {
                out.push((old, Object::Null));
            }
            let stream_id = self.allocate()?;
            dict.set("C", color_array(color));
            dict.set("CA", real(f64::from(opacity)));
            dict.set("Rect", numbers(look.rect));
            dict.set("AP", ap_dict(stream_id));
            out.push((stream_id, look.stream.into()));
        }
        if let Some(contents) = changes.contents {
            dict.set("Contents", text_string(&contents));
            // The rich-text copy would no longer match, and some viewers prefer it.
            dict.remove(b"RC");
        }
        dict.set("M", Object::string_literal(pdf_now()));
        out.push((id, dict.into()));
        Ok(out)
    }

    /// The appearance stream of an annotation if it was made since the last save, so replacing it
    /// leaves nothing unused in the file.
    fn unsaved_appearance(&self, dict: &Dictionary) -> Option<ObjectId> {
        let ap = dict.get(b"AP").ok()?.as_dict().ok()?;
        let id = ap.get(b"N").ok()?.as_reference().ok()?;
        let unsaved = !self.base.contains_key(&id);
        (unsaved && matches!(self.object(id), Some(Object::Stream(Stream { .. })))).then_some(id)
    }

    fn delete(
        &self,
        page: PageIndex,
        id: ObjectId,
    ) -> Result<Vec<(ObjectId, Object)>, EngineError> {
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
            if let Some(appearance) = self.dict(id).ok().and_then(|d| self.unsaved_appearance(d)) {
                out.push((appearance, Object::Null));
            }
            out.push((id, Object::Null));
        }
        Ok(out)
    }
}

/// Form fields use /Parent for the field tree, so only comments and popups follow it.
fn markup_or_popup(dict: &Dictionary) -> bool {
    !dict
        .get(b"Subtype")
        .and_then(Object::as_name)
        .is_ok_and(|s| s == b"Widget")
}
