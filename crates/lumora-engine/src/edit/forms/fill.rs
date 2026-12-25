//! Values: filling in, resetting, and working out the calculated ones.

use std::cell::Cell;
use std::collections::BTreeSet;

use lopdf::{Dictionary, Object, ObjectId, text_string};

use super::tree::{self, Field, Kind};
use super::{Editor, format};
use crate::edit::ops::invalid;
use crate::edit::store::ObjectStore;
use crate::error::EngineError;
use crate::form::{FieldValue, FormData};

/// Longest value accepted.
const MAX_VALUE: usize = 65_536;

/// Where a value comes from, which decides what happens when it doesn't fit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// Typed by the user: refused when it doesn't fit.
    Typed,
    /// From other data, in which numbers are written plainly: kept even if it doesn't fit.
    Data,
    /// Already checked, or worked out.
    Trusted,
}

fn is_yes(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    matches!(
        text.as_str(),
        "true" | "yes" | "on" | "1" | "x" | "y" | "checked"
    )
}

fn is_no(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    matches!(
        text.as_str(),
        "" | "false" | "no" | "off" | "0" | "n" | "unchecked"
    )
}

impl Editor<'_> {
    /// The values a field ends up with; `None` when these don't fit.
    fn fitted(&self, field: &Field, values: &[String], origin: Origin) -> Option<Vec<String>> {
        if values.iter().any(|v| v.len() > MAX_VALUE) {
            return None;
        }
        let given = || values.first().map_or("", String::as_str);
        match field.kind {
            Kind::Button | Kind::Signature => None,
            Kind::CheckBox | Kind::Radio => {
                let states = tree::switch_states(&self.draft, field);
                let value = given();
                let found = states
                    .iter()
                    .find(|(state, name)| state == value || tree::name_text(name) == value);
                if let Some((state, _)) = found {
                    return Some(vec![state.clone()]);
                }
                if value.is_empty() || (origin == Origin::Data && is_no(value)) || value == "Off" {
                    return Some(Vec::new());
                }
                let first = states.first().filter(|_| {
                    origin == Origin::Data && field.kind == Kind::CheckBox && is_yes(value)
                });
                first.map(|(state, _)| vec![state.clone()])
            }
            Kind::List | Kind::Dropdown => {
                let options = tree::options(&self.draft, field.node());
                let find = |text: &str| {
                    let by_value = options.iter().find(|(value, _)| value == text);
                    by_value
                        .or_else(|| options.iter().find(|(_, label)| label == text))
                        .map(|(value, _)| value.clone())
                };
                if field.kind == Kind::Dropdown {
                    let text = given();
                    if text.is_empty() {
                        return Some(Vec::new());
                    }
                    return find(text)
                        .or_else(|| {
                            let free = field.flags & tree::EDITABLE != 0;
                            free.then(|| self.formatted(field, text, origin))?
                        })
                        .or_else(|| (origin != Origin::Typed).then(|| text.to_string()))
                        .map(|value| vec![value]);
                }
                // Tables have one text for all the selected lines.
                let texts: Vec<&str> = values
                    .iter()
                    .flat_map(|v| v.split('\n'))
                    .filter(|v| !v.is_empty())
                    .collect();
                let found: Vec<String> = texts.iter().filter_map(|text| find(text)).collect();
                let too_many = found.len() > 1 && field.flags & tree::MULTI_SELECT == 0;
                if (found.len() < texts.len() || too_many) && origin == Origin::Typed {
                    return None;
                }
                // In the order of the list, each once.
                let mut chosen: Vec<String> = Vec::new();
                for (value, _) in &options {
                    if found.contains(value) && !chosen.contains(value) {
                        chosen.push(value.clone());
                    }
                }
                if too_many {
                    chosen.truncate(1);
                }
                Some(chosen)
            }
            Kind::Text => {
                let mut text = given().replace("\r\n", "\n").replace('\r', "\n");
                if field.flags & tree::MULTILINE == 0 {
                    text = text.replace('\n', " ");
                }
                let text = self.formatted(field, &text, origin)?;
                let limit = super::max_length(&self.draft, field);
                let too_long = limit.is_some_and(|limit| text.chars().count() > limit as usize);
                if too_long && origin == Origin::Typed {
                    return None;
                }
                Some(vec![text].into_iter().filter(|t| !t.is_empty()).collect())
            }
        }
    }

    fn formatted(&self, field: &Field, text: &str, origin: Origin) -> Option<String> {
        if origin == Origin::Trusted {
            return Some(text.to_string());
        }
        let rules = tree::rules(&self.draft, field);
        let accepted = |text: &str| format::accept(&rules.format, rules.range, text);
        if origin == Origin::Typed {
            return accepted(text);
        }
        let is_number = text.trim().parse::<f64>().is_ok_and(f64::is_finite);
        Some(if is_number && format::is_numeric(&rules.format) {
            text.trim().to_string()
        } else {
            accepted(text).unwrap_or_else(|| text.to_string())
        })
    }

    /// Writes the entry `key` (V or DV) of a field.
    fn write_value(&mut self, field: &Field, key: &str, values: &[String]) {
        let object = match field.kind {
            Kind::CheckBox | Kind::Radio => {
                let states = tree::switch_states(&self.draft, field);
                let on = values
                    .first()
                    .and_then(|v| states.iter().find(|(state, _)| state == v));
                Object::Name(on.map_or_else(|| b"Off".to_vec(), |(_, name)| name.clone()))
            }
            Kind::List if values.len() > 1 => {
                Object::Array(values.iter().map(|v| text_string(v)).collect())
            }
            _ => text_string(
                &values
                    .first()
                    .map_or("", String::as_str)
                    .replace('\n', "\r"),
            ),
        };
        for node in &field.nodes {
            if let Some(id) = node.last() {
                self.draft.change(*id, |dict| {
                    dict.set(key, object.clone());
                    if key == "V" {
                        // The same text with fonts and colors, which would be out of date.
                        dict.remove(b"RV");
                    }
                });
            }
        }
    }

    pub(super) fn write_default(
        &mut self,
        field: &Field,
        values: &[String],
    ) -> Result<(), EngineError> {
        let values = self
            .fitted(field, values, Origin::Typed)
            .ok_or_else(|| EngineError::InvalidValue(field.name.clone()))?;
        self.write_value(field, "DV", &values);
        Ok(())
    }

    /// Fills in a field. Returns whether that changed anything.
    fn set_value(
        &mut self,
        at: usize,
        values: &[String],
        origin: Origin,
    ) -> Result<bool, EngineError> {
        let field = self.field(at)?;
        let Some(values) = self.fitted(&field, values, origin) else {
            return match origin {
                Origin::Typed => Err(EngineError::InvalidValue(field.name)),
                _ => Ok(false),
            };
        };
        if values == tree::value(&self.draft, &field, b"V") {
            return Ok(false);
        }
        let form = self.open_form()?;
        self.adopt(form, &field);
        self.write_value(&field, "V", &values);
        if field.kind.is_switch() {
            self.redraw_switch(&field, false)?;
            let states = tree::switch_states(&self.draft, &field);
            for (chain, (value, name)) in field.widgets.iter().zip(states) {
                let Some(widget) = chain.last() else {
                    continue;
                };
                let on = values.first() == Some(&value);
                let name = if on { name } else { b"Off".to_vec() };
                self.draft
                    .change(*widget, |dict| dict.set("AS", Object::Name(name)));
                self.touched.insert(*widget);
            }
            // Hidden fields without widgets change too.
            self.touched
                .extend(field.id().filter(|_| field.widgets.is_empty()));
            return Ok(true);
        }
        if field.kind == Kind::List {
            let options = tree::options(&self.draft, field.node());
            let lines: Vec<Object> = options
                .iter()
                .enumerate()
                .filter(|(_, (value, _))| values.contains(value))
                .map(|(i, _)| Object::Integer(i as i64))
                .collect();
            for id in field.nodes.iter().filter_map(|node| node.last()) {
                self.draft.change(*id, |dict| dict.set("I", lines.clone()));
            }
        }
        self.redraw(at)?;
        self.touched
            .extend(field.id().filter(|_| field.widgets.is_empty()));
        Ok(true)
    }

    /// Lists a field in the form, if only its page did.
    fn adopt(&mut self, form: ObjectId, field: &Field) {
        for root in field.nodes.iter().filter_map(|node| node.first()) {
            if self.tree.loose.remove(root) {
                self.list_field(form, *root);
            }
        }
    }

    /// Adds a field to the top of the field tree.
    pub(super) fn list_field(&mut self, form: ObjectId, field: ObjectId) {
        let mut fields = self
            .draft
            .dict_at(form)
            .map(|dict| self.draft.array(dict, b"Fields").to_vec())
            .unwrap_or_default();
        let entry = Object::Reference(field);
        if !fields.contains(&entry) {
            fields.push(entry);
            self.draft.change(form, |dict| dict.set("Fields", fields));
        }
    }

    pub(super) fn fill(&mut self, values: Vec<FieldValue>) -> Result<(), EngineError> {
        for FieldValue { id, value } in values {
            let at = self.find(&id)?;
            let field = self.field(at)?;
            if field.flags & tree::READ_ONLY != 0 {
                return Err(EngineError::NotEditable("the field is read-only".into()));
            }
            self.set_value(at, &value, Origin::Typed)?;
        }
        self.calculate()
    }

    pub(super) fn import(&mut self, data: FormData) -> Result<(), EngineError> {
        for (name, values) in data {
            let Some(at) = self.tree.by_name(&name) else {
                continue;
            };
            self.set_value(at, &values, Origin::Data)?;
        }
        self.calculate()
    }

    /// The fields with these ids, or all that have a value of their own.
    fn chosen(&self, ids: Option<&[String]>) -> Result<Vec<usize>, EngineError> {
        match ids {
            Some(ids) => ids.iter().map(|id| self.find(id)).collect(),
            None => Ok((0..self.tree.fields.len())
                .filter(|at| {
                    let kind = self.tree.fields[*at].kind;
                    kind.is_written() || kind.is_switch()
                })
                .collect()),
        }
    }

    pub(super) fn reset(&mut self, ids: Option<&[String]>) -> Result<(), EngineError> {
        for at in self.chosen(ids)? {
            let field = self.field(at)?;
            let default = tree::value(&self.draft, &field, b"DV");
            self.set_value(at, &default, Origin::Trusted)?;
        }
        self.calculate()
    }

    pub(super) fn clear(&mut self, ids: Option<&[String]>) -> Result<(), EngineError> {
        for at in self.chosen(ids)? {
            let read_only = self.field(at)?.flags & tree::READ_ONLY != 0;
            if read_only && ids.is_some() {
                return Err(EngineError::NotEditable("the field is read-only".into()));
            }
            if !read_only {
                self.set_value(at, &[], Origin::Trusted)?;
            }
        }
        self.calculate()
    }

    /// The fields whose values are worked out, in the order the form asks for.
    fn calculated(&self) -> Vec<usize> {
        let listed = self
            .form_dict()
            .map(|form| self.draft.array(form, b"CO"))
            .unwrap_or_default();
        let mut order: Vec<usize> = Vec::new();
        let mut seen = BTreeSet::new();
        let by_id: std::collections::HashMap<ObjectId, usize> = self
            .tree
            .fields
            .iter()
            .enumerate()
            .flat_map(|(at, field)| {
                let ids = field.nodes.iter().chain(&field.widgets);
                ids.filter_map(move |chain| Some((*chain.last()?, at)))
            })
            .collect();
        let listed = listed
            .iter()
            .filter_map(|entry| by_id.get(&entry.as_reference().ok()?).copied());
        for at in listed.chain(0..self.tree.fields.len()) {
            if self.tree.fields[at].kind.is_written() && seen.insert(at) {
                order.push(at);
            }
        }
        order
    }

    /// Works out the values that depend on others. Does nothing when no value changed.
    fn calculate(&mut self) -> Result<(), EngineError> {
        if self.touched.is_empty() {
            return Ok(());
        }
        for at in self.calculated() {
            let field = self.field(at)?;
            let Some(calculation) = tree::rules(&self.draft, &field).calculation else {
                continue;
            };
            let (asked, filled) = (Cell::new(false), Cell::new(false));
            let result = calculation.run(&|name| {
                asked.set(true);
                let inside = format!("{name}.");
                let fields = self.tree.fields.iter();
                fields
                    .filter(|f| f.name == name || f.name.starts_with(&inside))
                    .map(|f| {
                        let value = tree::value(&self.draft, f, b"V");
                        filled.set(filled.get() || !value.is_empty());
                        let number = value.first().and_then(|v| format::stored_number(v));
                        number.unwrap_or(0.0)
                    })
                    .collect()
            });
            // An empty form stays empty instead of showing zeros.
            let value = if result.is_finite() && (filled.get() || !asked.get()) {
                vec![format::plain_number(result)]
            } else {
                Vec::new()
            };
            self.set_value(at, &value, Origin::Trusted)?;
        }
        Ok(())
    }

    /// Checks ids of fields that are about to be changed for good.
    pub(super) fn chosen_or_all(&self, ids: Option<&[String]>) -> Result<Vec<usize>, EngineError> {
        match ids {
            Some([]) => Err(invalid("no fields were given")),
            Some(ids) => ids.iter().map(|id| self.find(id)).collect(),
            None => Ok((0..self.tree.fields.len()).collect()),
        }
    }

    /// The form dictionary with what new fields need: fonts and a default look.
    pub(super) fn furnished_form(&mut self) -> Result<ObjectId, EngineError> {
        let form = self.open_form()?;
        let resources = self.draft.own_entry(form, "DR")?;
        let fonts = self.draft.own_entry(resources, "Font")?;
        self.draft.change(fonts, |fonts: &mut Dictionary| {
            for (name, font) in super::look::fonts() {
                if !fonts.has(name.as_bytes()) {
                    fonts.set(name, font);
                }
            }
        });
        self.draft.change(form, |form| {
            if !form.has(b"DA") {
                form.set("DA", Object::string_literal("/Helv 0 Tf 0 g"));
            }
            if !form.has(b"Fields") {
                form.set("Fields", Vec::<Object>::new());
            }
        });
        Ok(form)
    }
}
