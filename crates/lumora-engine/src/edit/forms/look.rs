//! How fields look: reading their style and drawing them.

use std::fmt::Write;

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};

use super::tree::{Kind, inherited};
use crate::annotation::{Color, TextAlign, TextFont};
use crate::edit::appearance::{form, real};
use crate::edit::draw::{
    LINE_HEIGHT, channels, color_array, ellipse, font, paint, show_text, wrap,
};
use crate::edit::metrics::{Face, encode};
use crate::edit::read::parse_default_look;
use crate::edit::store::ObjectStore;
use crate::form::FieldStyle;

const RED: Color = Color { r: 255, g: 0, b: 0 };
/// The background of selected lines, as other programs draw it.
const SELECTED: Color = Color {
    r: 153,
    g: 193,
    b: 218,
};
/// Text sizes used when the field asks for one that fits.
const SMALLEST: f64 = 4.0;
const LARGEST: f64 = 144.0;
/// Size that text in tall fields starts from.
const USUAL: f64 = 12.0;

/// The resource name of the font for check marks.
const SYMBOLS: &str = "ZaDb";

/// The style of a field's widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub face: Face,
    /// 0 for a size that fits.
    pub size: f64,
    pub align: TextAlign,
    pub color: Color,
    pub border: Option<Color>,
    pub border_width: f64,
    pub dashed: bool,
    pub underlined: bool,
    pub fill: Option<Color>,
    /// Quarter turns of the text, counterclockwise.
    pub turns: u8,
    pub mark: Mark,
}

/// What a checkbox or radio button shows when it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Check,
    Cross,
    Dot,
    Square,
}

impl Mark {
    /// The mark a widget's /CA names: a character of the font for symbols.
    fn of(caption: Option<&str>, round: bool) -> Self {
        match caption {
            Some("4") => Self::Check,
            Some("8") => Self::Cross,
            Some("l") => Self::Dot,
            Some("n") => Self::Square,
            _ if round => Self::Dot,
            _ => Self::Check,
        }
    }

    fn caption(self) -> &'static str {
        match self {
            Self::Check => "4",
            Self::Cross => "8",
            Self::Dot => "l",
            Self::Square => "n",
        }
    }
}

/// The font name and size of a default appearance such as "/Helv 12 Tf 0 g".
fn font_of(appearance: &str) -> Option<(&str, f64)> {
    let mut before = ["", ""];
    let mut found = None;
    for token in appearance.split_whitespace() {
        if token == "Tf" {
            let size = before[1].parse().ok().filter(|s: &f64| s.is_finite());
            found = Some((before[0].trim_start_matches('/'), size.unwrap_or(0.0)));
        }
        before = [before[1], token];
    }
    found
}

/// The standard font closest to one of these names.
fn closest(names: &[&str]) -> Face {
    let name = names.join(" ").to_ascii_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    if has(&["cour", "mono", "consol"]) {
        Face::Courier
    } else if has(&["times", "tiro", "tibo", "serif", "georgia", "garamond"]) && !has(&["sans"]) {
        Face::Times
    } else if has(&["bold", "hebo", "black"]) {
        Face::HelveticaBold
    } else {
        Face::Helvetica
    }
}

