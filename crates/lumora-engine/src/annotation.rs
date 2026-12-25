//! The annotation model: what the UI reads from a page and the changes it can ask for.
//!
//! Positions are in display points, like everything in [`crate::content`].

use serde::{Deserialize, Serialize};

use crate::content::Rect;
use crate::types::PageIndex;

/// A point in display points.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Distance from the left edge of the page.
    pub x: f32,
    /// Distance from the top edge of the page.
    pub y: f32,
}

/// An RGB color.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

/// The four kinds of text markup.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkupStyle {
    /// A colored background.
    Highlight,
    /// A line under the text.
    Underline,
    /// A line through the text.
    StrikeOut,
    /// A wavy line under the text.
    Squiggly,
}

/// What an annotation is, with the data specific to its type.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AnnotationKind {
    /// Highlight, underline, strikeout or squiggly underline.
    Markup {
        /// Which one.
        style: MarkupStyle,
        /// The marked areas, one per line of text.
        rects: Vec<Rect>,
    },
    /// A sticky note.
    Note {
        /// The icon's name, e.g. "Comment".
        icon: String,
    },
    /// Text written on the page.
    FreeText {
        /// Text size in points, if the file states one.
        font_size: Option<f32>,
    },
    /// Freehand strokes.
    Ink {
        /// The points of each stroke.
        strokes: Vec<Vec<Point>>,
        /// Line width in points.
        width: f32,
    },
    /// A rectangle.
    Square {
        /// Border width in points.
        width: f32,
        /// Fill color, if filled.
        fill: Option<Color>,
    },
    /// An ellipse.
    Circle {
        /// Border width in points.
        width: f32,
        /// Fill color, if filled.
        fill: Option<Color>,
    },
    /// A straight line, or an arrow when it has line endings.
    Line {
        /// Where it starts.
        start: Point,
        /// Where it ends.
        end: Point,
        /// Line width in points.
        width: f32,
        /// The ending drawn at the start, e.g. "None" or "OpenArrow".
        start_ending: String,
        /// The ending drawn at the end.
        end_ending: String,
    },
    /// A closed shape with straight edges.
    Polygon {
        /// Its corners.
        points: Vec<Point>,
        /// Line width in points.
        width: f32,
        /// Fill color, if filled.
        fill: Option<Color>,
    },
    /// Connected line segments.
    PolyLine {
        /// Its corners.
        points: Vec<Point>,
        /// Line width in points.
        width: f32,
    },
    /// A rubber stamp.
    Stamp {
        /// The stamp's name, e.g. "Approved".
        name: String,
    },
    /// Any other type; Lumora shows it but can't change it.
    Other {
        /// The PDF subtype, e.g. "FileAttachment".
        subtype: String,
    },
}

/// An annotation on a page.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    /// Identifies the annotation in this document; stays the same when it is changed or undone.
    pub id: String,
    /// The page it is on.
    pub page: PageIndex,
    /// Its type and type-specific data.
    pub kind: AnnotationKind,
    /// Its bounding box.
    pub rect: Rect,
    /// Its main color, if it has one.
    pub color: Option<Color>,
    /// 0 (invisible) to 1 (solid).
    pub opacity: f32,
    /// The comment text.
    pub contents: String,
    /// Who made it.
    pub author: Option<String>,
    /// When it last changed, `YYYY-MM-DD HH:MM` when it could be parsed.
    pub modified: Option<String>,
    /// The annotation this one replies to.
    pub reply_to: Option<String>,
    /// The review state this reply sets, e.g. "Accepted".
    pub state: Option<String>,
    /// False when the file locks it or stores it in a way Lumora can't change.
    pub editable: bool,
}

/// Text markup to add to a page.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMarkup {
    /// Highlight, underline, strikeout or squiggly.
    pub style: MarkupStyle,
    /// The areas to mark, one per line of text.
    pub rects: Vec<Rect>,
    /// Its color.
    pub color: Color,
    /// 0 (invisible) to 1 (solid).
    pub opacity: f32,
    /// The comment text; may be empty.
    pub contents: String,
    /// Who made it.
    pub author: Option<String>,
}

/// Changes to an annotation; `None` leaves a property as it is.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationChanges {
    /// New color.
    pub color: Option<Color>,
    /// New opacity.
    pub opacity: Option<f32>,
    /// New comment text.
    pub contents: Option<String>,
}

/// A change to a document. Serializable, so changes can be journaled and replayed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum EngineOp {
    /// Adds text markup.
    AddMarkup {
        /// The page.
        page: PageIndex,
        /// The markup.
        markup: NewMarkup,
    },
    /// Changes an annotation.
    UpdateAnnotation {
        /// The page it is on.
        page: PageIndex,
        /// Its id.
        id: String,
        /// What to change.
        changes: AnnotationChanges,
    },
    /// Removes an annotation, with its popup and replies.
    DeleteAnnotation {
        /// The page it is on.
        page: PageIndex,
        /// Its id.
        id: String,
    },
}
