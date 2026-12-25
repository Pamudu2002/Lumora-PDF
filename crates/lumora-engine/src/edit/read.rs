//! Turns annotation dictionaries into [`Annotation`]s. Everything here is untrusted: missing or
//! broken values fall back to defaults and never fail the whole page.

use lopdf::{Dictionary, Object, ObjectId, decode_text_string};

use super::EditState;
use super::geometry::{PageGeometry, PagePoint};
use crate::annotation::{Annotation, AnnotationKind, Color, MarkupStyle, Point};
use crate::content::{Rect, format_pdf_date};
use crate::types::PageIndex;

/// Annotations read per page.
const MAX_ANNOTATIONS_PER_PAGE: usize = 5_000;
/// Numbers read from one array (points, quads).
const MAX_NUMBERS: usize = 200_000;
/// Strokes read from one ink annotation.
const MAX_STROKES: usize = 10_000;
/// Characters kept from one comment.
const MAX_TEXT: usize = 65_536;
/// Annotation flags: Invisible-if-unknown is ignored; these stop editing.
const FLAG_READ_ONLY: i64 = 1 << 6;
const FLAG_LOCKED: i64 = 1 << 7;
const FLAG_HIDDEN: i64 = 1 << 1;

/// The id the UI uses for an annotation object.
pub(super) fn format_id(id: ObjectId) -> String {
    format!("{}.{}", id.0, id.1)
}

/// Parses an id made by [`format_id`].
pub(super) fn parse_id(id: &str) -> Option<ObjectId> {
    let (number, generation) = id.split_once('.')?;
    Some((number.parse().ok()?, generation.parse().ok()?))
}

/// The markup style of a PDF subtype.
pub(super) fn markup_style(subtype: &[u8]) -> Option<MarkupStyle> {
    match subtype {
        b"Highlight" => Some(MarkupStyle::Highlight),
        b"Underline" => Some(MarkupStyle::Underline),
        b"StrikeOut" => Some(MarkupStyle::StrikeOut),
        b"Squiggly" => Some(MarkupStyle::Squiggly),
        _ => None,
    }
}

impl EditState {
    /// The annotations of a page in drawing order. Links, form fields and popups are left out:
    /// links have their own layer, and the other two belong to something else.
    pub(crate) fn annotations(&self, page: PageIndex) -> Vec<Annotation> {
        let (Some(geometry), Some(page_id)) = (self.geometry(page), self.page_id(page)) else {
            return Vec::new();
        };
        self.annots(page_id)
            .iter()
            .take(MAX_ANNOTATIONS_PER_PAGE)
            .enumerate()
            .filter_map(|(index, entry)| {
                let dict = self.resolve(entry).as_dict().ok()?;
                let object_id = entry.as_reference().ok();
                self.annotation(dict, object_id, index, page, geometry)
            })
            .collect()
    }

    fn annotation(
        &self,
        dict: &Dictionary,
        object_id: Option<ObjectId>,
        index: usize,
        page: PageIndex,
        geometry: PageGeometry,
    ) -> Option<Annotation> {
        let subtype = self.name(dict, b"Subtype")?;
        if matches!(subtype.as_str(), "Link" | "Widget" | "Popup") {
            return None;
        }
        let flags = self.number(dict, b"F").unwrap_or(0.0) as i64;
        if flags & FLAG_HIDDEN != 0 {
            return None;
        }
        let corners = self.points(dict, b"Rect");
        let rect = geometry.bounds(corners.get(..2)?)?;
        Some(Annotation {
            id: object_id.map_or_else(|| format!("inline-{index}"), format_id),
            page,
            kind: self.kind(dict, &subtype, geometry, rect),
            rect,
            color: self.color(dict, b"C"),
            opacity: self
                .number(dict, b"CA")
                .map_or(1.0, |v| v.clamp(0.0, 1.0) as f32),
            contents: self.text(dict, b"Contents").unwrap_or_default(),
            author: self.text(dict, b"T").filter(|t| !t.trim().is_empty()),
            modified: self
                .text(dict, b"M")
                .or_else(|| self.text(dict, b"CreationDate"))
                .map(|d| format_pdf_date(&d)),
            reply_to: dict
                .get(b"IRT")
                .and_then(Object::as_reference)
                .ok()
                .map(format_id),
            state: self.text(dict, b"State"),
            editable: object_id.is_some() && flags & (FLAG_READ_ONLY | FLAG_LOCKED) == 0,
        })
    }

