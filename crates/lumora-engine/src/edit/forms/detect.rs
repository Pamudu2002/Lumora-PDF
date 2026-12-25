//! Suggesting fields for forms that are only drawn: empty boxes, lines to write on, and small
//! squares to tick.
//!
//! This is guesswork by design. People check the result, so it is better to miss a field than to
//! put many in the wrong place.

use std::collections::BTreeSet;

use crate::annotation::{Color, TextAlign, TextFont};
use crate::content::{Rect, TextRun};
use crate::edit::metrics::{Face, encode};
use crate::form::{FieldKind, FieldStyle, NewField};
use crate::types::{PageIndex, PageSize};

/// Fields suggested for one page.
const MAX_PER_PAGE: usize = 400;
/// Shapes of one page that are looked at.
const MAX_SHAPES: usize = 3_000;
/// Sides of a square to tick.
const TICK: std::ops::RangeInclusive<f32> = 6.0..=22.0;
/// Smallest and usual height of a line of text.
const MIN_LINE: f32 = 9.0;
const LINE: f32 = 16.0;
/// A box this high has room for several lines.
const SEVERAL_LINES: f32 = 38.0;
/// Shortest line to write on.
const MIN_WIDTH: f32 = 24.0;
/// How far away a label can be.
const LABEL_LEFT: f32 = 180.0;
const LABEL_NEAR: f32 = 16.0;

/// What is drawn on a page, in display points.
#[derive(Debug, Default)]
pub(crate) struct Shapes {
    /// Rectangles that look like empty boxes.
    pub boxes: Vec<Rect>,
    /// Thin horizontal and vertical lines. One side is close to zero.
    pub lines: Vec<Rect>,
    pub text: Vec<TextRun>,
}

fn right(r: &Rect) -> f32 {
    r.x + r.width
}

fn bottom(r: &Rect) -> f32 {
    r.y + r.height
}

/// How much two spans have in common.
fn shared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

fn across(a: &Rect, b: &Rect) -> f32 {
    shared((a.x, right(a)), (b.x, right(b)))
}

fn along(a: &Rect, b: &Rect) -> f32 {
    shared((a.y, bottom(a)), (b.y, bottom(b)))
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    across(a, b) > 1.0 && along(a, b) > 1.0
}

fn contains(outer: &Rect, inner: &Rect) -> bool {
    let slack = 1.0;
    outer.x <= inner.x + slack
        && outer.y <= inner.y + slack
        && right(outer) + slack >= right(inner)
        && bottom(outer) + slack >= bottom(inner)
        && outer.width * outer.height > inner.width * inner.height * 1.05
}

fn is_same(a: &Rect, b: &Rect) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 2.0;
    near(a.x, b.x) && near(a.y, b.y) && near(right(a), right(b)) && near(bottom(a), bottom(b))
}

/// The cells of tables that are drawn with single lines.
fn cells(lines: &[Rect]) -> Vec<Rect> {
    let mut flat: Vec<&Rect> = lines.iter().filter(|l| l.width >= l.height).collect();
    flat.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut upright: Vec<&Rect> = lines.iter().filter(|l| l.width < l.height).collect();
    upright.sort_by(|a, b| a.x.total_cmp(&b.x));
    let touches = |at: f32, from: f32, to: f32| at >= from - 1.5 && at <= to + 1.5;
    let mut cells = Vec::new();
    for (i, low) in flat.iter().enumerate() {
        // The sides that stand on this line.
        let sides: Vec<&&Rect> = upright
            .iter()
            .filter(|v| {
                touches(v.x, low.x, right(low))
                    && touches(low.y, v.y, bottom(v))
                    && low.y - v.y >= MIN_LINE
            })
            .collect();
        for pair in sides.windows(2) {
            let [left, end] = pair else {
                continue;
            };
            if end.x - left.x < 4.0 {
                continue;
            }
            let top = flat[..i].iter().rev().find(|top| {
                low.y - top.y >= 4.0
                    && touches(left.x, top.x, right(top))
                    && touches(end.x, top.x, right(top))
            });
            if let Some(top) = top
                && top.y >= left.y - 1.5
                && top.y >= end.y - 1.5
            {
                cells.push(Rect::from_corners(left.x, top.y, end.x, low.y));
            }
            if cells.len() >= MAX_SHAPES {
                return cells;
            }
        }
    }
    cells
}

