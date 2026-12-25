//! Page operations: what can be done to a document's pages, and how files are put together.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::types::{DocId, PageIndex};

/// Distances from the edges of a page as displayed, in points.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Margins {
    /// From the left edge.
    pub left: f32,
    /// From the top edge.
    pub top: f32,
    /// From the right edge.
    pub right: f32,
    /// From the bottom edge.
    pub bottom: f32,
}

/// A change to a document's pages. Pages are given by their index before the change; the order and
/// repeats in a list don't matter unless said otherwise.
#[derive(Debug, Clone, PartialEq)]
pub enum PageOp {
    /// Moves pages, keeping their order, in front of page `before` (the page count for the end).
    Move {
        /// The pages.
        pages: Vec<PageIndex>,
        /// Where they go.
        before: PageIndex,
    },
    /// Turns pages clockwise.
    Rotate {
        /// The pages.
        pages: Vec<PageIndex>,
        /// A multiple of 90; negative turns the other way.
        degrees: i32,
    },
    /// Removes pages. At least one has to stay.
    Delete {
        /// The pages.
        pages: Vec<PageIndex>,
    },
    /// Copies pages and puts the copies after the last of them.
    Duplicate {
        /// The pages.
        pages: Vec<PageIndex>,
    },
    /// Adds an empty page.
    InsertBlank {
        /// The page it goes in front of (the page count for the end).
        before: PageIndex,
        /// Its width in points.
        width_pt: f32,
        /// Its height in points.
        height_pt: f32,
    },
    /// Adds a page for each picture, as large as its neighbor's longer edge allows.
    InsertPictures {
        /// The page they go in front of.
        before: PageIndex,
        /// PNG or JPEG files.
        pictures: Vec<Vec<u8>>,
    },
    /// Adds pages of another PDF.
    InsertPdf {
        /// The page they go in front of.
        before: PageIndex,
        /// The PDF file.
        pdf: Vec<u8>,
        /// Its password, if it needs one.
        password: Option<String>,
        /// The pages to take, in this order; all of them when `None`.
        pages: Option<Vec<PageIndex>>,
    },
    /// Hides the edges of pages.
    Crop {
        /// The pages.
        pages: Vec<PageIndex>,
        /// How much to hide, on top of what is hidden already. `None` shows everything again.
        margins: Option<Margins>,
    },
}

/// Something a new document is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartSource {
    /// An open document, with its unsaved changes.
    Open(DocId),
    /// A PDF file.
    Pdf {
        /// Where it is.
        path: PathBuf,
        /// Its password, if it needs one.
        password: Option<String>,
    },
    /// A PNG or JPEG file, which becomes one page.
    Picture(PathBuf),
}

/// A part of a merged document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Where the pages come from.
    pub source: PartSource,
    /// The pages to take, in this order; all of them when `None`.
    pub pages: Option<Vec<PageIndex>>,
    /// The bookmark that leads to the part; none when `None`.
    pub bookmark: Option<String>,
}

/// One of the files a document is split into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// The pages it gets, in this order.
    pub pages: Vec<PageIndex>,
    /// The file to write.
    pub target: PathBuf,
}

/// How to divide a document.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SplitBy {
    /// Every so many pages.
    Pages {
        /// Pages per file.
        count: u32,
    },
    /// At each bookmark of the first level.
    Bookmarks,
    /// Into files of at most this size. A page that is larger on its own gets its own file.
    Size {
        /// Largest size in bytes.
        max_bytes: u32,
    },
}

/// The pages of one file of a split, before it is written.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitGroup {
    /// The pages.
    pub pages: Vec<PageIndex>,
    /// The bookmark it starts at, when splitting by bookmarks.
    pub title: Option<String>,
}

/// How far compressing goes.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompressPreset {
    /// Pictures stay sharp in print (300 dpi).
    HighQuality,
    /// Good on screen and in most prints (150 dpi).
    Balanced,
    /// For sending by email (96 dpi).
    Smallest,
}

/// What compressing achieved.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compressed {
    /// Size before, in bytes.
    pub before: u32,
    /// Size after.
    pub after: u32,
    /// Pictures made smaller.
    pub pictures: u32,
    /// Fonts reduced to the characters in use.
    pub fonts: u32,
    /// Digital signatures removed: they can't stay valid in a changed file.
    pub signatures: u32,
}

/// Told how far long work is, as steps done and steps in total. Returning `false` stops the work,
/// which then fails with [`crate::EngineError::Cancelled`].
pub type Progress<'a> = &'a (dyn Fn(u32, u32) -> bool + Sync);
