//! Form data in the formats that other programs exchange: FDF, XFDF, JSON and CSV.

use std::fmt::Write;

use lopdf::{Dictionary, Object, dictionary, text_string};
use quick_xml::Reader;
use quick_xml::escape::escape;
use quick_xml::events::{BytesStart, Event};

use super::tree;
use crate::edit::ops::invalid;
use crate::edit::store::ObjectStore;
use crate::edit::xfdf::xml_text;
use crate::error::EngineError;
use crate::form::{FieldKind, Form, FormData, FormDataFormat};

/// Largest file accepted.
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Fields read from one file, and cells read from one table.
const MAX_VALUES: usize = 1_000_000;
/// Deepest nesting of groups.
const MAX_DEPTH: usize = 32;

/// A table with values: names in the first line, then a line for each filled copy.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormTable {
    /// The names.
    pub columns: Vec<String>,
    /// The lines of values. All have as many as there are names.
    pub rows: Vec<Vec<String>>,
}

impl FormTable {
    /// The values of one line, without the columns that have no name.
    pub fn data(&self, row: usize) -> FormData {
        let values = self.rows.get(row).into_iter().flatten();
        self.columns
            .iter()
            .zip(values)
            .filter(|(name, _)| !name.is_empty())
            .map(|(name, value)| (name.clone(), vec![value.clone()]))
            .collect()
    }
}

/// A field to write: its name, values, and whether the value is the name of a state.
struct Entry<'a> {
    name: &'a str,
    values: &'a [String],
    is_state: bool,
    is_list: bool,
}

fn entries(form: &Form) -> Vec<Entry<'_>> {
    let fields = form.fields.iter().filter(|field| {
        !matches!(field.kind, FieldKind::Button | FieldKind::Signature) && !field.name.is_empty()
    });
    fields
        .map(|field| Entry {
            name: &field.name,
            values: &field.value,
            is_state: matches!(field.kind, FieldKind::CheckBox | FieldKind::Radio),
            is_list: matches!(field.kind, FieldKind::List { multiple: true, .. }),
        })
        .collect()
}

/// Entries arranged in the groups their names say they are in.
#[derive(Default)]
struct Group<'a> {
    name: &'a str,
    entry: Option<&'a Entry<'a>>,
    children: Vec<Group<'a>>,
}

impl<'a> Group<'a> {
    fn of(entries: &'a [Entry<'a>]) -> Self {
        let mut root = Self::default();
        for entry in entries {
            let mut group = &mut root;
            for part in entry.name.splitn(MAX_DEPTH, '.') {
                // Groups are written one after the other, so only the last can continue.
                let known = group.children.last().is_some_and(|last| last.name == part);
                if !known {
                    group.children.push(Self {
                        name: part,
                        ..Self::default()
                    });
                }
                let Some(last) = group.children.last_mut() else {
                    break;
                };
                group = last;
            }
            group.entry = Some(entry);
        }
        root
    }

    fn fdf(&self) -> Object {
        let mut dict = dictionary! { "T" => text_string(self.name) };
        if let Some(entry) = self.entry {
            let first = entry.values.first().map_or("", String::as_str);
            let value = if entry.is_state {
                let state = if first.is_empty() { "Off" } else { first };
                Object::Name(state.as_bytes().to_vec())
            } else if entry.values.len() > 1 {
                Object::Array(entry.values.iter().map(|v| text_string(v)).collect())
            } else {
                text_string(&first.replace('\n', "\r"))
            };
            dict.set("V", value);
        }
        if !self.children.is_empty() {
            let kids: Vec<Object> = self.children.iter().map(Self::fdf).collect();
            dict.set("Kids", kids);
        }
        dict.into()
    }

    fn xfdf(&self, out: &mut String) {
        let _ = write!(out, "<field name=\"{}\">", escape(xml_text(self.name)));
        if let Some(entry) = self.entry {
            if entry.values.is_empty() {
                let empty = if entry.is_state { "Off" } else { "" };
                let _ = write!(out, "<value>{empty}</value>");
            }
            for value in entry.values {
                let _ = write!(out, "<value>{}</value>", escape(xml_text(value)));
            }
        }
        for child in &self.children {
            child.xfdf(out);
        }
        out.push_str("</field>\n");
    }
}