/// Splits text at the places left blank with underscores: the words, and the blanks as lines.
fn split_blanks(text: &[TextRun]) -> (Vec<TextRun>, Vec<Rect>) {
    let mut words = Vec::new();
    let mut blanks = Vec::new();
    for run in text {
        let chars: Vec<char> = run.text.chars().collect();
        // One byte for each character, so positions are the same in both.
        let encoded = encode(&run.text);
        let whole = Face::Helvetica.width(&encoded).max(0.001);
        let place = |to: usize| {
            let part = encoded.get(..to).unwrap_or(&encoded);
            run.rect.x + run.rect.width * (Face::Helvetica.width(part) / whole) as f32
        };
        let mut word = |from: usize, to: usize| {
            let text: String = chars[from..to].iter().collect();
            if !text.trim().is_empty() {
                words.push(TextRun {
                    text,
                    rect: Rect::from_corners(place(from), run.rect.y, place(to), bottom(&run.rect)),
                });
            }
        };
        let (mut start, mut at) = (0, 0);
        while at < chars.len() {
            let length = chars[at..].iter().take_while(|c| **c == '_').count();
            if length >= 4 {
                word(start, at);
                start = at + length;
                let low = bottom(&run.rect);
                blanks.push(Rect::from_corners(place(at), low - 1.0, place(start), low));
            }
            at += length.max(1);
        }
        word(start, chars.len());
    }
    (words, blanks)
}

/// A label without what belongs to its typesetting.
fn tidy(text: &str) -> Option<String> {
    let text: String = text.replace('_', " ");
    let words: Vec<&str> = text.split_whitespace().collect();
    let text = words.join(" ");
    let text = text.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, ':' | '*' | '.' | '-' | '\u{2026}')
    });
    let short: String = text.chars().take(60).collect();
    short
        .contains(char::is_alphanumeric)
        .then(|| short.trim_end().to_string())
}

struct Page<'a> {
    size: PageSize,
    /// The text around blanks.
    labels: Vec<TextRun>,
    shapes: &'a Shapes,
}