impl Look {
    /// Reads the style of a widget. `form` is the document's form dictionary.
    pub(super) fn read(
        store: &impl ObjectStore,
        form: Option<&Dictionary>,
        chain: &[ObjectId],
        kind: Kind,
    ) -> Self {
        let widget = chain.last().and_then(|id| store.dict_at(*id));
        let own = inherited(store, chain, b"DA").and_then(|o| super::tree::string(store, o));
        let appearance = own.or_else(|| store.text(form?, b"DA")).unwrap_or_default();
        let (name, size) = font_of(&appearance).unwrap_or(("Helv", 0.0));
        let base = form
            .and_then(|form| store.entry_dict(form, b"DR"))
            .and_then(|resources| store.entry_dict(resources, b"Font"))
            .and_then(|fonts| store.entry_dict(fonts, name.as_bytes()))
            .and_then(|font| store.name(font, b"BaseFont"))
            .unwrap_or_default();
        let marks = widget.and_then(|w| store.entry_dict(w, b"MK"));
        let border = marks.and_then(|mk| store.color(mk, b"BC"));
        let style = widget.and_then(|w| store.entry_dict(w, b"BS"));
        let line = style.and_then(|s| store.name(s, b"S")).unwrap_or_default();
        let width = style
            .and_then(|s| store.number(s, b"W"))
            .or_else(|| {
                let border = store.array(widget?, b"Border");
                store.resolve(border.get(2)?).as_float_f64().ok()
            })
            .filter(|w| w.is_finite())
            .unwrap_or(1.0)
            .clamp(0.0, 100.0);
        let align = inherited(store, chain, b"Q")
            .or_else(|| Some(store.entry(form?, b"Q")))
            .and_then(|o| o.as_float_f64().ok())
            .unwrap_or(0.0) as i64;
        let turn = marks.and_then(|mk| store.number(mk, b"R")).unwrap_or(0.0) as i64;
        Self {
            face: closest(&[name, &base]),
            size: size.clamp(0.0, 400.0),
            align: match align {
                1 => TextAlign::Center,
                2 => TextAlign::Right,
                _ => TextAlign::Left,
            },
            color: parse_default_look(&appearance).color,
            border,
            border_width: width,
            dashed: line == "D",
            underlined: line == "U",
            fill: marks.and_then(|mk| store.color(mk, b"BG")),
            turns: turn.div_euclid(90).rem_euclid(4) as u8,
            mark: Mark::of(
                marks.and_then(|mk| store.text(mk, b"CA")).as_deref(),
                kind == Kind::Radio,
            ),
        }
    }

    /// A new field's look.
    pub(super) fn of_style(style: &FieldStyle, turns: u8, kind: Kind) -> Self {
        Self {
            face: style.font.into(),
            size: f64::from(style.font_size),
            align: style.align,
            color: style.color,
            border: style.border,
            border_width: 1.0,
            dashed: false,
            underlined: false,
            fill: style.fill,
            turns,
            mark: Mark::of(None, kind == Kind::Radio),
        }
    }

    /// The same border and turn with another style.
    pub(super) fn restyled(self, style: &FieldStyle, kind: Kind) -> Self {
        Self {
            border_width: if self.border_width > 0.0 {
                self.border_width
            } else {
                1.0
            },
            dashed: self.dashed,
            underlined: self.underlined,
            mark: self.mark,
            ..Self::of_style(style, self.turns, kind)
        }
    }

    pub(super) fn style(&self) -> FieldStyle {
        FieldStyle {
            font: match self.face {
                Face::Helvetica | Face::HelveticaBold => TextFont::Sans,
                Face::Times => TextFont::Serif,
                Face::Courier => TextFont::Mono,
            },
            font_size: self.size as f32,
            align: self.align,
            color: self.color,
            border: self.border,
            fill: self.fill,
        }
    }

    /// Writes the style into a widget's dictionary.
    pub(super) fn write(&self, dict: &mut Dictionary, kind: Kind) {
        let [r, g, b] = channels(self.color);
        let font = if kind.is_switch() {
            SYMBOLS
        } else {
            self.face.resource_name()
        };
        dict.set(
            "DA",
            Object::string_literal(format!(
                "{r:.4} {g:.4} {b:.4} rg /{font} {:.2} Tf",
                self.size
            )),
        );
        dict.set(
            "Q",
            match self.align {
                TextAlign::Left => 0,
                TextAlign::Center => 1,
                TextAlign::Right => 2,
            },
        );
        let mut marks = dict
            .get(b"MK")
            .and_then(Object::as_dict)
            .cloned()
            .unwrap_or_default();
        for (key, color) in [("BC", self.border), ("BG", self.fill)] {
            match color {
                Some(color) => marks.set(key, color_array(color)),
                None => {
                    marks.remove(key.as_bytes());
                }
            }
        }
        if self.turns > 0 {
            marks.set("R", i64::from(self.turns) * 90);
        }
        if kind.is_switch() {
            marks.set("CA", Object::string_literal(self.mark.caption()));
        }
        dict.set("MK", marks);
        dict.set(
            "BS",
            dictionary! {
                "Type" => "Border",
                "W" => real(self.border_width),
                "S" => if self.dashed { "D" } else if self.underlined { "U" } else { "S" },
            },
        );
    }