/// The values of a form as a file. `source` is the name of the PDF.
pub(crate) fn write(
    form: &Form,
    format: FormDataFormat,
    source: &str,
) -> Result<Vec<u8>, EngineError> {
    let entries = entries(form);
    let failed = |e: String| EngineError::Internal(format!("could not write the data: {e}"));
    Ok(match format {
        FormDataFormat::Fdf => {
            let groups = Group::of(&entries);
            let fields: Vec<Object> = groups.children.iter().map(Group::fdf).collect();
            let root = dictionary! {
                "FDF" => dictionary! {
                    "F" => text_string(source),
                    "Fields" => fields,
                },
            };
            let mut out = b"%FDF-1.2\n%\xe2\xe3\xcf\xd3\n1 0 obj\n".to_vec();
            lopdf::Writer::write_object(&mut out, &root.into())
                .map_err(|e| failed(e.to_string()))?;
            out.extend_from_slice(b"\nendobj\ntrailer\n<</Root 1 0 R>>\n%%EOF\n");
            out
        }
        FormDataFormat::Xfdf => {
            let mut out = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n",
            );
            let _ = writeln!(out, "<f href=\"{}\"/>\n<fields>", escape(xml_text(source)));
            for group in &Group::of(&entries).children {
                group.xfdf(&mut out);
            }
            out.push_str("</fields>\n</xfdf>\n");
            out.into_bytes()
        }
        FormDataFormat::Json => {
            let mut object = serde_json::Map::new();
            for entry in &entries {
                let value = if entry.is_list {
                    entry.values.to_vec().into()
                } else {
                    entry.values.first().cloned().unwrap_or_default().into()
                };
                object.insert(entry.name.to_string(), value);
            }
            let mut out = serde_json::to_vec_pretty(&object).map_err(|e| failed(e.to_string()))?;
            out.push(b'\n');
            out
        }
        FormDataFormat::Csv => {
            let names: Vec<&str> = entries.iter().map(|e| e.name).collect();
            let values: Vec<String> = entries.iter().map(|e| e.values.join("\n")).collect();
            // The mark makes spreadsheets read the file as Unicode.
            let mut out = String::from("\u{feff}");
            for line in [names, values.iter().map(String::as_str).collect()] {
                let cells: Vec<String> = line.into_iter().map(cell).collect();
                out.push_str(&cells.join(","));
                out.push_str("\r\n");
            }
            out.into_bytes()
        }
    })
}