impl Page<'_> {
    /// The label to the left on the same line, ending at most `within` before `x`.
    fn left_of(&self, place: &Rect, within: f32) -> Option<&TextRun> {
        let row = Rect {
            y: place.y - 2.0,
            height: place.height + 4.0,
            ..*place
        };
        self.labels
            .iter()
            .filter(|run| {
                let gap = place.x - right(&run.rect);
                (-3.0..=within).contains(&gap) && along(&run.rect, &row) > run.rect.height * 0.5
            })
            .max_by(|a, b| right(&a.rect).total_cmp(&right(&b.rect)))
    }

    fn right_of(&self, place: &Rect, within: f32) -> Option<&TextRun> {
        self.labels
            .iter()
            .filter(|run| {
                let gap = run.rect.x - right(place);
                (-1.0..=within).contains(&gap) && along(&run.rect, place) > run.rect.height * 0.4
            })
            .min_by(|a, b| a.rect.x.total_cmp(&b.rect.x))
    }

    fn above(&self, place: &Rect) -> Option<&TextRun> {
        self.labels
            .iter()
            .filter(|run| {
                let gap = place.y - bottom(&run.rect);
                (-3.0..=LABEL_NEAR).contains(&gap)
                    && across(&run.rect, place) > run.rect.width.min(place.width) * 0.3
            })
            .min_by(|a, b| {
                let gap = |run: &TextRun| {
                    place.y - bottom(&run.rect) + (run.rect.x - place.x).abs() * 0.1
                };
                gap(a).total_cmp(&gap(b))
            })
    }

    fn below(&self, place: &Rect) -> Option<&TextRun> {
        self.labels.iter().find(|run| {
            let gap = run.rect.y - bottom(place);
            (-3.0..=LABEL_NEAR * 0.75).contains(&gap)
                && across(&run.rect, place) > run.rect.width * 0.5
        })
    }

    fn text_in(&self, place: &Rect) -> Vec<&TextRun> {
        let inside = |run: &&TextRun| {
            across(&run.rect, place) > 1.0 && along(&run.rect, place) > run.rect.height * 0.4
        };
        self.labels.iter().filter(inside).collect()
    }

    /// The empty part of a box, and the label printed inside it.
    fn room_in(&self, place: &Rect) -> Option<(Rect, Option<String>)> {
        let inside = self.text_in(place);
        if inside.is_empty() {
            return Some((*place, None));
        }
        let label = inside.iter().map(|run| run.text.trim()).collect::<Vec<_>>();
        let label = tidy(&label.join(" "));
        let lowest = inside
            .iter()
            .map(|r| bottom(&r.rect))
            .fold(f32::MIN, f32::max);
        if bottom(place) - lowest >= MIN_LINE + 2.0 && lowest - place.y < place.height * 0.6 {
            return Some((
                Rect::from_corners(place.x, lowest, right(place), bottom(place)),
                label,
            ));
        }
        let end = inside
            .iter()
            .map(|r| right(&r.rect))
            .fold(f32::MIN, f32::max);
        let first = inside.iter().map(|r| r.rect.x).fold(f32::MAX, f32::min);
        let one_line = place.height <= SEVERAL_LINES;
        let label_ends = inside
            .last()
            .is_some_and(|r| r.text.trim_end().ends_with(':'));
        (one_line && label_ends && first - place.x < 15.0 && right(place) - end >= 40.0).then(
            || {
                (
                    Rect::from_corners(end + 3.0, place.y, right(place), bottom(place)),
                    label,
                )
            },
        )
    }
}

fn field(page: PageIndex, rect: Rect, label: Option<String>, tick: bool) -> NewField {
    let kind = if tick {
        FieldKind::CheckBox
    } else {
        FieldKind::Text {
            multiline: rect.height >= SEVERAL_LINES,
            password: false,
            comb: false,
            max_length: None,
        }
    };
    let name = label.clone().unwrap_or_else(|| {
        let name = if tick { "Checkbox" } else { "Text" };
        name.to_string()
    });
    NewField {
        page,
        rect,
        name,
        label,
        kind,
        state: None,
        style: FieldStyle {
            font: TextFont::Sans,
            font_size: if rect.height >= SEVERAL_LINES {
                11.0
            } else {
                0.0
            },
            align: TextAlign::Left,
            color: Color { r: 0, g: 0, b: 0 },
            border: None,
            fill: None,
        },
    }
}

fn inset(rect: &Rect, by: f32) -> Rect {
    Rect {
        x: rect.x + by,
        y: rect.y + by,
        width: rect.width - by * 2.0,
        height: rect.height - by * 2.0,
    }
}

