//! Reads what a document's pages draw: how large each picture is shown, and which characters of
//! each font are used.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use super::super::store::{ObjectStore, is_name};

/// Forms inside forms that are followed.
const MAX_DEPTH: usize = 16;
/// Drawing operations read before giving up.
const MAX_OPERATIONS: usize = 50_000_000;
/// Largest content stream read, in bytes.
const MAX_CONTENT: usize = 256 * 1024 * 1024;

type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `a`, then `b`.
fn then(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// What was found.
#[derive(Default)]
pub(super) struct Usage {
    /// Largest width and height each picture is shown at, in points.
    pub pictures: BTreeMap<ObjectId, (f64, f64)>,
    /// Pictures shown in ways whose size isn't known.
    pub unsized_pictures: BTreeSet<ObjectId>,
    /// The bytes of text shown with each font.
    pub text: BTreeMap<ObjectId, Vec<Vec<u8>>>,
    /// Bytes of text kept, by font, to not keep the same line over and over.
    seen_text: BTreeMap<ObjectId, BTreeSet<Vec<u8>>>,
    /// False when something couldn't be read, so characters may be missing above.
    pub complete: bool,
    operations: usize,
}

impl Usage {
    fn show_text(&mut self, font: Option<ObjectId>, text: &Object) {
        let Some(font) = font else {
            // Drawn with a font that isn't an object of its own; nothing to reduce.
            return;
        };
        if let Ok(bytes) = text.as_str()
            && self
                .seen_text
                .entry(font)
                .or_default()
                .insert(bytes.to_vec())
        {
            self.text.entry(font).or_default().push(bytes.to_vec());
        }
    }

    fn show_picture(&mut self, id: ObjectId, matrix: Option<Matrix>) {
        let Some(m) = matrix else {
            self.unsized_pictures.insert(id);
            return;
        };
        let (w, h) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
        if !(w.is_finite() && h.is_finite()) {
            self.unsized_pictures.insert(id);
            return;
        }
        let largest = self.pictures.entry(id).or_insert((0.0, 0.0));
        *largest = (largest.0.max(w), largest.1.max(h));
    }
}

#[derive(Clone, Copy)]
struct State {
    matrix: Option<Matrix>,
    font: Option<ObjectId>,
}

struct Scanner<'d> {
    document: &'d Document,
    /// Stands in for missing resources.
    nothing: &'d Dictionary,
    usage: Usage,
    /// Forms with the scale they were read at, to not read them again for a smaller one.
    forms: HashMap<ObjectId, Vec<Option<Matrix>>>,
    /// Patterns and fonts whose own drawings were read.
    read: BTreeSet<ObjectId>,
}

/// Reads everything the pages draw.
pub(super) fn scan(document: &Document, pages: &[ObjectId]) -> Usage {
    let nothing = Dictionary::new();
    let mut scanner = Scanner {
        document,
        nothing: &nothing,
        usage: Usage {
            complete: true,
            ..Usage::default()
        },
        forms: HashMap::new(),
        read: BTreeSet::new(),
    };
    for page in pages {
        scanner.page(*page);
    }
    scanner.usage
}

impl<'d> Scanner<'d> {
    fn page(&mut self, id: ObjectId) {
        let document = self.document;
        let Some(page) = document.dict_at(id) else {
            return;
        };
        let resources = document
            .inherited(id, b"Resources")
            .and_then(|r| r.as_dict().ok())
            .unwrap_or(self.nothing);
        // A page's streams are read as one: operators can be split between them.
        let mut content = Vec::new();
        let contents = match page.get(b"Contents").map(|c| document.resolve(c)) {
            Ok(Object::Array(parts)) => parts.iter().map(|p| document.resolve(p)).collect(),
            Ok(one) => vec![one],
            Err(_) => Vec::new(),
        };
        for part in contents {
            if let Object::Stream(stream) = part {
                match plain(stream) {
                    Some(bytes) => {
                        content.extend(bytes);
                        content.push(b'\n');
                    }
                    None => self.usage.complete = false,
                }
            }
        }
        let units = document
            .entry(page, b"UserUnit")
            .as_float_f64()
            .unwrap_or(1.0)
            .max(0.01);
        let base = [units, 0.0, 0.0, units, 0.0, 0.0];
        self.content(&content, resources, Some(base), 0);
        for annotation in document.array(page, b"Annots") {
            if let Ok(annotation) = document.resolve(annotation).as_dict() {
                self.annotation(annotation, resources);
            }
        }
    }

    /// Reads every state of an annotation's appearance.
    fn annotation(&mut self, annotation: &'d Dictionary, resources: &'d Dictionary) {
        let document = self.document;
        let Some(appearance) = document.entry_dict(annotation, b"AP") else {
            return;
        };
        for (_, state) in appearance {
            let states: Vec<&Object> = match document.resolve(state) {
                Object::Dictionary(states) => states.iter().map(|(_, s)| s).collect(),
                _ => vec![state],
            };
            for state in states {
                // How far it is stretched to its rectangle isn't worked out.
                self.form(state, resources, None, 1);
            }
        }
    }

