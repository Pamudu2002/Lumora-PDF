//! The PDF engine for Lumora PDF: the [`PdfEngine`] trait, its types, and the PDFium-backed engine
//! worker ([`PdfiumEngine`]).
//!
//! This is the only crate that talks to PDFium. PDFium is not thread-safe, so [`PdfiumEngine`] runs
//! it on one dedicated worker thread that owns the library and every open document; callers send
//! requests over a channel and block on the reply (an actor). See the plan, sections 3.2 and 3.3.

mod annotation;
mod content;
mod edit;
mod engine;
mod error;
mod form;
mod pages;
mod pdfium;
mod types;

pub use annotation::{
    Annotation, AnnotationChanges, AnnotationKind, Color, EngineOp, LineEnding, MarkupStyle,
    NewAnnotation, Point, TextAlign, TextFont,
};
pub use content::{
    DocProperties, FontInfo, LinkTarget, OutlineItem, PageLink, PageText, Rect, SearchHit,
    SearchOptions, TextRun, format_pdf_date,
};
pub use edit::{FormTable, ObjectPatch, parse_form_data, parse_form_table, picture_size};
pub use engine::{Applied, PdfEngine, StillNeeded, UnsavedChanges};
pub use error::{EngineError, EngineErrorKind};
pub use form::{
    FieldChanges, FieldFormat, FieldKind, FieldOption, FieldStyle, FieldValue, FieldWidget,
    FilledCopy, Form, FormData, FormDataFormat, FormField, FormOp, Negative, NewField, Separators,
    WidgetPlace,
};
pub use pages::{
    CompressPreset, Compressed, Margins, PageOp, Part, PartSource, Piece, Progress, SplitBy,
    SplitGroup,
};
pub use pdfium::{PdfiumEngine, PdfiumLibrary};
pub use types::{
    DocId, DocInfo, MAX_PAGE_IMAGE_PX, MAX_SCALE, MAX_TILE_SIZE, MIN_SCALE, OpenOptions, PageIndex,
    PageSize, RgbaImage, TileRequest,
};
