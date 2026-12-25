//! The form model: the fields the UI reads from a document and the changes it can ask for.
//!
//! Positions are in display points, like everything in [`crate::content`].

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::annotation::{Color, TextAlign, TextFont};
use crate::content::Rect;
use crate::types::PageIndex;

/// The form of a document.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    /// Its fields, in the order of the file.
    pub fields: Vec<FormField>,
    /// True when some fields need JavaScript that Lumora doesn't run.
    pub needs_scripts: bool,
    /// True when the document is only a placeholder for a form in Adobe's XFA format, which
    /// can't be shown.
    pub xfa_only: bool,
}

/// A form field. One field can be shown in several places.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    /// Identifies the field in this document.
    pub id: String,
    /// Its full name, with the names of the groups it is in before dots.
    pub name: String,
    /// What to call it for people, if the file says so.
    pub label: Option<String>,
    /// Its type and type-specific settings.
    pub kind: FieldKind,
    /// The text, the option that is on, or the selected options. Empty when nothing is filled in.
    pub value: Vec<String>,
    /// The value it goes back to when the form is reset.
    pub default: Vec<String>,
    /// True when it must be filled in.
    pub required: bool,
    /// True when it can't be filled in.
    pub read_only: bool,
    /// How its value is checked and shown.
    pub format: FieldFormat,
    /// The smallest and largest number it accepts.
    pub range: Option<(f64, f64)>,
    /// True when Lumora works out its value from other fields.
    pub calculated: bool,
    /// How it looks.
    pub style: FieldStyle,
    /// The places it is shown at.
    pub widgets: Vec<FieldWidget>,
}

/// A place where a field is shown.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldWidget {
    /// Identifies the place in this document.
    pub id: String,
    /// The page.
    pub page: PageIndex,
    /// Where on the page.
    pub rect: Rect,
    /// Its turn when moving through the document with the Tab key, from 0.
    pub order: u32,
    /// For checkboxes and radio buttons: the value that turns this one on.
    pub state: Option<String>,
}

/// What kind of field it is.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FieldKind {
    /// Text to type in.
    Text {
        /// True for several lines.
        multiline: bool,
        /// True when the text is hidden while typing.
        password: bool,
        /// True when each character gets a box of its own.
        comb: bool,
        /// Most characters it takes.
        max_length: Option<u32>,
    },
    /// A checkbox.
    CheckBox,
    /// Round buttons of which one can be on.
    Radio,
    /// A list that opens.
    Dropdown {
        /// The choices.
        options: Vec<FieldOption>,
        /// True when other text can be typed too.
        editable: bool,
    },
    /// A list that is always open.
    List {
        /// The choices.
        options: Vec<FieldOption>,
        /// True when several can be selected.
        multiple: bool,
    },
    /// A button that does something. Lumora doesn't run it.
    Button,
    /// A place for a digital signature.
    Signature,
}

/// A choice in a list.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldOption {
    /// The value that is saved.
    pub value: String,
    /// The text that is shown.
    pub label: String,
}

/// How a text field's value is checked and shown.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FieldFormat {
    /// As typed.
    #[default]
    Plain,
    /// A number, or an amount of money.
    Number {
        /// Digits after the decimal separator.
        decimals: u8,
        /// How digits are separated.
        separators: Separators,
        /// How negative numbers look.
        negative: Negative,
        /// Text next to the number, e.g. "$".
        currency: String,
        /// True when that text comes first.
        currency_first: bool,
    },
    /// A share, shown as a percentage: 0.25 is shown as 25%.
    Percent {
        /// Digits after the decimal separator.
        decimals: u8,
        /// How digits are separated.
        separators: Separators,
    },
    /// A date or time.
    Date {
        /// How it is written, e.g. "dd/mm/yyyy" or "HH:MM".
        pattern: String,
    },
    /// Digits and letters in fixed places: 9 is a digit, A a letter, O either and X anything.
    Mask {
        /// The places, e.g. "(999) 999-9999".
        pattern: String,
    },
}