    /// The size of the drawing for a rectangle of this size on the page.
    fn upright_size(&self, (w, h): (f64, f64)) -> (f64, f64) {
        if self.turns.is_multiple_of(2) {
            (w, h)
        } else {
            (h, w)
        }
    }

    fn border(&self) -> Option<(Color, f64)> {
        self.border
            .filter(|_| self.border_width > 0.0)
            .map(|color| (color, self.border_width))
    }

    /// Space between the edge and the text.
    fn padding(&self) -> f64 {
        self.border().map_or(1.0, |(_, width)| width).max(1.0) * 2.0
    }

    fn finish(&self, (w, h): (f64, f64), ops: String, fonts: Dictionary) -> Stream {
        let mut resources = dictionary! { "ProcSet" => vec!["PDF".into(), "Text".into()] };
        if !fonts.is_empty() {
            resources.set("Font", fonts);
        }
        let matrix = match self.turns {
            0 => None,
            1 => Some([0.0, 1.0, -1.0, 0.0, h, 0.0]),
            2 => Some([-1.0, 0.0, 0.0, -1.0, w, h]),
            _ => Some([0.0, -1.0, 1.0, 0.0, 0.0, w]),
        };
        form([0.0, 0.0, w, h], matrix, resources, ops)
    }

    fn frame(&self, ops: &mut String, (w, h): (f64, f64), round: bool) {
        let outline = |ops: &mut String, inset: f64| {
            if round {
                let (rx, ry) = (w / 2.0 - inset, h / 2.0 - inset);
                ellipse(ops, (w / 2.0, h / 2.0), rx.max(0.0), ry.max(0.0));
            } else {
                let (iw, ih) = ((w - inset * 2.0).max(0.0), (h - inset * 2.0).max(0.0));
                let _ = writeln!(ops, "{inset:.3} {inset:.3} {iw:.3} {ih:.3} re");
            }
        };
        if let Some(fill) = self.fill {
            paint(ops, fill, "rg");
            outline(ops, 0.0);
            ops.push_str("f\n");
        }
        if let Some((color, width)) = self.border() {
            paint(ops, color, "RG");
            let _ = writeln!(ops, "{width:.3} w");
            if self.dashed {
                ops.push_str("[3 3] 0 d\n");
            }
            if self.underlined && !round {
                let y = width / 2.0;
                let _ = writeln!(ops, "0 {y:.3} m {w:.3} {y:.3} l");
            } else {
                outline(ops, width / 2.0);
            }
            ops.push_str("S\n");
        }
    }

    /// Draws a text field, or the chosen text of a list that opens.
    pub(super) fn text(&self, size: (f64, f64), content: &TextContent<'_>) -> Stream {
        let (w, h) = self.upright_size(size);
        let mut ops = String::from("q\n");
        self.frame(&mut ops, (w, h), false);
        ops.push_str("Q\n/Tx BMC\n");
        if !content.text.is_empty() {
            let pad = self.padding();
            let edge = pad / 2.0;
            let _ = writeln!(
                ops,
                "q {edge:.3} {edge:.3} {:.3} {:.3} re W n",
                (w - pad).max(0.0),
                (h - pad).max(0.0)
            );
            paint(&mut ops, if content.red { RED } else { self.color }, "rg");
            self.write_text(&mut ops, (w, h), content);
            ops.push_str("Q\n");
        }
        ops.push_str("EMC\n");
        self.finish(
            (w, h),
            ops,
            dictionary! { self.face.resource_name() => font(self.face) },
        )
    }

