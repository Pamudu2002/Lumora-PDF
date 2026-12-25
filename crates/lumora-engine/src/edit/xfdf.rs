//! XFDF: comments as an XML file that other PDF programs can import (ISO 19444-1).
//!
//! Positions in XFDF are in PDF page space, unlike everywhere else in the engine.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;

use lopdf::{Object, text_string};
use quick_xml::Reader;
use quick_xml::escape::escape;
use quick_xml::events::{BytesStart, Event};

use super::geometry::{PageGeometry, PagePoint};
use super::ops::invalid;
use super::read::parse_id;
use super::store::ObjectStore;
use super::{EditState, ObjectPatch};
use crate::annotation::{
    Annotation, AnnotationKind, Color, LineEnding, MarkupStyle, NewAnnotation, Point, TextAlign,
};
use crate::content::Rect;
use crate::error::EngineError;
use crate::types::PageIndex;

/// Largest XFDF file accepted.
const MAX_XFDF_BYTES: usize = 64 * 1024 * 1024;
/// Annotations imported from one file.
const MAX_IMPORTED: usize = 20_000;

fn hex(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

fn parse_hex(value: &str) -> Option<Color> {
    let digits = value.strip_prefix('#').filter(|d| d.len() == 6)?;
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some(Color {
        r: (number >> 16) as u8,
        g: (number >> 8) as u8,
        b: number as u8,
    })
}

fn joined(points: &[PagePoint], between: &str) -> String {
    points
        .iter()
        .map(|p| format!("{:.3},{:.3}", p.0, p.1))
        .collect::<Vec<_>>()
        .join(between)
}

/// One element being written.
struct Element {
    name: &'static str,
    attributes: String,
    children: String,
}

impl Element {
    fn attribute(&mut self, name: &str, value: &str) {
        // Writing to a String can't fail.
        let _ = write!(self.attributes, " {name}=\"{}\"", escape(value));
    }

    fn child(&mut self, name: &str, text: &str) {
        let _ = write!(self.children, "<{name}>{}</{name}>", escape(text));
    }
}

/// Removes characters XML can't hold.
pub(super) fn xml_text(text: &str) -> String {
    text.chars()
        .filter(|c| {
            matches!(c, '\n' | '\t') || (*c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))
        })
        .collect()
}

/// The text of an entity. Unknown ones are dropped; nothing is ever loaded from outside.
pub(super) fn entity(name: &str) -> String {
    quick_xml::escape::unescape(&format!("&{name};"))
        .map(Cow::into_owned)
        .unwrap_or_default()
}