    fn form(
        &mut self,
        object: &'d Object,
        resources: &'d Dictionary,
        matrix: Option<Matrix>,
        depth: usize,
    ) {
        let Object::Stream(form) = self.document.resolve(object) else {
            return;
        };
        if depth > MAX_DEPTH {
            self.usage.complete = false;
            return;
        }
        let matrix = matrix.map(|m| then(self.matrix(&form.dict), m));
        if let Ok(id) = object.as_reference() {
            let before = self.forms.entry(id).or_default();
            let scale = |m: &Matrix| (m[0].hypot(m[1]), m[2].hypot(m[3]));
            let known = before.iter().any(|earlier| match (earlier, &matrix) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    let (a, b) = (scale(a), scale(b));
                    a.0 >= b.0 && a.1 >= b.1
                }
                _ => false,
            });
            if known {
                return;
            }
            before.push(matrix);
        }
        let own = self.document.entry_dict(&form.dict, b"Resources");
        match plain(form) {
            Some(content) => self.content(&content, own.unwrap_or(resources), matrix, depth + 1),
            None => self.usage.complete = false,
        }
    }

    fn matrix(&self, dict: &Dictionary) -> Matrix {
        let numbers: Vec<f64> = self
            .document
            .array(dict, b"Matrix")
            .iter()
            .filter_map(|n| self.document.resolve(n).as_float_f64().ok())
            .collect();
        numbers.try_into().unwrap_or(IDENTITY)
    }

    /// Reads patterns and hand-drawn fonts, wherever they are used from.
    fn extras(&mut self, resources: &'d Dictionary, depth: usize) {
        let document = self.document;
        for (_, pattern) in document
            .entry_dict(resources, b"Pattern")
            .into_iter()
            .flatten()
        {
            if let Ok(id) = pattern.as_reference()
                && self.read.insert(id)
            {
                self.form(pattern, resources, None, depth + 1);
            }
        }
        for (_, object) in document
            .entry_dict(resources, b"Font")
            .into_iter()
            .flatten()
        {
            let Ok(font) = document.resolve(object).as_dict() else {
                continue;
            };
            if !is_name(font, b"Subtype", b"Type3")
                || object.as_reference().is_ok_and(|id| !self.read.insert(id))
            {
                continue;
            }
            let own = document.entry_dict(font, b"Resources").unwrap_or(resources);
            for (_, glyph) in document
                .entry_dict(font, b"CharProcs")
                .into_iter()
                .flatten()
            {
                self.form(glyph, own, None, depth + 1);
            }
        }
        // Soft masks are drawn by a graphics state.
        for (_, state) in document
            .entry_dict(resources, b"ExtGState")
            .into_iter()
            .flatten()
        {
            if let Some(mask) = document
                .resolve(state)
                .as_dict()
                .ok()
                .and_then(|state| document.entry_dict(state, b"SMask"))
                && let Ok(group) = mask.get(b"G")
            {
                self.form(group, resources, None, depth + 1);
            }
        }
    }

    fn content(
        &mut self,
        bytes: &[u8],
        resources: &'d Dictionary,
        matrix: Option<Matrix>,
        depth: usize,
    ) {
        let document = self.document;
        if depth > MAX_DEPTH {
            self.usage.complete = false;
            return;
        }
        self.extras(resources, depth);
        let Ok(content) = Content::decode(bytes) else {
            self.usage.complete = false;
            return;
        };
        let named = |kind: &[u8], name: Option<&Object>| -> Option<&'d Object> {
            let name = name?.as_name().ok()?;
            document.entry_dict(resources, kind)?.get(name).ok()
        };
        let mut state = State { matrix, font: None };
        let mut stack = Vec::new();
        self.usage.operations += content.operations.len();
        if self.usage.operations > MAX_OPERATIONS {
            self.usage.complete = false;
            return;
        }
        for operation in &content.operations {
            let operands = &operation.operands;
            match operation.operator.as_str() {
                "q" => stack.push(state),
                "Q" => state = stack.pop().unwrap_or(state),
                "cm" => {
                    let numbers: Vec<f64> = operands
                        .iter()
                        .filter_map(|n| n.as_float_f64().ok())
                        .collect();
                    if let Ok(change) = Matrix::try_from(numbers) {
                        state.matrix = state.matrix.map(|m| then(change, m));
                    }
                }
                "Tf" => {
                    state.font =
                        named(b"Font", operands.first()).and_then(|f| f.as_reference().ok());
                }
                "gs" => {
                    let font = named(b"ExtGState", operands.first())
                        .and_then(|g| document.resolve(g).as_dict().ok())
                        .and_then(|g| document.array(g, b"Font").first());
                    if let Some(font) = font {
                        state.font = font.as_reference().ok();
                    }
                }
                "Tj" | "'" | "\"" => {
                    if let Some(text) = operands.last() {
                        self.usage.show_text(state.font, text);
                    }
                }
                "TJ" => {
                    for text in operands
                        .first()
                        .and_then(|o| o.as_array().ok())
                        .into_iter()
                        .flatten()
                    {
                        self.usage.show_text(state.font, text);
                    }
                }
                "Do" => {
                    let Some(object) = named(b"XObject", operands.first()) else {
                        continue;
                    };
                    let Object::Stream(stream) = document.resolve(object) else {
                        continue;
                    };
                    if is_name(&stream.dict, b"Subtype", b"Image") {
                        if let Ok(id) = object.as_reference() {
                            self.usage.show_picture(id, state.matrix);
                        }
                    } else {
                        self.form(object, resources, state.matrix, depth);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The data of a stream without its filters.
pub(super) fn plain(stream: &Stream) -> Option<Vec<u8>> {
    if stream.dict.has(b"Filter") {
        stream.decompressed_content_with_limit(MAX_CONTENT).ok()
    } else {
        Some(stream.content.clone())
    }
}