/// A value as a cell of a table.
fn cell(value: &str) -> String {
    let quoted = value.contains(['"', ',', ';', '\t', '\n', '\r'])
        || value.starts_with(char::is_whitespace)
        || value.ends_with(char::is_whitespace);
    if quoted {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn check_size(bytes: &[u8]) -> Result<(), EngineError> {
    if bytes.len() > MAX_BYTES {
        return Err(invalid("the file is too big"));
    }
    Ok(())
}

/// Reads form data. The format is recognized by how the file starts; of a table, the first line of
/// values is taken.
pub fn parse_form_data(bytes: &[u8]) -> Result<FormData, EngineError> {
    check_size(bytes)?;
    let head = &bytes[..bytes.len().min(1024)];
    if let Some(at) = head.windows(5).position(|w| w == b"%FDF-") {
        return read_fdf(&bytes[at..]);
    }
    let text = decode(bytes);
    match text.trim_start().chars().next() {
        Some('<') => read_xfdf(&text),
        Some('{') => read_json(&text),
        _ => {
            let table = read_table(&text)?;
            if table.rows.is_empty() {
                return Err(invalid("the table has no values"));
            }
            Ok(table.data(0))
        }
    }
}

/// Reads a table of values from a CSV file.
pub fn parse_form_table(bytes: &[u8]) -> Result<FormTable, EngineError> {
    check_size(bytes)?;
    read_table(&decode(bytes))
}

/// Text in UTF-8 or UTF-16, or else in the encoding of older Windows programs.
fn decode(bytes: &[u8]) -> String {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = rest.as_chunks::<2>().0.iter().map(|pair| unit(*pair));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => {
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            std::str::from_utf8(bytes)
                .map_or_else(|_| crate::edit::metrics::decode(bytes), str::to_string)
        }
    }
}

struct FdfStore(lopdf::Document);

impl ObjectStore for FdfStore {
    fn object(&self, id: lopdf::ObjectId) -> Option<&Object> {
        self.0.objects.get(&id)
    }
}

fn read_fdf(bytes: &[u8]) -> Result<FormData, EngineError> {
    let damaged = || invalid("the form data is damaged");
    // FDF has the syntax of PDF, only without a table of its objects.
    let mut pdf = bytes.to_vec();
    pdf.splice(..5, *b"%PDF-");
    let document = crate::edit::parse(&pdf, None).map_err(|_| damaged())?;
    let store = FdfStore(document);
    let root = store
        .entry_dict(&store.0.trailer, b"Root")
        .filter(|root| root.has(b"FDF"))
        // Damaged trailers don't matter: there is only one such object.
        .or_else(|| {
            let mut dicts = store.0.objects.values().filter_map(|o| o.as_dict().ok());
            dicts.find(|dict| dict.has(b"FDF"))
        })
        .ok_or_else(damaged)?;
    let fdf = store.entry_dict(root, b"FDF").ok_or_else(damaged)?;
    let mut out = FormData::new();
    let mut queue: Vec<(String, &Dictionary, usize)> = Vec::new();
    for field in store.array(fdf, b"Fields").iter().rev() {
        if let Ok(dict) = store.resolve(field).as_dict() {
            queue.push((String::new(), dict, 0));
        }
    }
    let mut seen = 0;
    while let Some((group, dict, depth)) = queue.pop() {
        seen += 1;
        if seen > MAX_VALUES {
            break;
        }
        let part = store.text(dict, b"T").unwrap_or_default();
        let name = match (group.is_empty(), part.is_empty()) {
            (true, _) => part,
            (false, true) => group,
            (false, false) => format!("{group}.{part}"),
        };
        if let Ok(value) = dict.get(b"V") {
            let values = match store.resolve(value) {
                Object::Array(items) => items
                    .iter()
                    .filter_map(|o| tree::string(&store, o))
                    .collect(),
                Object::Name(name) if name == b"Off" => Vec::new(),
                other => tree::string(&store, other).into_iter().collect(),
            };
            out.push((name.clone(), values));
        }
        if depth < MAX_DEPTH {
            for kid in store.array(dict, b"Kids").iter().rev() {
                if let Ok(kid) = store.resolve(kid).as_dict() {
                    queue.push((name.clone(), kid, depth + 1));
                }
            }
        }
    }
    Ok(out)
}

fn read_xfdf(text: &str) -> Result<FormData, EngineError> {
    let name_of = |element: &BytesStart<'_>| -> String {
        element
            .attributes()
            .flatten()
            .find(|a| a.key.local_name().as_ref() == "name")
            .and_then(|a| Some(quick_xml::escape::unescape(&a.value).ok()?.into_owned()))
            .unwrap_or_default()
    };
    let mut reader = Reader::from_str(text);
    let mut out = FormData::new();
    // The open groups, and where the values of each are in `out`.
    let mut open: Vec<(String, Option<usize>)> = Vec::new();
    let mut value: Option<String> = None;
    let mut inside = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| invalid("the form data is damaged"))?;
        match event {
            Event::Eof => break,
            Event::Start(element) => match element.local_name().as_ref() {
                "fields" => inside = true,
                "field" if inside => {
                    if open.len() >= MAX_DEPTH || out.len() >= MAX_VALUES {
                        return Err(invalid("the form data is damaged"));
                    }
                    let part = name_of(&element);
                    let name = match open.last() {
                        Some((group, _)) => format!("{group}.{part}"),
                        None => part,
                    };
                    open.push((name, None));
                }
                "value" if !open.is_empty() => value = Some(String::new()),
                _ => {}
            },
            Event::Empty(element) => {
                if element.local_name().as_ref() == "value" {
                    keep(&mut out, &mut open, String::new());
                }
            }
            Event::Text(part) => {
                if let Some(value) = &mut value {
                    value.push_str(&part.xml10_content());
                }
            }
            Event::CData(part) => {
                if let Some(value) = &mut value {
                    value.push_str(&part.xml10_content());
                }
            }
            Event::GeneralRef(entity) => {
                if let Some(value) = &mut value {
                    value.push_str(&crate::edit::xfdf::entity(&entity));
                }
            }
            Event::End(element) => match element.local_name().as_ref() {
                "fields" => inside = false,
                "field" => {
                    open.pop();
                }
                "value" => {
                    if let Some(value) = value.take() {
                        keep(&mut out, &mut open, value);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    Ok(out)
}

/// Adds a value to the innermost open field.
fn keep(out: &mut FormData, open: &mut [(String, Option<usize>)], value: String) {
    let Some((name, at)) = open.last_mut() else {
        return;
    };
    let at = *at.get_or_insert_with(|| {
        out.push((name.clone(), Vec::new()));
        out.len() - 1
    });
    if let Some((_, values)) = out.get_mut(at) {
        values.push(value);
    }
}

fn read_json(text: &str) -> Result<FormData, EngineError> {
    use serde_json::Value;

    fn scalar(value: &Value) -> Option<String> {
        match value {
            Value::Null => Some(String::new()),
            Value::Bool(on) => Some(on.to_string()),
            Value::Number(number) => Some(number.to_string()),
            Value::String(text) => Some(text.clone()),
            Value::Array(_) | Value::Object(_) => None,
        }
    }
    fn collect(object: serde_json::Map<String, Value>, group: &str, out: &mut FormData) {
        for (key, value) in object {
            let name = if group.is_empty() {
                key
            } else {
                format!("{group}.{key}")
            };
            match value {
                // The parser limits how deep objects can be nested.
                Value::Object(inner) => collect(inner, &name, out),
                Value::Array(items) => out.push((name, items.iter().filter_map(scalar).collect())),
                other => out.push((name, scalar(&other).into_iter().collect())),
            }
        }
    }
    let object = serde_json::from_str(text).map_err(|_| invalid("the form data is damaged"))?;
    let mut out = FormData::new();
    collect(object, "", &mut out);
    Ok(out)
}

/// The character between the cells: the one found most often in the first line.
fn separator(text: &str) -> char {
    let mut counts = [(',', 0), (';', 0), ('\t', 0)];
    let mut quoted = false;
    for c in text.trim_start_matches(['\r', '\n']).chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' | '\r' if !quoted => break,
            c if !quoted => {
                for (candidate, count) in &mut counts {
                    *count += i32::from(*candidate == c);
                }
            }
            _ => {}
        }
    }
    // The first one wins a tie.
    let best = counts.iter().rev().max_by_key(|(_, count)| *count);
    best.map_or(',', |(c, _)| *c)
}

fn read_table(text: &str) -> Result<FormTable, EngineError> {
    let separator = separator(text);
    let mut lines: Vec<Vec<String>> = Vec::new();
    let mut line: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut cells = 0;
    let mut chars = text.chars().peekable();
    loop {
        let c = chars.next();
        match c {
            Some('"') if quoted => {
                if chars.next_if_eq(&'"').is_some() {
                    cell.push('"');
                } else {
                    quoted = false;
                }
            }
            Some(c) if quoted => cell.push(c),
            Some('"') if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            Some(c) if c != separator && c != '\n' && c != '\r' => cell.push(c),
            other => {
                cells += 1;
                if cells > MAX_VALUES {
                    return Err(invalid("the table is too big"));
                }
                line.push(std::mem::take(&mut cell).replace("\r\n", "\n"));
                if other == Some(separator) {
                    continue;
                }
                if other == Some('\r') {
                    chars.next_if_eq(&'\n');
                }
                let finished = std::mem::take(&mut line);
                if finished.iter().any(|cell| !cell.trim().is_empty()) {
                    lines.push(finished);
                }
                if other.is_none() {
                    break;
                }
            }
        }
    }
    let mut lines = lines.into_iter();
    let columns: Vec<String> = lines
        .next()
        .ok_or_else(|| invalid("the table is empty"))?
        .into_iter()
        .map(|name| name.trim().to_string())
        .collect();
    let rows = lines
        .map(|mut row| {
            row.resize(columns.len(), String::new());
            row
        })
        .collect();
    Ok(FormTable { columns, rows })
}