impl EditState {
    /// Every annotation of the document as an XFDF file. `file_name` is the PDF it belongs to.
    pub(crate) fn export_xfdf(&self, file_name: &str) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n<annots>\n",
        );
        for page in 0..self.pages.len() as PageIndex {
            let Some(geometry) = self.geometry(page) else {
                continue;
            };
            for annotation in self.annotations(page) {
                if let Some(e) = self.element(&annotation, geometry) {
                    let _ = writeln!(out, "<{0}{1}>{2}</{0}>", e.name, e.attributes, e.children);
                }
            }
        }
        let _ = write!(
            out,
            "</annots>\n<f href=\"{}\"/>\n</xfdf>\n",
            escape(xml_text(file_name))
        );
        out
    }

    /// The annotation's own name, or its id when it has none.
    fn unique_name(&self, id: &str) -> String {
        parse_id(id)
            .and_then(|id| self.dict(id).ok())
            .and_then(|dict| self.text(dict, b"NM"))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| id.to_string())
    }

    fn element(&self, a: &Annotation, geometry: PageGeometry) -> Option<Element> {
        let name = match &a.kind {
            AnnotationKind::Markup { style, .. } => match style {
                MarkupStyle::Highlight => "highlight",
                MarkupStyle::Underline => "underline",
                MarkupStyle::StrikeOut => "strikeout",
                MarkupStyle::Squiggly => "squiggly",
            },
            AnnotationKind::Note { .. } => "text",
            AnnotationKind::FreeText { .. } => "freetext",
            AnnotationKind::Ink { .. } => "ink",
            AnnotationKind::Square { .. } => "square",
            AnnotationKind::Circle { .. } => "circle",
            AnnotationKind::Line { .. } => "line",
            AnnotationKind::Polygon { .. } => "polygon",
            AnnotationKind::PolyLine { .. } => "polyline",
            AnnotationKind::Stamp { .. } => "stamp",
            AnnotationKind::Other { .. } => return None,
        };
        let mut e = Element {
            name,
            attributes: String::new(),
            children: String::new(),
        };
        let page_points = |points: &[Point]| -> Vec<PagePoint> {
            points.iter().map(|p| geometry.to_page(p.x, p.y)).collect()
        };
        let r = geometry.rect_to_page(&a.rect);
        e.attribute("page", &a.page.to_string());
        e.attribute("rect", &joined(&[(r[0], r[1]), (r[2], r[3])], ","));
        e.attribute("name", &xml_text(&self.unique_name(&a.id)));
        e.attribute(
            "flags",
            if a.reply_to.is_some() {
                "hidden,print"
            } else {
                "print"
            },
        );
        e.attribute("opacity", &format!("{:.3}", a.opacity));
        let dict = parse_id(&a.id).and_then(|id| self.dict(id).ok());
        for (attribute, key) in [("date", &b"M"[..]), ("creationdate", b"CreationDate")] {
            if let Some(date) = dict.and_then(|d| self.text(d, key)) {
                e.attribute(attribute, &xml_text(&date));
            }
        }
        if let Some(author) = &a.author {
            e.attribute("title", &xml_text(author));
        }
        if let Some(parent) = &a.reply_to {
            e.attribute("inreplyto", &xml_text(&self.unique_name(parent)));
            e.attribute("replyType", "reply");
        }
        if let Some(state) = &a.state {
            let marked = matches!(state.as_str(), "Marked" | "Unmarked");
            e.attribute("statemodel", if marked { "Marked" } else { "Review" });
            e.attribute("state", &xml_text(state));
        }
        // A text box's color is its background; the text color is in the default appearance.
        let color = match &a.kind {
            AnnotationKind::FreeText { fill, .. } => *fill,
            _ => a.color,
        };
        if let Some(color) = color {
            e.attribute("color", &hex(color));
        }
        match &a.kind {
            AnnotationKind::Markup { rects, .. } => {
                let corners: Vec<PagePoint> = rects
                    .iter()
                    .flat_map(|r| {
                        let (x1, y1) = (r.x + r.width, r.y + r.height);
                        [(r.x, r.y), (x1, r.y), (r.x, y1), (x1, y1)]
                    })
                    .map(|(x, y)| geometry.to_page(x, y))
                    .collect();
                e.attribute("coords", &joined(&corners, ","));
            }
            AnnotationKind::Note { icon } => e.attribute("icon", &xml_text(icon)),
            AnnotationKind::Stamp { name } => e.attribute("icon", &xml_text(name)),
            AnnotationKind::FreeText {
                font,
                font_size,
                align,
                width,
                ..
            } => {
                e.attribute("width", &format!("{width:.3}"));
                e.attribute(
                    "justification",
                    match align {
                        TextAlign::Left => "left",
                        TextAlign::Center => "centered",
                        TextAlign::Right => "right",
                    },
                );
                let face = super::metrics::Face::from(*font).resource_name();
                let c = a.color.unwrap_or(Color { r: 0, g: 0, b: 0 });
                let [r, g, b] = [c.r, c.g, c.b].map(|v| f64::from(v) / 255.0);
                e.child(
                    "defaultappearance",
                    &format!("{r:.4} {g:.4} {b:.4} rg /{face} {font_size:.2} Tf"),
                );
            }
            AnnotationKind::Ink { strokes, width } => {
                e.attribute("width", &format!("{width:.3}"));
                let gestures: String = strokes
                    .iter()
                    .map(|s| format!("<gesture>{}</gesture>", joined(&page_points(s), ";")))
                    .collect();
                let _ = write!(e.children, "<inklist>{gestures}</inklist>");
            }
            AnnotationKind::Square { width, fill } | AnnotationKind::Circle { width, fill } => {
                e.attribute("width", &format!("{width:.3}"));
                if let Some(fill) = fill {
                    e.attribute("interior-color", &hex(*fill));
                }
            }
            AnnotationKind::Line {
                start,
                end,
                width,
                start_ending,
                end_ending,
            } => {
                e.attribute("width", &format!("{width:.3}"));
                e.attribute("start", &joined(&page_points(&[*start]), ""));
                e.attribute("end", &joined(&page_points(&[*end]), ""));
                e.attribute("head", start_ending.pdf_name());
                e.attribute("tail", end_ending.pdf_name());
            }
            AnnotationKind::Polygon { points, width, .. }
            | AnnotationKind::PolyLine { points, width } => {
                e.attribute("width", &format!("{width:.3}"));
                if let AnnotationKind::Polygon {
                    fill: Some(fill), ..
                } = &a.kind
                {
                    e.attribute("interior-color", &hex(*fill));
                }
                e.child("vertices", &joined(&page_points(points), ";"));
            }
            AnnotationKind::Other { .. } => {}
        }
        if !a.contents.is_empty() {
            e.child("contents", &xml_text(&a.contents));
        }
        Some(e)
    }

    /// Adds the annotations of an XFDF file as one change.
    pub(super) fn import_xfdf(
        &mut self,
        xfdf: &str,
    ) -> Result<(Vec<String>, ObjectPatch), EngineError> {
        if xfdf.len() > MAX_XFDF_BYTES {
            return Err(invalid("the comments file is too large"));
        }
        let mut items = parse(xfdf)?;
        // A reply can be listed before the comment it belongs to.
        items.sort_by_key(|item| item.attributes.contains_key("inreplyto"));
        self.all_or_nothing(|state, done| {
            // Object of every annotation by page and name: the existing ones, then the new ones.
            let mut names: HashMap<(PageIndex, String), String> = HashMap::new();
            for page in 0..state.pages.len() as PageIndex {
                for a in state.annotations(page) {
                    names.insert((page, state.unique_name(&a.id)), a.id);
                }
            }
            let mut waiting = items;
            // Replies to replies need another round; stop when a round adds nothing.
            loop {
                let before = waiting.len();
                let mut next = Vec::new();
                for item in waiting {
                    match state.import(&item, &names) {
                        Imported::Added(page, id, patch) => {
                            if let Some(name) = item.attributes.get("name") {
                                names.insert((page, name.clone()), id.clone());
                            }
                            done.push((vec![id], patch));
                        }
                        Imported::Waiting => next.push(item),
                        Imported::Skipped => {}
                    }
                }
                if next.is_empty() || next.len() == before {
                    return Ok(());
                }
                waiting = next;
            }
        })
    }

    fn import(&mut self, item: &Item, names: &HashMap<(PageIndex, String), String>) -> Imported {
        let page = item.attributes.get("page").and_then(|p| p.parse().ok());
        let Some((page, geometry)) = page.and_then(|p| Some((p, self.geometry(p)?))) else {
            return Imported::Skipped;
        };
        if let Some(name) = item.attributes.get("name")
            && names.contains_key(&(page, name.clone()))
        {
            return Imported::Skipped;
        }
        let Some(mut new) = item.annotation(geometry) else {
            return Imported::Skipped;
        };
        if let Some(parent) = item.attributes.get("inreplyto") {
            match names.get(&(page, parent.clone())) {
                Some(id) => new.reply_to = Some(id.clone()),
                None => return Imported::Waiting,
            }
        }
        // One damaged entry doesn't stop the rest.
        let (id, mut objects) = match self.add(page, &new, None) {
            Ok(added) => added,
            Err(err) => {
                tracing::debug!(%err, "skipped an XFDF annotation");
                return Imported::Skipped;
            }
        };
        if let Some((_, Object::Dictionary(dict))) = objects.first_mut() {
            for (attribute, key) in [
                ("name", "NM"),
                ("date", "M"),
                ("creationdate", "CreationDate"),
            ] {
                if let Some(value) = item.attributes.get(attribute).filter(|v| !v.is_empty()) {
                    dict.set(key, text_string(value));
                }
            }
        }
        let patch = self.swap(ObjectPatch::new(objects));
        Imported::Added(page, super::read::format_id(id), patch)
    }
}

