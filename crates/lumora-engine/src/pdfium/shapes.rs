//! Lines and boxes drawn on a page, for suggesting form fields.

use pdfium_render::prelude::{
    PdfPage, PdfPageObject, PdfPageObjectCommon, PdfPageObjectsCommon, PdfPagePathObject,
    PdfPathFillMode, PdfPathSegmentType, PdfPathSegments, PdfPoints, PdfRect,
};

use super::extract::Geometry;
use crate::content::Rect;
use crate::edit::Shapes;
use crate::types::PageSize;

/// Shapes read from one page.
const MAX_SHAPES: usize = 6_000;
/// Points of one path that are read.
const MAX_POINTS: usize = 20_000;
/// Thickest line, in points.
const THIN: f32 = 2.5;
/// Filled areas count as empty boxes from this brightness on (0 to 255).
const LIGHT: u16 = 215;

/// The straight parts of a path, one list of corners for each.
fn outlines(path: &PdfPagePathObject<'_>) -> Vec<Vec<(f32, f32)>> {
    let Ok(matrix) = path.matrix() else {
        return Vec::new();
    };
    let mut parts: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut curved = false;
    for segment in path.segments().transform(matrix).iter().take(MAX_POINTS) {
        let point = (segment.x().value, segment.y().value);
        match segment.segment_type() {
            PdfPathSegmentType::MoveTo => {
                curved = false;
                parts.push(vec![point]);
            }
            PdfPathSegmentType::LineTo if !curved => {
                if let Some(part) = parts.last_mut() {
                    part.push(point);
                }
            }
            _ => {
                // Round shapes and letters aren't fields.
                if !curved {
                    parts.pop();
                }
                curved = true;
            }
        }
        if segment.is_close()
            && !curved
            && let Some(part) = parts.last_mut()
            && let Some(first) = part.first().copied()
        {
            part.push(first);
        }
    }
    parts
}

fn is_light(path: &PdfPagePathObject<'_>) -> bool {
    path.fill_color().is_ok_and(|color| {
        let sum = u16::from(color.red()) + u16::from(color.green()) + u16::from(color.blue());
        sum / 3 >= LIGHT
    })
}

/// The boxes and lines of a page; the text is left to the caller.
pub(super) fn shapes(page: &PdfPage<'_>, size: PageSize) -> Shapes {
    let geometry = Geometry::new(page, size);
    let mut out = Shapes::default();
    let place = |points: &[(f32, f32)]| -> Option<Rect> {
        let edge = |pick: fn(&(f32, f32)) -> f32, best: fn(f32, f32) -> f32| {
            points.iter().map(pick).reduce(best)
        };
        geometry.rect(&PdfRect::new(
            PdfPoints::new(edge(|p| p.1, f32::min)?),
            PdfPoints::new(edge(|p| p.0, f32::min)?),
            PdfPoints::new(edge(|p| p.1, f32::max)?),
            PdfPoints::new(edge(|p| p.0, f32::max)?),
        ))
    };
    for object in page.objects().iter() {
        if out.boxes.len() + out.lines.len() >= MAX_SHAPES {
            break;
        }
        let PdfPageObject::Path(path) = object else {
            continue;
        };
        let stroked = path.is_stroked().unwrap_or(false);
        let filled = !matches!(path.fill_mode(), Ok(PdfPathFillMode::None) | Err(_));
        if !stroked && !filled {
            continue;
        }
        for outline in outlines(&path) {
            let Some(rect) = place(&outline) else {
                continue;
            };
            if rect.width <= THIN || rect.height <= THIN {
                out.lines.push(rect);
                continue;
            }
            let straight = outline
                .windows(2)
                .all(|p| (p[0].0 - p[1].0).abs() < 0.5 || (p[0].1 - p[1].1).abs() < 0.5);
            let closed = (4..=6).contains(&outline.len());
            if straight && closed && (stroked || is_light(&path)) {
                out.boxes.push(rect);
            } else if straight && stroked {
                let sides = outline.windows(2).filter_map(&place);
                out.lines.extend(sides);
            }
        }
    }
    out
}