    fn write_text(&self, ops: &mut String, (w, h): (f64, f64), content: &TextContent<'_>) {
        let face = self.face;
        let pad = self.padding();
        let inner = (w - pad * 2.0).max(1.0);
        let start = |ops: &mut String, size: f64| {
            let _ = writeln!(ops, "BT /{} {size:.3} Tf", face.resource_name());
        };
        // The same place a browser puts the text of a field, so it doesn't jump after typing.
        let middle = |size: f64| h / 2.0 - (face.baseline() - LINE_HEIGHT / 2.0) * size;
        let one_line = ((h - pad) / LINE_HEIGHT).clamp(SMALLEST, LARGEST);

        if content.multiline {
            let paragraphs: Vec<Vec<u8>> = content.text.split('\n').map(encode).collect();
            let lines_at = |size: f64| -> Vec<Vec<u8>> {
                let lines = paragraphs.iter().flat_map(|p| wrap(face, p, inner / size));
                lines.collect()
            };
            let mut size = self.size;
            let mut lines = lines_at(if size > 0.0 { size } else { USUAL });
            if size <= 0.0 {
                size = USUAL.min(one_line);
                lines = lines_at(size);
                while size > SMALLEST && lines.len() as f64 * size * LINE_HEIGHT > h - pad {
                    size = (size - 0.5).max(SMALLEST);
                    lines = lines_at(size);
                }
            }
            start(ops, size);
            let mut top = h - pad;
            for line in lines {
                if top < 0.0 {
                    break;
                }
                let shown = line.trim_ascii_end();
                let x = pad + self.indent(inner - face.width(shown) * size);
                show_text(ops, x, top - face.baseline() * size, shown);
                top -= size * LINE_HEIGHT;
            }
            ops.push_str("ET\n");
            return;
        }

        let text = encode(&content.text.replace('\n', " "));
        let width = face.width(&text);
        if let Some(cells) = content.cells.filter(|cells| *cells > 0) {
            let cell = w / f64::from(cells);
            let size = if self.size > 0.0 {
                self.size
            } else {
                one_line.min(cell * 1.2).max(SMALLEST)
            };
            let taken = (text.len() as f64).min(f64::from(cells));
            let first = match self.align {
                TextAlign::Left => 0.0,
                TextAlign::Center => ((f64::from(cells) - taken) / 2.0).floor(),
                TextAlign::Right => f64::from(cells) - taken,
            };
            start(ops, size);
            for (at, byte) in text.iter().take(cells as usize).enumerate() {
                let one = std::slice::from_ref(byte);
                let x = (first + at as f64 + 0.5) * cell - face.width(one) * size / 2.0;
                show_text(ops, x, middle(size), one);
            }
        } else {
            let size = if self.size > 0.0 {
                self.size
            } else {
                one_line.min(inner / width.max(0.01)).max(SMALLEST)
            };
            start(ops, size);
            let x = pad + self.indent(inner - width * size);
            show_text(ops, x, middle(size), &text);
        }
        ops.push_str("ET\n");
    }

