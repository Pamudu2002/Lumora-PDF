//! Appearance streams, so annotations look the same in every viewer.

use std::fmt::Write;

use lopdf::{Dictionary, Object, Stream, dictionary};

use super::geometry::PagePoint;
use crate::annotation::{Color, MarkupStyle};

/// One marked line of text in page space: top-left, top-right, bottom-left, bottom-right as the
/// reader sees the text (the order viewers expect in /QuadPoints).
pub(super) type Quad = [PagePoint; 4];

/// A finished appearance.
pub(super) struct Appearance {
    /// The form XObject for /AP /N.
    pub stream: Stream,
    /// The annotation's /Rect, `[x0, y0, x1, y1]`.
    pub rect: [f64; 4],
}

fn lerp(a: PagePoint, b: PagePoint, t: f64) -> PagePoint {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn distance(a: PagePoint, b: PagePoint) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Draws text markup over `quads`.
pub(super) fn markup(style: MarkupStyle, quads: &[Quad], color: Color, opacity: f32) -> Appearance {
    let mut ops = String::from("/G0 gs\n");
    let [r, g, b] = [color.r, color.g, color.b].map(|c| f64::from(c) / 255.0);
    let paint = if style == MarkupStyle::Highlight {
        "rg"
    } else {
        "RG"
    };
    // Writing to a String can't fail.
    let _ = writeln!(ops, "{r:.4} {g:.4} {b:.4} {paint}");

    let mut pad: f64 = 0.0;
    for &[top_left, top_right, bottom_left, bottom_right] in quads {
        let height = distance(top_left, bottom_left);
        let line = (height * 0.07).clamp(0.5, 4.0);
        // A point `up` of the way from the bottom edge to the top one.
        let left = |up: f64| lerp(bottom_left, top_left, up);
        let right = |up: f64| lerp(bottom_right, top_right, up);
        match style {
            MarkupStyle::Highlight => {
                for (i, p) in [top_left, top_right, bottom_right, bottom_left]
                    .iter()
                    .enumerate()
                {
                    let _ = writeln!(
                        ops,
                        "{:.3} {:.3} {}",
                        p.0,
                        p.1,
                        if i == 0 { "m" } else { "l" }
                    );
                }
                ops.push_str("h\n");
            }
            MarkupStyle::Underline | MarkupStyle::StrikeOut => {
                let up = if style == MarkupStyle::Underline {
                    0.05
                } else {
                    0.42
                };
                let (from, to) = (left(up), right(up));
                let _ = writeln!(
                    ops,
                    "{line:.3} w {:.3} {:.3} m {:.3} {:.3} l S",
                    from.0, from.1, to.0, to.1
                );
                pad = pad.max(line);
            }
            MarkupStyle::Squiggly => {
                let length = distance(bottom_left, bottom_right);
                let step = (height * 0.12).max(1.0);
                // Bounded: a mark across the longest legal page still ends.
                let steps = ((length / step).round() as usize).clamp(1, 4000);
                let _ = write!(ops, "{:.3} w ", line * 0.8);
                for i in 0..=steps {
                    let up = if i % 2 == 0 { 0.0 } else { 0.12 };
                    let p = lerp(left(up), right(up), i as f64 / steps as f64);
                    let _ = write!(
                        ops,
                        "{:.3} {:.3} {} ",
                        p.0,
                        p.1,
                        if i == 0 { "m" } else { "l" }
                    );
                }
                ops.push_str("S\n");
                pad = pad.max(line);
            }
        }
    }
    if style == MarkupStyle::Highlight {
        // One fill for every line, so overlapping lines don't show twice.
        ops.push_str("f\n");
    }

    let mut rect = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in quads.iter().flatten() {
        rect[0] = rect[0].min(*x - pad);
        rect[1] = rect[1].min(*y - pad);
        rect[2] = rect[2].max(*x + pad);
        rect[3] = rect[3].max(*y + pad);
    }

    let blend = if style == MarkupStyle::Highlight {
        "Multiply"
    } else {
        "Normal"
    };
    Appearance {
        stream: form(rect, None, graphics_state(opacity, blend), ops),
        rect,
    }
}

/// /Resources with the graphics state `G0`.
pub(super) fn graphics_state(opacity: f32, blend: &str) -> Dictionary {
    let state = dictionary! {
        "Type" => "ExtGState",
        "ca" => real(f64::from(opacity)),
        "CA" => real(f64::from(opacity)),
        "BM" => blend,
    };
    dictionary! { "ExtGState" => dictionary! { "G0" => state } }
}

/// A form XObject.
pub(super) fn form(
    bbox: [f64; 4],
    matrix: Option<[f64; 6]>,
    resources: Dictionary,
    ops: String,
) -> Stream {
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => numbers(bbox),
        "Resources" => resources,
    };
    if let Some(matrix) = matrix {
        dict.set("Matrix", numbers(matrix));
    }
    Stream::new(dict, ops.into_bytes())
}

/// A number with at most three decimals, as PDF writers usually store them.
pub(super) fn real(v: f64) -> Object {
    Object::Real((v * 1000.0).round() / 1000.0)
}

/// An array of numbers.
pub(super) fn numbers(values: impl IntoIterator<Item = f64>) -> Object {
    Object::Array(values.into_iter().map(real).collect())
}

/// The /AP dictionary pointing at a normal appearance.
pub(super) fn ap_dict(stream: lopdf::ObjectId) -> Dictionary {
    dictionary! { "N" => Object::Reference(stream) }
}
