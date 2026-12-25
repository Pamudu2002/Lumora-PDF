//! Turns an annotation's kind, color and text into its dictionary entries and appearance.

use std::fmt::Write;

use lopdf::{Dictionary, Object, dictionary};

use super::appearance::{self, Appearance, Quad, form, graphics_state, numbers, real};
use super::geometry::{MAX_COORD, PageGeometry, PagePoint};
use super::metrics::{Face, encode};
use crate::annotation::{AnnotationKind, Color, LineEnding, MarkupStyle, Point, TextAlign};
use crate::content::Rect;
use crate::error::EngineError;

/// Lines one markup may cover.
const MAX_RECTS: usize = 5_000;
/// Points one drawing or shape may have.
const MAX_POINTS: usize = 100_000;
/// Thickest line, in points.
const MAX_WIDTH: f32 = 100.0;
/// Text sizes accepted for text boxes.
const FONT_SIZES: std::ops::RangeInclusive<f32> = 2.0..=400.0;
/// Space between a text box's border and its text.
pub(super) const TEXT_PADDING: f64 = 3.0;
/// Line height per unit of text size.
pub(super) const LINE_HEIGHT: f64 = 1.2;
/// Control point distance that makes four Bézier curves a circle.
const ARC: f64 = 0.552_284_75;

/// What to draw.
pub(super) struct Subject<'a> {
    pub kind: &'a AnnotationKind,
    pub rect: Option<Rect>,
    /// None draws no outline (other programs make such shapes).
    pub color: Option<Color>,
    pub opacity: f32,
    pub contents: &'a str,
}

/// A drawn annotation.
pub(super) struct Drawing {
    /// Entries for the annotation's dictionary, other than /AP and the common ones.
    pub entries: Vec<(&'static str, Object)>,
    pub look: Appearance,
}

/// Dictionary entries that describe a look which a new drawing replaces.
pub(super) const STALE: [&str; 6] = ["RD", "BE", "Border", "RC", "DS", "LE"];

fn invalid(what: &str) -> EngineError {
    EngineError::InvalidRequest(what.into())
}

/// A color's channels from 0 to 1.
pub(super) fn channels(color: Color) -> [f64; 3] {
    [color.r, color.g, color.b].map(|c| f64::from(c) / 255.0)
}

pub(super) fn color_array(color: Color) -> Object {
    numbers(channels(color))
}

/// Sets a color with `operator` ("rg" fills, "RG" strokes).
pub(super) fn paint(ops: &mut String, color: Color, operator: &str) {
    let [r, g, b] = channels(color);
    // Writing to a String can't fail.
    let _ = writeln!(ops, "{r:.4} {g:.4} {b:.4} {operator}");
}

fn at(ops: &mut String, p: PagePoint, operator: &str) {
    let _ = writeln!(ops, "{:.3} {:.3} {operator}", p.0, p.1);
}

fn curve(ops: &mut String, a: PagePoint, b: PagePoint, to: PagePoint) {
    let _ = write!(ops, "{:.3} {:.3} {:.3} {:.3} ", a.0, a.1, b.0, b.1);
    at(ops, to, "c");
}

fn check_width(width: f32) -> Result<f32, EngineError> {
    if (0.0..=MAX_WIDTH).contains(&width) {
        Ok(width)
    } else {
        Err(invalid("line width is outside 0..=100"))
    }
}

/// The smallest box around some points, grown by `pad`.
#[derive(Clone, Copy)]
struct Bounds([f64; 4]);

impl Bounds {
    fn new() -> Self {
        Self([f64::MAX, f64::MAX, f64::MIN, f64::MIN])
    }

    fn add(&mut self, p: PagePoint) {
        let b = &mut self.0;
        *b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)];
    }

    fn grown(self, pad: f64) -> [f64; 4] {
        let b = self.0;
        [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]
    }
}

fn border_style(width: f64) -> Object {
    dictionary! { "Type" => "Border", "W" => real(width), "S" => "S" }.into()
}

