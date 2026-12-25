//! The annotation model: what the UI reads from a page and the changes it can ask for.
//!
//! Positions are in display points, like everything in [`crate::content`].

use serde::{Deserialize, Serialize};

use crate::content::Rect;
use crate::form::FormOp;
use crate::pages::PageOp;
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

/// The typeface of a text box. These are standard PDF fonts, so nothing is embedded.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextFont {
    /// Helvetica.
    #[default]
    Sans,
    /// Times.
    Serif,
    /// Courier.
    Mono,
}

/// How the lines of a text box are aligned.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    /// To the left edge.
    #[default]
    Left,
    /// Centered.
    Center,
    /// To the right edge.
    Right,
}

/// The shape at an end of a line.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineEnding {
    /// Nothing.
    #[default]
    None,
    /// A filled square.
    Square,
    /// A filled circle.
    Circle,
    /// A filled diamond.
    Diamond,
    /// An arrowhead of two lines.
    OpenArrow,
    /// A filled arrowhead.
    ClosedArrow,
    /// A short line across the end.
    Butt,
    /// An open arrowhead pointing back along the line.
    ReverseOpenArrow,
    /// A filled arrowhead pointing back along the line.
    ReverseClosedArrow,
    /// A short slanted line.
    Slash,
}

impl LineEnding {
    const NAMES: [(Self, &'static str); 10] = [
        (Self::None, "None"),
        (Self::Square, "Square"),
        (Self::Circle, "Circle"),
        (Self::Diamond, "Diamond"),
        (Self::OpenArrow, "OpenArrow"),
        (Self::ClosedArrow, "ClosedArrow"),
        (Self::Butt, "Butt"),
        (Self::ReverseOpenArrow, "ROpenArrow"),
        (Self::ReverseClosedArrow, "RClosedArrow"),
        (Self::Slash, "Slash"),
    ];

    /// The name used in PDF and XFDF files.
    pub(crate) fn pdf_name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(ending, _)| *ending == self)
            .map_or("None", |(_, name)| name)
    }

    /// The ending with this PDF name; anything unknown is `None`.
    pub(crate) fn from_pdf_name(name: &str) -> Self {
        Self::NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .map_or(Self::None, |(ending, _)| *ending)
    }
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
    /// A sticky note, or a reply to another annotation.
    Note {
        /// The icon's name, e.g. "Comment".
        icon: String,
    },
    /// Text written on the page. The annotation's color is the color of the text and border, and
    /// its contents are the text.
    FreeText {
        /// Typeface.
        font: TextFont,
        /// Text size in points.
        font_size: f32,
        /// Line alignment.
        align: TextAlign,
        /// Border width in points; 0 for none.
        width: f32,
        /// Background color, if filled.
        fill: Option<Color>,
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
        /// The ending drawn at the start.
        start_ending: LineEnding,
        /// The ending drawn at the end.
        end_ending: LineEnding,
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
    /// When it last changed, as an ISO 8601 time when it could be parsed.
    pub modified: Option<String>,
    /// The annotation this one replies to.
    pub reply_to: Option<String>,
    /// The review state this reply sets, e.g. "Accepted".
    pub state: Option<String>,
    /// False when the file locks it or stores it in a way Lumora can't change.
    pub editable: bool,
}

/// An annotation to add to a page.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAnnotation {
    /// What to add.
    pub kind: AnnotationKind,
    /// Where notes, text boxes, rectangles, ellipses and stamps go. The other kinds carry their
    /// own positions.
    pub rect: Option<Rect>,
    /// Its color.
    pub color: Color,
    /// 0 (invisible) to 1 (solid).
    pub opacity: f32,
    /// The comment text, or the text of a text box; may be empty.
    pub contents: String,
    /// Who made it.
    pub author: Option<String>,
    /// For a note: the annotation it replies to. Replies are listed with the comments, not drawn.
    pub reply_to: Option<String>,
    /// For a reply: the review state it sets, e.g. "Accepted".
    pub state: Option<String>,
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
    /// New author; empty for none.
    pub author: Option<String>,
    /// New shape and style. Must be the same kind of annotation.
    pub kind: Option<AnnotationKind>,
    /// New position and size, for the kinds that are placed with a rectangle.
    pub rect: Option<Rect>,
    /// Moves the annotation by this much, keeping its look exactly.
    pub offset: Option<Point>,
}

/// A change to a document.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineOp {
    /// Adds an annotation.
    AddAnnotation {
        /// The page.
        page: PageIndex,
        /// What to add.
        annotation: NewAnnotation,
        /// For a stamp: a PNG or JPEG file to use as its picture.
        image: Option<Vec<u8>>,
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
    /// Adds the annotations of an XFDF file. Ones that are already in the document (by name) are
    /// skipped.
    ImportXfdf {
        /// The file's text.
        xfdf: String,
    },
    /// Changes the pages themselves.
    Pages(PageOp),
    /// Fills in or changes the form.
    Form(FormOp),
    /// Several changes as one step. Either all of them happen or none.
    Batch(Vec<EngineOp>),
}