    fn kind(
        &self,
        dict: &Dictionary,
        subtype: &str,
        geometry: PageGeometry,
        rect: Rect,
    ) -> AnnotationKind {
        let shown = |points: Vec<PagePoint>| -> Vec<Point> {
            points
                .into_iter()
                .filter_map(|p| geometry.to_display(p))
                .collect()
        };
        if let Some(style) = markup_style(subtype.as_bytes()) {
            let mut rects: Vec<Rect> = self
                .points(dict, b"QuadPoints")
                .as_chunks::<4>()
                .0
                .iter()
                .filter_map(|quad| geometry.bounds(quad))
                .collect();
            if rects.is_empty() {
                rects.push(rect);
            }
            return AnnotationKind::Markup { style, rects };
        }
        let width = self.border_width(dict);
        let fill = self.color(dict, b"IC");
        match subtype {
            "Text" => AnnotationKind::Note {
                icon: self.name(dict, b"Name").unwrap_or_else(|| "Note".into()),
            },
            "FreeText" => AnnotationKind::FreeText {
                font_size: self.text(dict, b"DA").and_then(|da| font_size(&da)),
            },
            "Ink" => AnnotationKind::Ink {
                strokes: self
                    .array(dict, b"InkList")
                    .iter()
                    .take(MAX_STROKES)
                    .map(|stroke| shown(self.pairs(self.resolve(stroke))))
                    .collect(),
                width,
            },
            "Square" => AnnotationKind::Square { width, fill },
            "Circle" => AnnotationKind::Circle { width, fill },
            "Line" => {
                let ends = shown(self.points(dict, b"L"));
                let endings = self.array(dict, b"LE");
                let ending = |i: usize| {
                    endings
                        .get(i)
                        .and_then(|o| self.resolve(o).as_name().ok())
                        .map_or_else(|| "None".to_string(), lossy)
                };
                let corner = Point {
                    x: rect.x,
                    y: rect.y,
                };
                AnnotationKind::Line {
                    start: ends.first().copied().unwrap_or(corner),
                    end: ends.get(1).copied().unwrap_or(corner),
                    width,
                    start_ending: ending(0),
                    end_ending: ending(1),
                }
            }
            "Polygon" => AnnotationKind::Polygon {
                points: shown(self.points(dict, b"Vertices")),
                width,
                fill,
            },
            "PolyLine" => AnnotationKind::PolyLine {
                points: shown(self.points(dict, b"Vertices")),
                width,
            },
            "Stamp" => AnnotationKind::Stamp {
                name: self.name(dict, b"Name").unwrap_or_else(|| "Draft".into()),
            },
            other => AnnotationKind::Other {
                subtype: other.to_string(),
            },
        }
    }

    fn array<'a>(&'a self, dict: &'a Dictionary, key: &[u8]) -> &'a [Object] {
        dict.get(key)
            .ok()
            .and_then(|o| self.resolve(o).as_array().ok())
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn number(&self, dict: &Dictionary, key: &[u8]) -> Option<f64> {
        self.resolve(dict.get(key).ok()?).as_float_f64().ok()
    }

    pub(super) fn name(&self, dict: &Dictionary, key: &[u8]) -> Option<String> {
        self.resolve(dict.get(key).ok()?).as_name().ok().map(lossy)
    }

    /// A text string with control characters (other than line breaks) removed.
    fn text(&self, dict: &Dictionary, key: &[u8]) -> Option<String> {
        let raw = decode_text_string(self.resolve(dict.get(key).ok()?)).ok()?;
        Some(
            raw.replace("\r\n", "\n")
                .replace('\r', "\n")
                .chars()
                .filter(|c| *c == '\n' || !c.is_control())
                .take(MAX_TEXT)
                .collect(),
        )
    }

    /// The number pairs of an array entry.
    pub(super) fn points(&self, dict: &Dictionary, key: &[u8]) -> Vec<PagePoint> {
        dict.get(key)
            .map(|o| self.pairs(self.resolve(o)))
            .unwrap_or_default()
    }

    fn pairs(&self, array: &Object) -> Vec<PagePoint> {
        let Ok(items) = array.as_array() else {
            return Vec::new();
        };
        let number = |o: &Object| self.resolve(o).as_float_f64().unwrap_or(f64::NAN);
        items
            .iter()
            .take(MAX_NUMBERS)
            .map(number)
            .collect::<Vec<_>>()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0], p[1]))
            .collect()
    }

    /// A color array: gray, RGB or CMYK.
    pub(super) fn color(&self, dict: &Dictionary, key: &[u8]) -> Option<Color> {
        let parts: Vec<f64> = self
            .array(dict, key)
            .iter()
            .take(5)
            .map(|o| {
                self.resolve(o)
                    .as_float_f64()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
            })
            .collect();
        let rgb = match parts[..] {
            [gray] => [gray; 3],
            [r, g, b] => [r, g, b],
            [c, m, y, k] => [c, m, y].map(|v| (1.0 - v) * (1.0 - k)),
            _ => return None,
        };
        let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
        Some(Color { r, g, b })
    }

    /// Line width from /BS or the older /Border; PDF's default is 1.
    fn border_width(&self, dict: &Dictionary) -> f32 {
        let style = dict
            .get(b"BS")
            .ok()
            .and_then(|o| self.resolve(o).as_dict().ok())
            .and_then(|bs| self.number(bs, b"W"));
        let border = || {
            self.array(dict, b"Border")
                .get(2)
                .and_then(|o| self.resolve(o).as_float_f64().ok())
        };
        style.or_else(border).unwrap_or(1.0).clamp(0.0, 1000.0) as f32
    }
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The size operand of `Tf` in a default appearance string such as "/Helv 12 Tf 0 g".
fn font_size(da: &str) -> Option<f32> {
    let tokens: Vec<&str> = da.split_whitespace().collect();
    let at = tokens.iter().position(|t| *t == "Tf")?;
    let size: f32 = tokens.get(at.checked_sub(1)?)?.parse().ok()?;
    (size.is_finite() && size > 0.0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        assert_eq!(parse_id(&format_id((12, 3))), Some((12, 3)));
        assert_eq!(parse_id("inline-4"), None);
        assert_eq!(parse_id("x.1"), None);
    }

    #[test]
    fn reads_the_font_size() {
        assert_eq!(font_size("0 g /Helv 12.5 Tf"), Some(12.5));
        assert_eq!(font_size("Tf"), None);
        assert_eq!(font_size("/Helv 0 Tf"), None);
    }
}