enum Imported {
    Added(PageIndex, String, ObjectPatch),
    /// A reply whose parent isn't there yet.
    Waiting,
    Skipped,
}

/// An annotation element: its attributes and the text of its children.
#[derive(Default)]
struct Item {
    element: String,
    attributes: HashMap<String, String>,
    contents: String,
    /// Points of /gesture and /vertices children.
    paths: Vec<String>,
    default_look: String,
}

fn numbers(text: &str) -> Vec<f64> {
    text.split([',', ';', ' ', '\n', '\t', '\r'])
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(f64::NAN))
        .collect()
}

fn pairs(text: &str) -> Vec<PagePoint> {
    numbers(text)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (p[0], p[1]))
        .collect()
}

impl Item {
    fn number(&self, name: &str) -> Option<f32> {
        self.attributes
            .get(name)?
            .parse()
            .ok()
            .filter(|v: &f32| v.is_finite())
    }

    fn color(&self, name: &str) -> Option<Color> {
        parse_hex(self.attributes.get(name)?)
    }

    fn annotation(&self, geometry: PageGeometry) -> Option<NewAnnotation> {
        let shown = |points: Vec<PagePoint>| -> Option<Vec<Point>> {
            points.into_iter().map(|p| geometry.to_display(p)).collect()
        };
        let path = |i: usize| shown(pairs(self.paths.get(i)?));
        let rect: Option<Rect> = self
            .attributes
            .get("rect")
            .and_then(|r| geometry.bounds(pairs(r).get(..2)?));
        let width = self.number("width").unwrap_or(1.0).clamp(0.0, 100.0);
        let fill = self.color("interior-color");
        let markup = |style| -> Option<AnnotationKind> {
            let rects: Vec<Rect> = self
                .attributes
                .get("coords")
                .map(|c| pairs(c))
                .unwrap_or_default()
                .as_chunks::<4>()
                .0
                .iter()
                .filter_map(|quad| geometry.bounds(quad))
                .collect();
            let rects = if rects.is_empty() { vec![rect?] } else { rects };
            Some(AnnotationKind::Markup { style, rects })
        };
        let mut color = self.color("color");
        let kind = match self.element.as_str() {
            "highlight" => markup(MarkupStyle::Highlight)?,
            "underline" => markup(MarkupStyle::Underline)?,
            "strikeout" => markup(MarkupStyle::StrikeOut)?,
            "squiggly" => markup(MarkupStyle::Squiggly)?,
            "text" => AnnotationKind::Note {
                icon: self
                    .attributes
                    .get("icon")
                    .cloned()
                    .unwrap_or_else(|| "Comment".into()),
            },
            "freetext" => {
                let look = super::read::parse_default_look(&self.default_look);
                let fill = color.replace(look.color);
                AnnotationKind::FreeText {
                    font: look.font,
                    font_size: look.size,
                    align: match self.attributes.get("justification").map(String::as_str) {
                        Some("centered" | "center") => TextAlign::Center,
                        Some("right") => TextAlign::Right,
                        _ => TextAlign::Left,
                    },
                    width: self.number("width").unwrap_or(0.0).clamp(0.0, 100.0),
                    fill,
                }
            }
            "ink" => AnnotationKind::Ink {
                strokes: (0..self.paths.len()).filter_map(path).collect(),
                width,
            },
            "square" => AnnotationKind::Square { width, fill },
            "circle" => AnnotationKind::Circle { width, fill },
            "line" => {
                let end = |name| shown(pairs(self.attributes.get(name)?))?.first().copied();
                let ending = |name| {
                    self.attributes
                        .get(name)
                        .map_or(LineEnding::None, |v| LineEnding::from_pdf_name(v))
                };
                AnnotationKind::Line {
                    start: end("start")?,
                    end: end("end")?,
                    width,
                    start_ending: ending("head"),
                    end_ending: ending("tail"),
                }
            }
            "polygon" => AnnotationKind::Polygon {
                points: path(0)?,
                width,
                fill,
            },
            "polyline" => AnnotationKind::PolyLine {
                points: path(0)?,
                width,
            },
            "stamp" => AnnotationKind::Stamp {
                name: self.attributes.get("icon")?.clone(),
            },
            _ => return None,
        };
        Some(NewAnnotation {
            kind,
            rect,
            color: color.unwrap_or(Color { r: 0, g: 0, b: 0 }),
            opacity: self.number("opacity").unwrap_or(1.0).clamp(0.0, 1.0),
            contents: self.contents.clone(),
            author: self.attributes.get("title").cloned(),
            reply_to: None,
            state: self
                .attributes
                .get("state")
                .filter(|_| self.attributes.contains_key("inreplyto"))
                .cloned(),
        })
    }
}