/// The rectangle a kind is placed with, checked.
fn placed(rect: Option<Rect>) -> Result<Rect, EngineError> {
    let rect = rect.ok_or_else(|| invalid("this annotation needs a rectangle"))?;
    let edges = [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
    if rect.width > 0.0
        && rect.height > 0.0
        && edges
            .iter()
            .all(|v| v.is_finite() && f64::from(v.abs()) <= MAX_COORD)
    {
        Ok(rect)
    } else {
        Err(invalid("the rectangle is empty or out of range"))
    }
}

fn to_page(geometry: PageGeometry, points: &[Point]) -> Result<Vec<PagePoint>, EngineError> {
    points
        .iter()
        .map(|p| {
            let usable = |v: f32| v.is_finite() && f64::from(v.abs()) <= MAX_COORD;
            if usable(p.x) && usable(p.y) {
                Ok(geometry.to_page(p.x, p.y))
            } else {
                Err(invalid("a point is out of range"))
            }
        })
        .collect()
}

fn flat(points: &[PagePoint]) -> Object {
    numbers(points.iter().flat_map(|p| [p.0, p.1]))
}

/// The /QuadPoints corners of marked areas.
pub(super) fn quads(geometry: PageGeometry, rects: &[Rect]) -> Result<Vec<Quad>, EngineError> {
    if rects.is_empty() || rects.len() > MAX_RECTS {
        return Err(invalid("markup needs between 1 and 5000 areas"));
    }
    rects
        .iter()
        .map(|r| {
            let r = placed(Some(*r))?;
            let (x1, y1) = (r.x + r.width, r.y + r.height);
            Ok([
                geometry.to_page(r.x, r.y),
                geometry.to_page(x1, r.y),
                geometry.to_page(r.x, y1),
                geometry.to_page(x1, y1),
            ])
        })
        .collect()
}

/// Draws text markup over quads.
pub(super) fn markup(style: MarkupStyle, quads: &[Quad], color: Color, opacity: f32) -> Drawing {
    Drawing {
        entries: vec![(
            "QuadPoints",
            numbers(quads.iter().flatten().flat_map(|p| [p.0, p.1])),
        )],
        look: appearance::markup(style, quads, color, opacity),
    }
}

/// Draws any kind but stamps, which are made of several objects (see `stamp`).
pub(super) fn draw(geometry: PageGeometry, subject: &Subject<'_>) -> Result<Drawing, EngineError> {
    let Subject {
        kind,
        rect,
        color,
        opacity,
        contents,
    } = *subject;
    match kind {
        AnnotationKind::Markup { style, rects } => Ok(markup(
            *style,
            &quads(geometry, rects)?,
            color.unwrap_or(Color { r: 0, g: 0, b: 0 }),
            opacity,
        )),
        AnnotationKind::Note { icon } => Ok(note(geometry, placed(rect)?, icon, color, opacity)),
        AnnotationKind::FreeText {
            font,
            font_size,
            align,
            width,
            fill,
        } => {
            if !FONT_SIZES.contains(font_size) {
                return Err(invalid("text size is outside 2..=400"));
            }
            let style = TextStyle {
                face: (*font).into(),
                size: geometry.length(*font_size),
                align: *align,
                border: geometry.length(check_width(*width)?),
                fill: *fill,
                color: color.unwrap_or(Color { r: 0, g: 0, b: 0 }),
            };
            Ok(text_box(geometry, placed(rect)?, &style, opacity, contents))
        }
        AnnotationKind::Ink { strokes, width } => {
            let total: usize = strokes.iter().map(Vec::len).sum();
            if total == 0 || total > MAX_POINTS {
                return Err(invalid("a drawing needs between 1 and 100000 points"));
            }
            let strokes = strokes
                .iter()
                .filter(|s| !s.is_empty())
                .map(|s| to_page(geometry, s))
                .collect::<Result<Vec<_>, _>>()?;
            let width = geometry.length(check_width(*width)?);
            Ok(ink(&strokes, width, color, opacity))
        }
        AnnotationKind::Square { width, fill } | AnnotationKind::Circle { width, fill } => {
            let rect = geometry.rect_to_page(&placed(rect)?);
            let width = geometry.length(check_width(*width)?);
            let round = matches!(kind, AnnotationKind::Circle { .. });
            Ok(boxed(
                round,
                rect,
                width,
                Paints { color, fill: *fill },
                opacity,
            ))
        }
        AnnotationKind::Line {
            start,
            end,
            width,
            start_ending,
            end_ending,
        } => {
            let ends = to_page(geometry, &[*start, *end])?;
            let width = geometry.length(check_width(*width)?);
            Ok(line(
                [ends[0], ends[1]],
                [*start_ending, *end_ending],
                width,
                color,
                opacity,
            ))
        }
        AnnotationKind::Polygon {
            points,
            width,
            fill,
        } => {
            let paints = Paints { color, fill: *fill };
            path(geometry, points, true, *width, paints, opacity)
        }
        AnnotationKind::PolyLine { points, width } => {
            let paints = Paints { color, fill: None };
            path(geometry, points, false, *width, paints, opacity)
        }
        AnnotationKind::Stamp { .. } => Err(EngineError::Internal("stamps are drawn apart".into())),
        AnnotationKind::Other { .. } => Err(EngineError::NotEditable(
            "Lumora can't change this kind of annotation".into(),
        )),
    }
}

/// Outline and fill colors of a shape.
#[derive(Clone, Copy)]
struct Paints {
    color: Option<Color>,
    fill: Option<Color>,
}

impl Paints {
    /// Sets the colors and returns the operator that paints a path with them.
    fn begin(self, ops: &mut String, width: f64) -> &'static str {
        let outline = self.color.filter(|_| width > 0.0);
        if let Some(color) = outline {
            paint(ops, color, "RG");
            let _ = writeln!(ops, "{width:.3} w 1 j 1 J");
        }
        if let Some(fill) = self.fill {
            paint(ops, fill, "rg");
        }
        match (outline, self.fill) {
            (Some(_), Some(_)) => "B",
            (Some(_), None) => "S",
            (None, Some(_)) => "f",
            (None, None) => "n",
        }
    }

    /// The /IC entry; an empty array removes a fill.
    fn interior(self) -> (&'static str, Object) {
        (
            "IC",
            self.fill.map_or(Object::Array(Vec::new()), color_array),
        )
    }
}