/// How the digits of a number are separated.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Separators {
    /// 1,234.56
    #[default]
    CommaPoint,
    /// 1234.56
    Point,
    /// 1.234,56
    PointComma,
    /// 1234,56
    Comma,
    /// 1'234.56
    ApostrophePoint,
}

/// How negative numbers look.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Negative {
    /// With a minus sign.
    #[default]
    Minus,
    /// Red, without a sign.
    Red,
    /// In parentheses.
    Parentheses,
    /// Red and in parentheses.
    RedParentheses,
}

/// How a field looks.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldStyle {
    /// Typeface.
    pub font: TextFont,
    /// Text size in points; 0 fits the text to the field.
    pub font_size: f32,
    /// Line alignment.
    pub align: TextAlign,
    /// Text color.
    pub color: Color,
    /// Border color, if it has a border.
    pub border: Option<Color>,
    /// Background color, if it has one.
    pub fill: Option<Color>,
}

/// A field to add.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewField {
    /// The page.
    pub page: PageIndex,
    /// Where on the page.
    pub rect: Rect,
    /// Its name. A radio button with the name of an existing group joins it; other names that
    /// are taken get a number.
    pub name: String,
    /// What to call it for people.
    pub label: Option<String>,
    /// What to add. Buttons and signatures can't be added.
    pub kind: FieldKind,
    /// For a radio button: the value that turns it on.
    pub state: Option<String>,
    /// How it looks.
    pub style: FieldStyle,
}

/// Changes to a field; `None` leaves a property as it is.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldChanges {
    /// New name, without the names of the groups it is in.
    pub name: Option<String>,
    /// New name for people; empty for none.
    pub label: Option<String>,
    /// New settings. Must be the same kind of field.
    pub kind: Option<FieldKind>,
    /// New default value.
    pub default: Option<Vec<String>>,
    /// Whether it must be filled in.
    pub required: Option<bool>,
    /// Whether it can't be filled in.
    pub read_only: Option<bool>,
    /// New format.
    pub format: Option<FieldFormat>,
    /// New look.
    pub style: Option<FieldStyle>,
}

/// A value for a field.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldValue {
    /// The field's id.
    pub id: String,
    /// The value, as in [`FormField::value`].
    pub value: Vec<String>,
}

/// A new place for a widget.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetPlace {
    /// The widget's id.
    pub id: String,
    /// Where it goes on its page.
    pub rect: Rect,
}

/// Values by field name, as they are exchanged with other programs.
pub type FormData = Vec<(String, Vec<String>)>;

/// A change to a document's form.
#[derive(Debug, Clone, PartialEq)]
pub enum FormOp {
    /// Fills in fields, then works out the calculated ones. Fails with
    /// [`crate::EngineError::InvalidValue`] when a value doesn't fit its field.
    Fill(Vec<FieldValue>),
    /// Fills in fields by name. Names that the form doesn't have are skipped, and values that
    /// don't fit their field are kept as they are.
    Import(FormData),
    /// Puts back the default values of some fields, or of all.
    Reset(Option<Vec<String>>),
    /// Empties some fields, or all that can be filled in.
    Clear(Option<Vec<String>>),
    /// Adds fields.
    Add(Vec<NewField>),
    /// Changes a field.
    Update {
        /// Its id.
        id: String,
        /// What to change.
        changes: FieldChanges,
    },
    /// Changes the value that turns on a radio button or checkbox.
    SetState {
        /// The widget's id.
        widget: String,
        /// The value.
        state: String,
    },
    /// Moves and resizes widgets.
    Place(Vec<WidgetPlace>),
    /// Removes widgets, and the fields that have none left.
    Delete(Vec<String>),
    /// Draws some fields, or all but signatures, onto their pages and removes them.
    Flatten(Option<Vec<String>>),
}

/// File formats for form data.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormDataFormat {
    /// Forms Data Format, a relative of PDF.
    Fdf,
    /// Its XML version.
    Xfdf,
    /// An object with a value for each field.
    Json,
    /// A row of names and a row of values.
    Csv,
}

/// A filled copy to make.
#[derive(Debug, Clone, PartialEq)]
pub struct FilledCopy {
    /// The values.
    pub data: FormData,
    /// The new file.
    pub target: PathBuf,
}
