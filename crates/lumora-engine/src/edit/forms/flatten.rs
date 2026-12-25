//! Turning fields into ordinary page contents.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use lopdf::{Dictionary, Object, ObjectId, Stream};

use super::tree::Kind;
use super::{Editor, is_hidden, rect_of};
use crate::edit::store::{ObjectStore, is_name};
use crate::error::EngineError;
use crate::types::PageIndex;

/// The first number of the names given to flattened fields in a page's resources.
const NAME: &str = "LumoraField";

impl Editor<'_> {
    pub(super) fn flatten(&mut self, ids: Option<&[String]>) -> Result<(), EngineError> {
        let mut chosen = self.chosen_or_all(ids)?;
        // A signature is only valid as a field.
        chosen.retain(|at| {
            let field = self.tree.fields.get(*at);
            field.is_some_and(|field| field.kind != Kind::Signature)
        });
        if chosen.is_empty() {
            return Ok(());
        }
        self.open_form()?;
        let mut drawn: BTreeMap<PageIndex, Vec<(ObjectId, [f64; 6])>> = BTreeMap::new();
        let mut gone = BTreeSet::new();
        for at in chosen {
            let field = self.field(at)?;
            let widgets: Vec<ObjectId> = field
                .widgets
                .iter()
                .filter_map(|w| w.last().copied())
                .collect();
            if field.kind.is_written() && widgets.iter().any(|w| self.shown_look(*w).is_none()) {
                self.redraw(at)?;
            } else if field.kind.is_switch() {
                self.redraw_switch(&field, false)?;
            }
            for widget in widgets {
                gone.insert(widget);
                let Some((page, _)) = self.tree.places.get(&widget).copied() else {
                    continue;
                };
                if is_hidden(&self.draft, widget) {
                    continue;
                }
                if let Some(look) = self.shown_look(widget)
                    && let Some(matrix) = self.placement(widget, look)
                {
                    drawn.entry(page).or_default().push((look, matrix));
                }
            }
        }
        for (page, looks) in drawn {
            let page = self.page_id(page)?;
            self.draw_on(page, &looks)?;
        }
        let kept: BTreeSet<ObjectId> = gone.clone();
        self.remove_fields(&kept);
        Ok(())
    }

    /// Removes widgets but keeps the looks that their pages draw now.
    fn remove_fields(&mut self, widgets: &BTreeSet<ObjectId>) {
        for widget in widgets {
            self.draft.change(*widget, |dict| {
                dict.remove(b"AP");
            });
        }
        self.remove_widgets(widgets);
        // Without fields there is no form.
        let is_empty = self
            .form_dict()
            .is_some_and(|form| self.draft.array(form, b"Fields").is_empty());
        if is_empty {
            self.draft.change(self.root, |catalog| {
                catalog.remove(b"AcroForm");
            });
        }
    }

    /// The form XObject a widget shows now.
    fn shown_look(&self, widget: ObjectId) -> Option<ObjectId> {
        let dict = self.draft.dict_at(widget)?;
        let looks = self.draft.entry_dict(dict, b"AP")?.get(b"N").ok()?;
        let id = match self.draft.resolve(looks) {
            Object::Dictionary(states) => {
                let state = dict.get(b"AS").ok()?.as_name().ok()?;
                states.get(state).ok()?.as_reference().ok()?
            }
            _ => looks.as_reference().ok()?,
        };
        match self.draft.object(id) {
            Some(Object::Stream(look)) if is_name(&look.dict, b"Subtype", b"Form") => Some(id),
            _ => None,
        }
    }

    /// The matrix that puts a look into its widget's rectangle (ISO 32000-1, 12.5.5).
    fn placement(&self, widget: ObjectId, look: ObjectId) -> Option<[f64; 6]> {
        let rect = rect_of(&self.draft, widget)?;
        let Some(Object::Stream(look)) = self.draft.object(look) else {
            return None;
        };
        let list = |key: &[u8]| -> Vec<f64> {
            let values = self.draft.array(&look.dict, key).iter().take(6);
            values
                .filter_map(|o| self.draft.resolve(o).as_float_f64().ok())
                .collect()
        };
        let [x0, y0, x1, y1] = list(b"BBox")[..] else {
            return None;
        };
        let m = match list(b"Matrix")[..] {
            [a, b, c, d, e, f] => [a, b, c, d, e, f],
            _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        };
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
        let low = corners
            .iter()
            .fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let high = corners
            .iter()
            .fold((f64::MIN, f64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        let (w, h) = (high.0 - low.0, high.1 - low.1);
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        let (sx, sy) = ((rect[2] - rect[0]) / w, (rect[3] - rect[1]) / h);
        let matrix = [sx, 0.0, 0.0, sy, rect[0] - low.0 * sx, rect[1] - low.1 * sy];
        matrix.iter().all(|v| v.is_finite()).then_some(matrix)
    }

    /// Adds looks to the contents of a page.
    fn draw_on(
        &mut self,
        page: ObjectId,
        looks: &[(ObjectId, [f64; 6])],
    ) -> Result<(), EngineError> {
        // Resources can be shared with other pages, so this page gets its own.
        let mut resources = self
            .draft
            .inherited(page, b"Resources")
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        let mut objects = self
            .draft
            .entry_dict(&resources, b"XObject")
            .cloned()
            .unwrap_or_default();
        // What the page drew before may have changed the coordinates.
        let mut ops = String::from("\nQ\n");
        let mut number = 0;
        for (look, m) in looks {
            let name = loop {
                number += 1;
                let name = format!("{NAME}{number}");
                if !objects.has(name.as_bytes()) {
                    break name;
                }
            };
            objects.set(name.as_str(), Object::Reference(*look));
            let _ = writeln!(
                ops,
                "q {:.5} {:.5} {:.5} {:.5} {:.3} {:.3} cm /{name} Do Q",
                m[0], m[1], m[2], m[3], m[4], m[5]
            );
        }
        resources.set("XObject", objects);
        let contents = self
            .draft
            .dict_at(page)
            .and_then(|dict| dict.get(b"Contents").ok());
        let mut parts = match contents {
            Some(Object::Array(parts)) => parts.clone(),
            Some(Object::Reference(id)) => match self.draft.resolve(&Object::Reference(*id)) {
                Object::Array(parts) => parts.clone(),
                Object::Stream(_) => vec![Object::Reference(*id)],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let stream = |ops: String| Stream::new(Dictionary::new(), ops.into_bytes());
        let before = self.draft.add(stream("q\n".into()))?;
        let after = self.draft.add(stream(ops))?;
        parts.insert(0, Object::Reference(before));
        parts.push(Object::Reference(after));
        self.draft.change(page, |dict| {
            dict.set("Resources", resources);
            dict.set("Contents", parts);
        });
        Ok(())
    }
}