fn read_attributes(element: &BytesStart<'_>) -> HashMap<String, String> {
    element
        .attributes()
        .flatten()
        .filter_map(|a| {
            let value = quick_xml::escape::unescape(&a.value).ok()?.into_owned();
            Some((a.key.local_name().as_ref().to_string(), value))
        })
        .collect()
}

/// The annotation elements of an XFDF file.
fn parse(xfdf: &str) -> Result<Vec<Item>, EngineError> {
    let broken = |e: &dyn std::fmt::Display| {
        EngineError::InvalidRequest(format!("this isn't a readable XFDF file: {e}"))
    };
    let mut reader = Reader::from_str(xfdf.trim_start_matches('\u{feff}'));
    let mut items = Vec::new();
    let mut is_xfdf = false;
    // The names of the open elements, and the annotation being read with its depth.
    let mut open: Vec<String> = Vec::new();
    let mut current: Option<Item> = None;
    let mut text = String::new();
    loop {
        let event = reader.read_event().map_err(|e| broken(&e))?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.local_name().as_ref().to_string();
                is_xfdf |= open.is_empty() && name == "xfdf";
                let is_annotation = open.last().is_some_and(|parent| parent == "annots");
                if is_annotation {
                    current = Some(Item {
                        element: name.clone(),
                        attributes: read_attributes(e),
                        ..Item::default()
                    });
                }
                if matches!(
                    name.as_str(),
                    "contents" | "contents-richtext" | "gesture" | "vertices" | "defaultappearance"
                ) {
                    text.clear();
                }
                if matches!(event, Event::Empty(_)) {
                    if is_annotation {
                        items.extend(current.take());
                    }
                } else {
                    open.push(name);
                }
            }
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::CData(t) => text.push_str(&t.xml10_content()),
            Event::GeneralRef(r) => {
                text.push_str(&entity(&r));
            }
            Event::End(_) => {
                let name = open.pop().unwrap_or_default();
                if let Some(item) = &mut current {
                    let value = std::mem::take(&mut text);
                    match name.as_str() {
                        "contents" => item.contents = value,
                        // Plain text wins when both are there.
                        "contents-richtext" if item.contents.is_empty() => {
                            item.contents = value.trim().to_string();
                        }
                        "gesture" | "vertices" => item.paths.push(value),
                        "defaultappearance" => item.default_look = value,
                        // Text inside formatted text belongs to the element around it.
                        _ => text = value,
                    }
                }
                if open.last().is_some_and(|parent| parent == "annots") {
                    items.extend(current.take());
                }
                if items.len() > MAX_IMPORTED {
                    return Err(invalid("the file has too many comments"));
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if is_xfdf {
        Ok(items)
    } else {
        Err(broken(&"there is no xfdf element"))
    }
}