fn boxed(round: bool, rect: [f64; 4], width: f64, paints: Paints, opacity: f32) -> Drawing {
    let mut ops = String::from("/G0 gs\n");
    let finish = paints.begin(&mut ops, width);
    // The border is drawn inside the rectangle.
    let inset = (width / 2.0)
        .min((rect[2] - rect[0]) / 2.0)
        .min((rect[3] - rect[1]) / 2.0);
    let [x0, y0, x1, y1] = [
        rect[0] + inset,
        rect[1] + inset,
        rect[2] - inset,
        rect[3] - inset,
    ];
    if round {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        ellipse(&mut ops, (cx, cy), (x1 - x0) / 2.0, (y1 - y0) / 2.0);
    } else {
        let _ = writeln!(ops, "{x0:.3} {y0:.3} {:.3} {:.3} re", x1 - x0, y1 - y0);
    }
    ops.push_str(finish);
    Drawing {
        entries: vec![("BS", border_style(width)), paints.interior()],
        look: Appearance {
            stream: form(rect, None, graphics_state(opacity, "Normal"), ops),
            rect,
        },
    }
}

pub(super) fn ellipse(ops: &mut String, (cx, cy): PagePoint, rx: f64, ry: f64) {
    let (kx, ky) = (rx * ARC, ry * ARC);
    at(ops, (cx + rx, cy), "m");
    curve(ops, (cx + rx, cy + ky), (cx + kx, cy + ry), (cx, cy + ry));
    curve(ops, (cx - kx, cy + ry), (cx - rx, cy + ky), (cx - rx, cy));
    curve(ops, (cx - rx, cy - ky), (cx - kx, cy - ry), (cx, cy - ry));
    curve(ops, (cx + kx, cy - ry), (cx + rx, cy - ky), (cx + rx, cy));
    ops.push_str("h\n");
}

/// Strokes as smooth curves through their points (Catmull-Rom splines).
fn ink(strokes: &[Vec<PagePoint>], width: f64, color: Option<Color>, opacity: f32) -> Drawing {
    let mut ops = String::from("/G0 gs\n");
    let finish = Paints { color, fill: None }.begin(&mut ops, width);
    let mut bounds = Bounds::new();
    for stroke in strokes {
        let point = |i: usize| stroke[i.min(stroke.len() - 1)];
        at(&mut ops, point(0), "m");
        bounds.add(point(0));
        if stroke.len() == 1 {
            // A dot: round caps draw it.
            at(&mut ops, point(0), "l");
        }
        for i in 1..stroke.len() {
            let (before, from) = (point(i.saturating_sub(2)), point(i - 1));
            let (to, after) = (point(i), point(i + 1));
            let a = (
                from.0 + (to.0 - before.0) / 6.0,
                from.1 + (to.1 - before.1) / 6.0,
            );
            let b = (
                to.0 - (after.0 - from.0) / 6.0,
                to.1 - (after.1 - from.1) / 6.0,
            );
            curve(&mut ops, a, b, to);
            // Curves stay inside the hull of their control points.
            for p in [a, b, to] {
                bounds.add(p);
            }
        }
        let _ = writeln!(ops, "{finish}");
    }
    let rect = bounds.grown(width / 2.0 + 1.0);
    Drawing {
        entries: vec![
            (
                "InkList",
                Object::Array(strokes.iter().map(|s| flat(s)).collect()),
            ),
            ("BS", border_style(width)),
        ],
        look: Appearance {
            stream: form(rect, None, graphics_state(opacity, "Normal"), ops),
            rect,
        },
    }
}

