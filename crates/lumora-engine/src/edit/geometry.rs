//! Converts between display points (top-left origin, /Rotate applied) and PDF page space.

use crate::annotation::Point;
use crate::content::Rect;
use crate::types::PageSize;

/// Largest coordinate accepted from a file or the UI; keeps arithmetic and output sane.
pub(super) const MAX_COORD: f64 = 1_000_000.0;

/// A point in PDF page space (bottom-left origin).
pub(super) type PagePoint = (f64, f64);

/// The visible box of a page and how it is turned for display.
#[derive(Debug, Clone, Copy)]
pub(super) struct PageGeometry {
    x0: f64,
    y0: f64,
    width: f64,
    height: f64,
    /// Clockwise quarter turns, 0 to 3.
    turns: u8,
    /// Display points per page unit.
    scale: f64,
}

impl PageGeometry {
    /// `page_box` is `[x0, y0, x1, y1]`, normalized; `size` is PDFium's display size of the page.
    pub(super) fn new(page_box: [f64; 4], rotate: i64, size: PageSize) -> Self {
        let turns = rotate.div_euclid(90).rem_euclid(4) as u8;
        let width = (page_box[2] - page_box[0]).max(1.0);
        let height = (page_box[3] - page_box[1]).max(1.0);
        let shown_width = if turns.is_multiple_of(2) {
            width
        } else {
            height
        };
        Self {
            x0: page_box[0],
            y0: page_box[1],
            width,
            height,
            turns,
            scale: f64::from(size.width_pt) / shown_width,
        }
    }

    /// Page space to display points; `None` when the coordinates aren't usable.
    pub(super) fn to_display(self, (x, y): PagePoint) -> Option<Point> {
        let (u, v) = (x - self.x0, y - self.y0);
        let (dx, dy) = match self.turns {
            0 => (u, self.height - v),
            1 => (v, u),
            2 => (self.width - u, v),
            _ => (self.height - v, self.width - u),
        };
        let (dx, dy) = (dx * self.scale, dy * self.scale);
        let usable = |c: f64| c.is_finite() && c.abs() <= MAX_COORD;
        (usable(dx) && usable(dy)).then_some(Point {
            x: dx as f32,
            y: dy as f32,
        })
    }

    /// Display points to page space.
    pub(super) fn to_page(self, x: f32, y: f32) -> PagePoint {
        let (dx, dy) = (f64::from(x) / self.scale, f64::from(y) / self.scale);
        let (u, v) = match self.turns {
            0 => (dx, self.height - dy),
            1 => (dy, dx),
            2 => (self.width - dx, dy),
            _ => (self.width - dy, self.height - dx),
        };
        (u + self.x0, v + self.y0)
    }

    /// A display rectangle in page space, `[x0, y0, x1, y1]`.
    pub(super) fn rect_to_page(self, r: &Rect) -> [f64; 4] {
        let a = self.to_page(r.x, r.y);
        let b = self.to_page(r.x + r.width, r.y + r.height);
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }

    /// Display points as a length in page units.
    pub(super) fn length(self, points: f32) -> f64 {
        f64::from(points) / self.scale
    }

    /// The form /Matrix that makes a drawing upright for the reader on a turned page.
    pub(super) fn upright(self) -> [f64; 6] {
        match self.turns {
            0 => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            1 => [0.0, 1.0, -1.0, 0.0, 0.0, 0.0],
            2 => [-1.0, 0.0, 0.0, -1.0, 0.0, 0.0],
            _ => [0.0, -1.0, 1.0, 0.0, 0.0, 0.0],
        }
    }

    /// The display rectangle around some page-space points.
    pub(super) fn bounds(self, points: &[PagePoint]) -> Option<Rect> {
        let mut shown = points.iter().map(|p| self.to_display(*p));
        let first = shown.next()??;
        let (mut min, mut max) = (first, first);
        for point in shown {
            let point = point?;
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        }
        Some(Rect::from_corners(min.x, min.y, max.x, max.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_rotation() {
        for rotate in [0, 90, 180, 270, -90, 450] {
            let turned = (rotate / 90) % 2 != 0;
            let (w, h) = if turned {
                (300.0, 200.0)
            } else {
                (200.0, 300.0)
            };
            let g = PageGeometry::new(
                [10.0, 20.0, 210.0, 320.0],
                rotate,
                PageSize::sanitized(w, h),
            );
            let (x, y) = g.to_page(30.0, 40.0);
            let back = g.to_display((x, y)).unwrap();
            assert!((back.x - 30.0).abs() < 0.01 && (back.y - 40.0).abs() < 0.01);
        }
    }

    #[test]
    fn places_the_page_corner_like_a_viewer() {
        let corner = |rotate, w, h| {
            PageGeometry::new([0.0, 0.0, 200.0, 300.0], rotate, PageSize::sanitized(w, h))
                .to_display((0.0, 0.0))
                .unwrap()
        };
        // The page's bottom-left corner, turned clockwise.
        assert_eq!(corner(0, 200.0, 300.0), Point { x: 0.0, y: 300.0 });
        assert_eq!(corner(90, 300.0, 200.0), Point { x: 0.0, y: 0.0 });
        assert_eq!(corner(180, 200.0, 300.0), Point { x: 200.0, y: 0.0 });
        assert_eq!(corner(270, 300.0, 200.0), Point { x: 300.0, y: 200.0 });
    }

    #[test]
    fn rejects_unusable_coordinates() {
        let g = PageGeometry::new(
            [0.0, 0.0, 200.0, 300.0],
            0,
            PageSize::sanitized(200.0, 300.0),
        );
        assert!(g.to_display((f64::NAN, 0.0)).is_none());
        assert!(g.to_display((1e12, 0.0)).is_none());
    }
}