    /// Where a line starts that leaves `free` space. Text too long for the field keeps its start.
    fn indent(&self, free: f64) -> f64 {
        match self.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => (free / 2.0).max(0.0),
            TextAlign::Right => free.max(0.0),
        }
    }

    fn list_text_size(&self) -> f64 {
        if self.size > 0.0 { self.size } else { USUAL }
    }

    /// How many lines of a list are visible.
    pub(super) fn list_rows(&self, size: (f64, f64)) -> usize {
        let (_, h) = self.upright_size(size);
        ((h - self.padding()) / (self.list_text_size() * LINE_HEIGHT)).max(1.0) as usize
    }

    /// Draws a list that is always open, from line `top` on.
    pub(super) fn list(&self, size: (f64, f64), lines: &[(&str, bool)], top: usize) -> Stream {
        let (w, h) = self.upright_size(size);
        let text_size = self.list_text_size();
        let pad = self.padding();
        let edge = pad / 2.0;
        let line_height = text_size * LINE_HEIGHT;
        let mut ops = String::from("q\n");
        self.frame(&mut ops, (w, h), false);
        let _ = writeln!(
            ops,
            "Q\n/Tx BMC\nq {edge:.3} {edge:.3} {:.3} {:.3} re W n",
            (w - pad).max(0.0),
            (h - pad).max(0.0)
        );
        let mut y = h - edge;
        for (text, selected) in lines.iter().skip(top) {
            if y <= 0.0 {
                break;
            }
            if *selected {
                paint(&mut ops, SELECTED, "rg");
                let _ = writeln!(
                    ops,
                    "{edge:.3} {:.3} {:.3} {line_height:.3} re f",
                    y - line_height,
                    (w - pad).max(0.0)
                );
            }
            paint(&mut ops, self.color, "rg");
            let text = encode(text);
            let free = w - pad * 2.0 - self.face.width(&text) * text_size;
            let _ = writeln!(ops, "BT /{} {text_size:.3} Tf", self.face.resource_name());
            let baseline = y - self.face.baseline() * text_size;
            show_text(&mut ops, pad + self.indent(free), baseline, &text);
            ops.push_str("ET\n");
            y -= line_height;
        }
        ops.push_str("Q\nEMC\n");
        self.finish(
            (w, h),
            ops,
            dictionary! { self.face.resource_name() => font(self.face) },
        )
    }

    /// Draws a checkbox or radio button.
    pub(super) fn switch(&self, size: (f64, f64), round: bool, on: bool) -> Stream {
        let (w, h) = self.upright_size(size);
        let mut ops = String::from("q\n");
        self.frame(&mut ops, (w, h), round);
        ops.push_str("Q\n");
        if on {
            let side = w.min(h);
            let (cx, cy) = (w / 2.0, h / 2.0);
            ops.push_str("q\n");
            let at = |x: f64, y: f64| (cx + x * side, cy + y * side);
            let line = |ops: &mut String, points: &[(f64, f64)]| {
                for (i, (x, y)) in points.iter().enumerate() {
                    let _ = writeln!(ops, "{x:.3} {y:.3} {}", if i == 0 { "m" } else { "l" });
                }
                ops.push_str("S\n");
            };
            match self.mark {
                Mark::Dot => {
                    paint(&mut ops, self.color, "rg");
                    ellipse(&mut ops, (cx, cy), side * 0.24, side * 0.24);
                    ops.push_str("f\n");
                }
                Mark::Square => {
                    paint(&mut ops, self.color, "rg");
                    let ((x, y), edge) = (at(-0.25, -0.25), side * 0.5);
                    let _ = writeln!(ops, "{x:.3} {y:.3} {edge:.3} {edge:.3} re f");
                }
                Mark::Check | Mark::Cross => {
                    paint(&mut ops, self.color, "RG");
                    let _ = writeln!(ops, "{:.3} w 1 J 1 j", side * 0.11);
                    if self.mark == Mark::Check {
                        line(
                            &mut ops,
                            &[at(-0.27, -0.01), at(-0.08, -0.21), at(0.28, 0.23)],
                        );
                    } else {
                        line(&mut ops, &[at(-0.24, -0.24), at(0.24, 0.24)]);
                        line(&mut ops, &[at(-0.24, 0.24), at(0.24, -0.24)]);
                    }
                }
            }
            ops.push_str("Q\n");
        }
        self.finish((w, h), ops, Dictionary::new())
    }
}

/// What a text field shows.
pub(super) struct TextContent<'a> {
    pub text: &'a str,
    pub multiline: bool,
    /// Boxes the characters are put in, one each.
    pub cells: Option<u32>,
    pub red: bool,
}

/// The fonts fields refer to by name, for the resources of the form.
pub(super) fn fonts() -> Vec<(&'static str, Dictionary)> {
    let faces = [
        Face::Helvetica,
        Face::HelveticaBold,
        Face::Times,
        Face::Courier,
    ];
    let mut fonts: Vec<(&'static str, Dictionary)> = faces
        .into_iter()
        .map(|face| (face.resource_name(), font(face)))
        .collect();
    fonts.push((
        SYMBOLS,
        dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "ZapfDingbats",
        },
    ));
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_font_of_a_default_appearance() {
        assert_eq!(font_of("0 g /Helv 0 Tf"), Some(("Helv", 0.0)));
        assert_eq!(font_of("/TiRo 11.5 Tf 1 0 0 rg"), Some(("TiRo", 11.5)));
        assert_eq!(font_of("0 g"), None);
        assert_eq!(font_of("Tf"), Some(("", 0.0)));
        assert_eq!(closest(&["F3", "ABCDEF+TimesNewRomanPSMT"]), Face::Times);
        assert_eq!(closest(&["F1", "OpenSans-Bold"]), Face::HelveticaBold);
        assert_eq!(closest(&["CoBo", "Courier-Bold"]), Face::Courier);
    }
}