fn path(
    geometry: PageGeometry,
    points: &[Point],
    closed: bool,
    width: f32,
    paints: Paints,
    opacity: f32,
) -> Result<Drawing, EngineError> {
    let fewest = if closed { 3 } else { 2 };
    if !(fewest..=MAX_POINTS).contains(&points.len()) {
        return Err(invalid("a shape has too few or too many corners"));
    }
    let points = to_page(geometry, points)?;
    let width = geometry.length(check_width(width)?);
    let mut ops = String::from("/G0 gs\n");
    let finish = paints.begin(&mut ops, width);
    let mut bounds = Bounds::new();
    for (i, p) in points.iter().enumerate() {
        at(&mut ops, *p, if i == 0 { "m" } else { "l" });
        bounds.add(*p);
    }
    if closed {
        ops.push_str("h\n");
    }
    ops.push_str(finish);
    let rect = bounds.grown(width / 2.0 + 1.0);
    let mut entries = vec![("Vertices", flat(&points)), ("BS", border_style(width))];
    if closed {
        entries.push(paints.interior());
    }
    Ok(Drawing {
        entries,
        look: Appearance {
            stream: form(rect, None, graphics_state(opacity, "Normal"), ops),
            rect,
        },
    })
}

fn line(
    [start, end]: [PagePoint; 2],
    endings: [LineEnding; 2],
    width: f64,
    color: Option<Color>,
    opacity: f32,
) -> Drawing {
    let mut ops = String::from("/G0 gs\n");
    let finish = Paints { color, fill: color }.begin(&mut ops, width);
    let size = (width * 4.0).max(8.0);
    let length = (end.0 - start.0).hypot(end.1 - start.1);
    // The direction of the line; one with no length points right.
    let (ux, uy) = if length > 0.0 {
        ((end.0 - start.0) / length, (end.1 - start.1) / length)
    } else {
        (1.0, 0.0)
    };
    // Filled arrowheads end in a point, so the line stops short of the tip.
    let trim = |ending| {
        if ending == LineEnding::ClosedArrow {
            (size / 2.0).min(length / 2.0)
        } else {
            0.0
        }
    };
    let (a, b) = (trim(endings[0]), trim(endings[1]));
    at(&mut ops, (start.0 + ux * a, start.1 + uy * a), "m");
    at(&mut ops, (end.0 - ux * b, end.1 - uy * b), "l");
    ops.push_str("S\n");
    if finish != "n" {
        line_ending(&mut ops, endings[0], start, (-ux, -uy), size);
        line_ending(&mut ops, endings[1], end, (ux, uy), size);
    }
    let mut bounds = Bounds::new();
    bounds.add(start);
    bounds.add(end);
    let plain = endings == [LineEnding::None; 2];
    let rect = bounds.grown(width / 2.0 + 1.0 + if plain { 0.0 } else { size });
    Drawing {
        entries: vec![
            ("L", flat(&[start, end])),
            ("BS", border_style(width)),
            (
                "LE",
                endings
                    .iter()
                    .map(|e| Object::from(e.pdf_name()))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            ("IC", color.map_or(Object::Array(Vec::new()), color_array)),
        ],
        look: Appearance {
            stream: form(rect, None, graphics_state(opacity, "Normal"), ops),
            rect,
        },
    }
}

/// Draws an ending at `tip`; `out` points away from the line.
fn line_ending(ops: &mut String, ending: LineEnding, tip: PagePoint, out: PagePoint, size: f64) {
    // `along` points outwards and `side` across the line.
    let point = |along: f64, side: f64| {
        (
            tip.0 + out.0 * along - out.1 * side,
            tip.1 + out.1 * along + out.0 * side,
        )
    };
    let half = size / 2.0;
    let (corners, finish): (Vec<PagePoint>, &str) = match ending {
        LineEnding::None => return,
        LineEnding::Circle => {
            ellipse(ops, tip, half, half);
            ops.push_str("B\n");
            return;
        }
        LineEnding::Square => (
            vec![
                point(half, half),
                point(half, -half),
                point(-half, -half),
                point(-half, half),
            ],
            "b",
        ),
        LineEnding::Diamond => (
            vec![
                point(half, 0.0),
                point(0.0, half),
                point(-half, 0.0),
                point(0.0, -half),
            ],
            "b",
        ),
        LineEnding::OpenArrow | LineEnding::ClosedArrow => (
            vec![point(-size, half), point(0.0, 0.0), point(-size, -half)],
            if ending == LineEnding::OpenArrow {
                "S"
            } else {
                "b"
            },
        ),
        LineEnding::ReverseOpenArrow | LineEnding::ReverseClosedArrow => (
            vec![point(size, half), point(0.0, 0.0), point(size, -half)],
            if ending == LineEnding::ReverseOpenArrow {
                "S"
            } else {
                "b"
            },
        ),
        LineEnding::Butt => (vec![point(0.0, half), point(0.0, -half)], "S"),
        LineEnding::Slash => (
            vec![point(half * 0.5, half), point(-half * 0.5, -half)],
            "S",
        ),
    };
    for (i, p) in corners.iter().enumerate() {
        at(ops, *p, if i == 0 { "m" } else { "l" });
    }
    let _ = writeln!(ops, "{finish}");
}

/// A sticky note: a colored square with a sheet of paper on it.
fn note(
    geometry: PageGeometry,
    rect: Rect,
    icon: &str,
    color: Option<Color>,
    opacity: f32,
) -> Drawing {
    let color = color.unwrap_or(Color {
        r: 255,
        g: 215,
        b: 122,
    });
    let dark = {
        let shade = |c: u8| (f32::from(c) * 0.42) as u8;
        Color {
            r: shade(color.r),
            g: shade(color.g),
            b: shade(color.b),
        }
    };
    let (w, h) = (geometry.length(rect.width), geometry.length(rect.height));
    let mut ops = String::from("/G0 gs\n");
    // Drawn on a 24 × 24 grid.
    let _ = writeln!(ops, "q {:.4} 0 0 {:.4} 0 0 cm", w / 24.0, h / 24.0);
    paint(&mut ops, color, "rg");
    paint(&mut ops, dark, "RG");
    ops.push_str("1 w 1 j 1 J\n");
    rounded(&mut ops, [0.75, 0.75, 23.25, 23.25], 3.0);
    ops.push_str("B\n1.5 w\n6 18 m 18 18 l 18 10 l 14 6 l 6 6 l s\n14 6 m 14 10 l 18 10 l S\nQ");
    drawn_upright(
        geometry,
        rect,
        graphics_state(opacity, "Normal"),
        ops,
        vec![("Name", Object::Name(icon.as_bytes().to_vec()))],
    )
}

/// A rectangle with round corners.
pub(super) fn rounded(ops: &mut String, [x0, y0, x1, y1]: [f64; 4], r: f64) {
    let k = r * (1.0 - ARC);
    at(ops, (x0 + r, y0), "m");
    at(ops, (x1 - r, y0), "l");
    curve(ops, (x1 - k, y0), (x1, y0 + k), (x1, y0 + r));
    at(ops, (x1, y1 - r), "l");
    curve(ops, (x1, y1 - k), (x1 - k, y1), (x1 - r, y1));
    at(ops, (x0 + r, y1), "l");
    curve(ops, (x0 + k, y1), (x0, y1 - k), (x0, y1 - r));
    at(ops, (x0, y0 + r), "l");
    curve(ops, (x0, y0 + k), (x0 + k, y0), (x0 + r, y0));
    ops.push_str("h\n");
}

/// A drawing made in a box of the rectangle's size, turned so the reader sees it upright.
fn drawn_upright(
    geometry: PageGeometry,
    rect: Rect,
    resources: Dictionary,
    ops: String,
    entries: Vec<(&'static str, Object)>,
) -> Drawing {
    let bbox = [
        0.0,
        0.0,
        geometry.length(rect.width),
        geometry.length(rect.height),
    ];
    Drawing {
        entries,
        look: Appearance {
            stream: form(bbox, Some(geometry.upright()), resources, ops),
            rect: geometry.rect_to_page(&rect),
        },
    }
}

/// The font resource for a face.
pub(super) fn font(face: Face) -> Dictionary {
    dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => face.base_font(),
        "Encoding" => "WinAnsiEncoding",
    }
}

/// Shows encoded text at a position (inside BT … ET).
pub(super) fn show_text(ops: &mut String, x: f64, y: f64, text: &[u8]) {
    let _ = write!(ops, "1 0 0 1 {x:.3} {y:.3} Tm <");
    for byte in text {
        let _ = write!(ops, "{byte:02X}");
    }
    ops.push_str("> Tj\n");
}

struct TextStyle {
    face: Face,
    size: f64,
    align: TextAlign,
    border: f64,
    fill: Option<Color>,
    color: Color,
}

/// Breaks encoded text into lines no wider than `width` (in units of the text size), at spaces
/// where possible.
pub(super) fn wrap(face: Face, text: &[u8], width: f64) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    let mut used = 0.0;
    for word in text.split_inclusive(|b| *b == b' ') {
        let visible = word.strip_suffix(b" ").unwrap_or(word);
        // A little slack, so text that exactly fits isn't broken by rounding.
        let fits = |used: f64, part: &[u8]| used + face.width(part) <= width + 0.01;
        if !fits(used, visible) && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
            used = 0.0;
        }
        if fits(used, visible) {
            line.extend_from_slice(word);
            used += face.width(word);
            continue;
        }
        // Longer than a whole line: break inside the word.
        for byte in word {
            let one = std::slice::from_ref(byte);
            if !fits(used, one) && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            line.push(*byte);
            used += face.width(one);
        }
    }
    lines.push(line);
    lines
}