/// Suggests fields for a page. `taken` are the places of the fields it has already.
pub(crate) fn detect(
    page: PageIndex,
    size: PageSize,
    shapes: &Shapes,
    taken: &[Rect],
) -> Vec<NewField> {
    let known = &shapes.lines[..shapes.lines.len().min(MAX_SHAPES)];
    let (labels, blanks) = split_blanks(&shapes.text);
    let context = Page {
        size,
        labels,
        shapes,
    };

    let mut boxes: Vec<Rect> = Vec::new();
    let drawn = shapes.boxes.iter().take(MAX_SHAPES).copied();
    for place in drawn.chain(cells(known)) {
        if !boxes.iter().any(|b| is_same(b, &place)) {
            boxes.push(place);
        }
    }

    let mut found: Vec<NewField> = Vec::new();
    let add = |found: &mut Vec<NewField>, new: NewField| {
        let free = |r: &Rect| !overlap(&inset(r, 1.0), &new.rect);
        if taken.iter().all(free) && found.iter().all(|f| free(&f.rect)) {
            found.push(new);
        }
    };
    for place in &boxes {
        let square = place.width / place.height.max(0.1);
        if TICK.contains(&place.width)
            && TICK.contains(&place.height)
            && (0.75..1.34).contains(&square)
        {
            if !context.text_in(&inset(place, 1.0)).is_empty() {
                continue;
            }
            let label = context
                .right_of(place, 20.0)
                .or_else(|| context.left_of(place, 20.0))
                .and_then(|run| tidy(&run.text));
            add(&mut found, field(page, *place, label, true));
            continue;
        }
        let too_big = place.width * place.height > size.width_pt * size.height_pt * 0.4;
        let frame = boxes.iter().any(|inner| contains(place, inner));
        if place.width < MIN_WIDTH || place.height < MIN_LINE || too_big || frame {
            continue;
        }
        let Some((room, inside)) = context.room_in(place) else {
            continue;
        };
        let label = inside.or_else(|| {
            let run = context
                .left_of(place, LABEL_LEFT)
                .or_else(|| context.above(place))?;
            tidy(&run.text)
        });
        let rect = inset(&room, 1.0);
        if rect.width >= MIN_WIDTH * 0.8 && rect.height >= MIN_LINE - 2.0 {
            add(&mut found, field(page, rect, label, false));
        }
    }

    let flat = known.iter().filter(|line| line.width >= line.height);
    for line in flat.copied().chain(blanks) {
        if let Some(new) = context.on_line(page, &line, &boxes) {
            add(&mut found, new);
        }
    }

    found.truncate(MAX_PER_PAGE);
    // In reading order: rows from the top, each from the left.
    let row = |r: &Rect| (bottom(r) / 10.0).round() as i64;
    found.sort_by(|a, b| {
        let rows = row(&a.rect).cmp(&row(&b.rect));
        rows.then(a.rect.x.total_cmp(&b.rect.x))
    });
    found
}

impl Page<'_> {
    /// A field on a line to write on, if it is one.
    fn on_line(&self, page: PageIndex, line: &Rect, boxes: &[Rect]) -> Option<NewField> {
        if line.width < MIN_WIDTH {
            return None;
        }
        // Edges of boxes and tables aren't lines to write on.
        let edge = boxes.iter().any(|b| {
            let on = (line.y - b.y).abs() < 2.0 || (line.y - bottom(b)).abs() < 2.0;
            on && across(line, b) > line.width.min(b.width) * 0.5
        });
        let crossed = self.shapes.lines.iter().take(MAX_SHAPES).any(|v| {
            v.height > v.width
                && v.height > MIN_LINE
                && v.x >= line.x - 1.5
                && v.x <= right(line) + 1.5
                && line.y >= v.y - 1.5
                && line.y <= bottom(v) + 1.5
        });
        if edge || crossed {
            return None;
        }
        let mut place = Rect::from_corners(line.x, line.y - LINE, right(line), line.y);
        // A label that was typed over the start of the line.
        let mut label = None;
        for run in self.text_in(&place) {
            // A heading has some space below it.
            if line.y - bottom(&run.rect) > 4.0 {
                continue;
            }
            let starts_line = run.rect.x < line.x + 4.0;
            let free = right(line) - right(&run.rect);
            if !starts_line || free < line.width * 0.4 {
                return None;
            }
            label = tidy(&run.text);
            place =
                Rect::from_corners(right(&run.rect) + 3.0, place.y, right(line), place.y + LINE);
        }
        let near = label
            .or_else(|| tidy(&self.left_of(&place, 45.0)?.text))
            .or_else(|| tidy(&self.below(line)?.text));
        // Lines without a label separate parts of the page, unless they are short.
        if near.is_none() && line.width > self.size.width_pt * 0.45 {
            return None;
        }
        // Not into the text above.
        for run in &self.labels {
            if across(&run.rect, &place) > 1.0 && bottom(&run.rect) > place.y {
                let top = bottom(&run.rect).min(line.y);
                if run.rect.y < place.y {
                    place = Rect::from_corners(place.x, top, right(&place), line.y);
                }
            }
        }
        (place.height >= MIN_LINE && place.width >= MIN_WIDTH * 0.8)
            .then(|| field(page, place, near, false))
    }
}

