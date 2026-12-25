//! One annotation of every type Lumora can make, spread over a 420 × 600 pt page.

#![allow(dead_code)]

use lumora_engine::{
    AnnotationKind, Color, EngineOp, LineEnding, MarkupStyle, NewAnnotation, Point, Rect,
    TextAlign, TextFont,
};

pub const RED: Color = Color {
    r: 217,
    g: 45,
    b: 32,
};
pub const BLUE: Color = Color {
    r: 23,
    g: 92,
    b: 211,
};
pub const YELLOW: Color = Color {
    r: 255,
    g: 228,
    b: 92,
};

pub fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// A new annotation without a comment.
pub fn new(kind: AnnotationKind, rect: Option<Rect>, color: Color) -> NewAnnotation {
    NewAnnotation {
        kind,
        rect,
        color,
        opacity: 1.0,
        contents: String::new(),
        author: None,
        reply_to: None,
        state: None,
    }
}

pub fn adding(page: u32, annotation: NewAnnotation) -> EngineOp {
    EngineOp::AddAnnotation {
        page,
        annotation,
        image: None,
    }
}

/// Every type, by name.
pub fn samples() -> Vec<(&'static str, NewAnnotation)> {
    let markup = |style, y| {
        new(
            AnnotationKind::Markup {
                style,
                rects: vec![rect(20.0, y, 170.0, 16.0), rect(20.0, y + 18.0, 90.0, 16.0)],
            },
            None,
            if style == MarkupStyle::Highlight {
                YELLOW
            } else {
                RED
            },
        )
    };
    let wave = (0..24)
        .map(|i| {
            let x = i as f32 * 6.0;
            point(230.0 + x, 200.0 + (x / 14.0).sin() * 16.0)
        })
        .collect();
    let mut all = vec![
        ("highlight", markup(MarkupStyle::Highlight, 20.0)),
        ("underline", markup(MarkupStyle::Underline, 70.0)),
        ("strikeout", markup(MarkupStyle::StrikeOut, 120.0)),
        ("squiggly", markup(MarkupStyle::Squiggly, 170.0)),
        (
            "note",
            NewAnnotation {
                contents: "Please check this".into(),
                ..new(
                    AnnotationKind::Note {
                        icon: "Comment".into(),
                    },
                    Some(rect(20.0, 220.0, 24.0, 24.0)),
                    YELLOW,
                )
            },
        ),
        (
            "text box",
            NewAnnotation {
                contents: "Größe: 12 cm (new)\nand a second line that has to wrap".into(),
                ..new(
                    AnnotationKind::FreeText {
                        font: TextFont::Sans,
                        font_size: 12.0,
                        align: TextAlign::Left,
                        width: 1.0,
                        fill: Some(YELLOW),
                    },
                    Some(rect(220.0, 20.0, 170.0, 64.0)),
                    BLUE,
                )
            },
        ),
        (
            "right-aligned text box",
            NewAnnotation {
                contents: "Serif, right".into(),
                ..new(
                    AnnotationKind::FreeText {
                        font: TextFont::Serif,
                        font_size: 18.0,
                        align: TextAlign::Right,
                        width: 0.0,
                        fill: None,
                    },
                    Some(rect(220.0, 100.0, 170.0, 30.0)),
                    RED,
                )
            },
        ),
        (
            "ink",
            new(
                AnnotationKind::Ink {
                    strokes: vec![wave, vec![point(380.0, 200.0)]],
                    width: 3.0,
                },
                None,
                BLUE,
            ),
        ),
        (
            "rectangle",
            new(
                AnnotationKind::Square {
                    width: 2.0,
                    fill: Some(YELLOW),
                },
                Some(rect(20.0, 270.0, 80.0, 50.0)),
                RED,
            ),
        ),
        (
            "ellipse",
            new(
                AnnotationKind::Circle {
                    width: 4.0,
                    fill: None,
                },
                Some(rect(120.0, 270.0, 80.0, 50.0)),
                RED,
            ),
        ),
        (
            "arrow",
            new(
                AnnotationKind::Line {
                    start: point(230.0, 320.0),
                    end: point(310.0, 270.0),
                    width: 2.0,
                    start_ending: LineEnding::None,
                    end_ending: LineEnding::OpenArrow,
                },
                None,
                RED,
            ),
        ),
        (
            "polygon",
            NewAnnotation {
                opacity: 0.5,
                ..new(
                    AnnotationKind::Polygon {
                        points: vec![
                            point(330.0, 320.0),
                            point(400.0, 310.0),
                            point(360.0, 265.0),
                        ],
                        width: 2.0,
                        fill: Some(BLUE),
                    },
                    None,
                    BLUE,
                )
            },
        ),
        (
            "connected lines",
            new(
                AnnotationKind::PolyLine {
                    points: vec![
                        point(20.0, 400.0),
                        point(60.0, 350.0),
                        point(100.0, 400.0),
                        point(140.0, 350.0),
                    ],
                    width: 3.0,
                },
                None,
                BLUE,
            ),
        ),
        (
            "stamp",
            new(
                AnnotationKind::Stamp {
                    name: "Approved".into(),
                },
                Some(rect(220.0, 345.0, 160.0, 50.0)),
                RED,
            ),
        ),
    ];
    let endings = [
        LineEnding::Square,
        LineEnding::Circle,
        LineEnding::Diamond,
        LineEnding::ClosedArrow,
        LineEnding::Butt,
        LineEnding::ReverseOpenArrow,
        LineEnding::ReverseClosedArrow,
        LineEnding::Slash,
    ];
    for (i, pair) in endings.as_chunks::<2>().0.iter().enumerate() {
        let y = 430.0 + i as f32 * 25.0;
        all.push((
            "line endings",
            new(
                AnnotationKind::Line {
                    start: point(30.0, y),
                    end: point(180.0, y),
                    width: 2.0,
                    start_ending: pair[0],
                    end_ending: pair[1],
                },
                None,
                BLUE,
            ),
        ));
    }
    all
}