fn text_box(
    geometry: PageGeometry,
    rect: Rect,
    style: &TextStyle,
    opacity: f32,
    contents: &str,
) -> Drawing {
    let (w, h) = (geometry.length(rect.width), geometry.length(rect.height));
    let TextStyle {
        face,
        size,
        align,
        border,
        fill,
        color,
    } = *style;
    let mut ops = String::from("/G0 gs\n");
    let paints = Paints {
        color: Some(color),
        fill,
    };
    let finish = paints.begin(&mut ops, border);
    if finish != "n" {
        let _ = writeln!(
            ops,
            "{:.3} {:.3} {:.3} {:.3} re {finish}",
            border / 2.0,
            border / 2.0,
            (w - border).max(0.0),
            (h - border).max(0.0)
        );
    }
    let pad = border + TEXT_PADDING;
    let inner = (w - pad * 2.0).max(size);
    let _ = writeln!(
        ops,
        "q {border:.3} {border:.3} {:.3} {:.3} re W n",
        (w - border * 2.0).max(0.0),
        (h - border * 2.0).max(0.0)
    );
    paint(&mut ops, color, "rg");
    let _ = writeln!(ops, "BT /{} {size:.3} Tf", face.resource_name());
    let line_height = size * LINE_HEIGHT;
    let mut top = h - pad;
    'text: for paragraph in contents.split('\n') {
        for line in wrap(face, &encode(paragraph), inner / size) {
            // Lines below the box would be clipped anyway.
            if top < 0.0 {
                break 'text;
            }
            let shown = line.trim_ascii_end();
            let free = inner - face.width(shown) * size;
            let x = pad
                + match align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => free / 2.0,
                    TextAlign::Right => free,
                };
            show_text(&mut ops, x, top - face.baseline() * size, shown);
            top -= line_height;
        }
    }
    ops.push_str("ET Q");

    let mut resources = graphics_state(opacity, "Normal");
    resources.set("Font", dictionary! { face.resource_name() => font(face) });
    let [r, g, b] = channels(color);
    let default_look = format!(
        "{r:.4} {g:.4} {b:.4} rg /{} {size:.2} Tf",
        face.resource_name()
    );
    let quadding = match align {
        TextAlign::Left => 0,
        TextAlign::Center => 1,
        TextAlign::Right => 2,
    };
    drawn_upright(
        geometry,
        rect,
        resources,
        ops,
        vec![
            ("DA", Object::string_literal(default_look)),
            ("Q", quadding.into()),
            ("BS", border_style(border)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: f64) -> Vec<String> {
        wrap(Face::Courier, text.as_bytes(), width * 0.6)
            .into_iter()
            .map(|l| String::from_utf8(l).unwrap())
            .collect()
    }

    #[test]
    fn wraps_at_spaces_and_inside_long_words() {
        assert_eq!(lines("one two three", 7.0), ["one two ", "three"]);
        assert_eq!(lines("abcdefghij", 4.0), ["abcd", "efgh", "ij"]);
        assert_eq!(lines("a abcdefgh", 4.0), ["a ", "abcd", "efgh"]);
        assert_eq!(lines("", 4.0), [""]);
    }
}