/// Gives every suggestion a name of its own.
pub(crate) fn number_names(fields: &mut [NewField]) {
    let mut names = BTreeSet::new();
    for field in fields {
        let plain = field.name.clone();
        let mut number = 1;
        while !names.insert(field.name.clone()) {
            number += 1;
            field.name = format!("{plain} {number}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: PageSize = PageSize {
        width_pt: 595.0,
        height_pt: 842.0,
    };

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn text(text: &str, x: f32, y: f32) -> TextRun {
        let width = Face::Helvetica.width(&encode(text)) as f32 * 11.0;
        TextRun {
            text: text.into(),
            rect: rect(x, y, width, 11.0),
        }
    }

    fn names(shapes: &Shapes) -> Vec<String> {
        let found = detect(0, PAGE, shapes, &[]);
        found.into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn finds_boxes_with_labels_around_and_inside() {
        let shapes = Shapes {
            boxes: vec![
                rect(20.0, 20.0, 550.0, 300.0),
                rect(150.0, 50.0, 200.0, 20.0),
                rect(40.0, 120.0, 200.0, 20.0),
                rect(40.0, 160.0, 200.0, 32.0),
                rect(40.0, 220.0, 12.0, 12.0),
            ],
            text: vec![
                text("Full name:", 40.0, 54.0),
                text("Address *", 40.0, 105.0),
                text("Phone", 43.0, 162.0),
                text("I agree", 58.0, 221.0),
            ],
            ..Shapes::default()
        };
        assert_eq!(names(&shapes), ["Full name", "Address", "Phone", "I agree"]);
        let found = detect(0, PAGE, &shapes, &[rect(150.0, 50.0, 200.0, 20.0)]);
        assert_eq!(found.len(), 3, "places with a field are left alone");
        assert_eq!(found[2].kind, FieldKind::CheckBox);
        assert!(found[1].rect.y > 172.0, "below the label");
    }

    #[test]
    fn finds_lines_to_write_on() {
        let shapes = Shapes {
            lines: vec![
                rect(120.0, 100.0, 200.0, 0.5),
                rect(40.0, 200.0, 180.0, 0.5),
                // Between two parts of the page.
                rect(40.0, 300.0, 515.0, 0.5),
                // Under a heading.
                rect(40.0, 332.0, 60.0, 0.5),
            ],
            text: vec![
                text("Date", 90.0, 89.0),
                text("Signature", 42.0, 203.0),
                text("Your heading", 40.0, 320.0),
                text("City: ______________ ZIP: ________", 40.0, 400.0),
            ],
            ..Shapes::default()
        };
        let found = names(&shapes);
        assert_eq!(found[..2], ["Date", "Signature"]);
        assert_eq!(found[2..], ["City", "ZIP"]);
    }

    #[test]
    fn finds_the_empty_cells_of_a_table() {
        let mut lines: Vec<Rect> = [100.0, 120.0, 140.0]
            .map(|y| rect(50.0, y, 300.0, 0.5))
            .to_vec();
        lines.extend([50.0, 150.0, 350.0].map(|x| rect(x, 100.0, 0.5, 40.0)));
        let shapes = Shapes {
            lines,
            text: vec![text("Item", 54.0, 105.0), text("Price", 54.0, 125.0)],
            ..Shapes::default()
        };
        assert_eq!(names(&shapes), ["Item", "Price"]);
    }

    #[test]
    fn numbers_repeated_names() {
        let mut fields = vec![field(0, rect(0.0, 0.0, 50.0, 20.0), None, false); 3];
        number_names(&mut fields);
        let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Text", "Text 2", "Text 3"]);
    }
}
