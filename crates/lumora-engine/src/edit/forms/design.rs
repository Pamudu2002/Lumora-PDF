//! Designing forms: adding, changing, moving and deleting fields.

use std::collections::BTreeSet;
use std::mem::discriminant;

use lopdf::{Dictionary, Object, ObjectId, dictionary, text_string};

use super::look::Look;
use super::tree::{self, Field, Kind};
use super::{Editor, rect_of, script};
use crate::content::Rect;
use crate::edit::appearance::numbers;
use crate::edit::geometry::PageGeometry;
use crate::edit::ops::invalid;
use crate::edit::store::{ObjectStore, is_name};
use crate::error::EngineError;
use crate::form::{FieldChanges, FieldFormat, FieldKind, FieldOption, NewField, WidgetPlace};
use crate::types::PageIndex;

/// Smallest side of a field, in points.
const MIN_SIDE: f32 = 3.0;
/// Fields added at once.
const MAX_NEW: usize = 5_000;
/// Longest name.
const MAX_NAME: usize = 200;
/// Printed with the page.
const FLAG_PRINT: i64 = 1 << 2;

fn kind_name(kind: &FieldKind) -> Option<Kind> {
    Some(match kind {
        FieldKind::Text { .. } => Kind::Text,
        FieldKind::CheckBox => Kind::CheckBox,
        FieldKind::Radio => Kind::Radio,
        FieldKind::Dropdown { .. } => Kind::Dropdown,
        FieldKind::List { .. } => Kind::List,
        FieldKind::Button | FieldKind::Signature => return None,
    })
}

/// The flags of a kind of field, and all the flags that belong to its settings.
fn flags_of(kind: &FieldKind) -> (i64, i64) {
    let on = |set: bool, flag: i64| if set { flag } else { 0 };
    match kind {
        FieldKind::Text {
            multiline,
            password,
            comb,
            ..
        } => (
            on(*multiline, tree::MULTILINE) | on(*password, tree::PASSWORD) | on(*comb, tree::COMB),
            tree::MULTILINE | tree::PASSWORD | tree::COMB,
        ),
        FieldKind::Radio => (tree::RADIO | tree::NO_TOGGLE_TO_OFF, tree::RADIO),
        FieldKind::Dropdown { editable, .. } => (
            tree::COMBO | on(*editable, tree::EDITABLE),
            tree::COMBO | tree::EDITABLE,
        ),
        FieldKind::List { multiple, .. } => (on(*multiple, tree::MULTI_SELECT), tree::MULTI_SELECT),
        FieldKind::CheckBox | FieldKind::Button | FieldKind::Signature => (0, 0),
    }
}

fn check_kind(kind: &FieldKind) -> Result<(), EngineError> {
    match kind {
        FieldKind::Text {
            comb: true,
            multiline,
            password,
            max_length,
        } if *multiline || *password || max_length.is_none() => {
            Err(invalid("boxes for characters need a length and one line"))
        }
        FieldKind::Text {
            max_length: Some(0),
            ..
        } => Err(invalid("a field needs room for one character")),
        FieldKind::Dropdown { options, .. } | FieldKind::List { options, .. } => {
            let mut seen = BTreeSet::new();
            let fine = options
                .iter()
                .all(|option| !option.value.is_empty() && seen.insert(option.value.as_str()));
            fine.then_some(())
                .ok_or_else(|| invalid("choices need different values"))
        }
        _ => Ok(()),
    }
}

/// Writes the settings of a kind into a field's dictionary.
fn write_kind(dict: &mut Dictionary, kind: &FieldKind) {
    match kind {
        FieldKind::Text { max_length, .. } => match max_length {
            Some(length) => dict.set("MaxLen", i64::from(*length)),
            None => {
                dict.remove(b"MaxLen");
            }
        },
        FieldKind::Dropdown { options, .. } | FieldKind::List { options, .. } => {
            let entry = |FieldOption { value, label }: &FieldOption| {
                if value == label {
                    text_string(value)
                } else {
                    Object::Array(vec![text_string(value), text_string(label)])
                }
            };
            dict.set("Opt", options.iter().map(entry).collect::<Vec<_>>());
            dict.remove(b"TI");
        }
        _ => {}
    }
}

/// A name without the characters that have a meaning in names.
fn clean(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() || c == '.' { ' ' } else { c })
        .collect();
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").chars().take(MAX_NAME).collect()
}

/// `name`, or `name 2` and so on when it is taken.
fn unused(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let mut number = 2_u32;
    loop {
        let candidate = format!("{name} {number}");
        if !taken(&candidate) || number == u32::MAX {
            return candidate;
        }
        number += 1;
    }
}

fn check_rect(rect: &Rect) -> Result<(), EngineError> {
    if rect.is_finite() && rect.width >= MIN_SIDE && rect.height >= MIN_SIDE {
        Ok(())
    } else {
        Err(invalid("the field is too small"))
    }
}

impl Editor<'_> {
    fn geometry(&self, page: PageIndex) -> Result<PageGeometry, EngineError> {
        self.page_id(page)?;
        self.state
            .geometry(page)
            .ok_or_else(|| invalid("unknown page"))
    }

    pub(super) fn add(&mut self, fields: &[NewField]) -> Result<(), EngineError> {
        if fields.is_empty() || fields.len() > MAX_NEW {
            return Err(invalid("the number of new fields is out of range"));
        }
        let form = self.furnished_form()?;
        let mut names: BTreeSet<String> = self.tree.fields.iter().map(|f| f.name.clone()).collect();
        // The radio groups that can take more buttons, by name.
        let mut groups: Vec<(String, ObjectId, BTreeSet<String>)> = Vec::new();
        for field in self.tree.fields.iter().filter(|f| f.kind == Kind::Radio) {
            if let Some(id) = field.id()
                && self.draft.dict_at(id).is_some_and(|d| d.has(b"Kids"))
            {
                let states = tree::switch_states(&self.draft, field);
                let states = states.into_iter().map(|(value, _)| value).collect();
                groups.push((field.name.clone(), id, states));
            }
        }
        for new in fields {
            self.add_one(form, new, &mut names, &mut groups)?;
        }
        Ok(())
    }

    fn add_one(
        &mut self,
        form: ObjectId,
        new: &NewField,
        names: &mut BTreeSet<String>,
        groups: &mut Vec<(String, ObjectId, BTreeSet<String>)>,
    ) -> Result<(), EngineError> {
        let kind = kind_name(&new.kind).ok_or_else(|| invalid("this kind can't be added"))?;
        check_kind(&new.kind)?;
        check_rect(&new.rect)?;
        let page = self.page_id(new.page)?;
        let rect = self.geometry(new.page)?.rect_to_page(&new.rect);
        let turns = self.state.rotation(page).div_euclid(90).rem_euclid(4) as u8;
        let look = Look::of_style(&new.style, turns, kind);
        let size = (rect[2] - rect[0], rect[3] - rect[1]);

        let mut widget = dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "F" => FLAG_PRINT,
            "P" => Object::Reference(page),
            "Rect" => numbers(rect),
        };
        look.write(&mut widget, kind);

        let wanted = match clean(&new.name) {
            name if name.is_empty() => "Field".to_string(),
            name => name,
        };
        let group = groups
            .iter()
            .position(|(name, ..)| kind == Kind::Radio && *name == wanted);
        let field = |name: &str| {
            let (flags, _) = flags_of(&new.kind);
            let mut field = dictionary! {
                "FT" => match kind {
                    Kind::Text => "Tx",
                    Kind::CheckBox | Kind::Radio => "Btn",
                    _ => "Ch",
                },
                "T" => text_string(name),
            };
            if flags != 0 {
                field.set("Ff", flags);
            }
            if let Some(label) = new.label.as_ref().filter(|label| !label.trim().is_empty()) {
                field.set("TU", text_string(label));
            }
            write_kind(&mut field, &new.kind);
            field
        };

        if !kind.is_switch() {
            let name = unused(&wanted, |name| names.contains(name));
            widget.extend(&field(&name));
            names.insert(name);
            let id = self.draft.add(widget)?;
            self.list_field(form, id);
            self.change_annots(page, |annots| annots.push(Object::Reference(id)));
            // Drawn like any other field from here on.
            self.tree.fields.push(Field {
                name: String::new(),
                kind,
                flags: flags_of(&new.kind).0,
                nodes: vec![vec![id]],
                widgets: vec![vec![id]],
            });
            return self.redraw(self.tree.fields.len() - 1);
        }

        let states = group
            .and_then(|at| groups.get(at))
            .map(|(.., states)| states);
        let state = match (kind, clean(new.state.as_deref().unwrap_or_default())) {
            (Kind::CheckBox, state) if state.is_empty() => "Yes".to_string(),
            (_, state) if state.is_empty() => {
                let mut number = states.map_or(1, |states| states.len() + 1);
                while states.is_some_and(|s| s.contains(&format!("Option {number}"))) {
                    number += 1;
                }
                format!("Option {number}")
            }
            (_, state) if state == "Off" => return Err(invalid("a button needs another value")),
            (_, state) => unused(&state, |s| states.is_some_and(|states| states.contains(s))),
        };
        let round = kind == Kind::Radio;
        let on = self.draft.add(look.switch(size, round, true))?;
        let off = self.draft.add(look.switch(size, round, false))?;
        let mut both = Dictionary::new();
        both.set(state.as_bytes(), Object::Reference(on));
        both.set("Off", Object::Reference(off));
        widget.set("AP", dictionary! { "N" => both });
        widget.set("AS", "Off");

        let id = if kind == Kind::CheckBox {
            let name = unused(&wanted, |name| names.contains(name));
            widget.extend(&field(&name));
            names.insert(name);
            let id = self.draft.add(widget)?;
            self.list_field(form, id);
            id
        } else {
            let parent = if let Some((_, parent, states)) = group.and_then(|at| groups.get_mut(at))
            {
                states.insert(state);
                *parent
            } else {
                let name = unused(&wanted, |name| names.contains(name));
                let mut group = field(&name);
                group.set("Kids", Vec::<Object>::new());
                let parent = self.draft.add(group)?;
                self.list_field(form, parent);
                names.insert(name.clone());
                // Later buttons with the wanted name join this group, whatever it is called now.
                groups.retain(|(known, ..)| *known != wanted);
                groups.push((wanted, parent, BTreeSet::from([state])));
                parent
            };
            widget.set("Parent", Object::Reference(parent));
            let id = self.draft.add(widget)?;
            let mut kids = self
                .draft
                .dict_at(parent)
                .map(|dict| self.draft.array(dict, b"Kids").to_vec())
                .unwrap_or_default();
            kids.push(Object::Reference(id));
            self.draft.change(parent, |dict| dict.set("Kids", kids));
            id
        };
        self.change_annots(page, |annots| annots.push(Object::Reference(id)));
        self.touched.insert(id);
        Ok(())
    }

    fn change_nodes(&mut self, field: &Field, change: impl Fn(&mut Dictionary)) {
        for id in field.nodes.iter().filter_map(|node| node.last()) {
            self.draft.change(*id, &change);
        }
    }

    /// Marks all places of a field as changed.
    fn touch(&mut self, field: &Field) {
        self.touched
            .extend(field.widgets.iter().filter_map(|w| w.last()));
        self.touched
            .extend(field.id().filter(|_| field.widgets.is_empty()));
    }

    pub(super) fn update(&mut self, id: &str, changes: FieldChanges) -> Result<(), EngineError> {
        let at = self.find(id)?;
        let form = self.furnished_form()?;
        let mut field = self.field(at)?;
        if self
            .tree
            .loose
            .contains(&field.node().first().copied().unwrap_or_default())
        {
            self.list_field(form, field.node()[0]);
        }
        let mut redraw = false;

        if let Some(name) = &changes.name {
            let name = clean(name);
            if name.is_empty() {
                return Err(invalid("a field needs a name"));
            }
            let full = match field.name.rsplit_once('.') {
                Some((group, _)) => format!("{group}.{name}"),
                None => name.clone(),
            };
            let others = self.tree.fields.iter().enumerate();
            if others.into_iter().any(|(i, f)| i != at && f.name == full) {
                return Err(invalid("another field has this name"));
            }
            self.change_nodes(&field, |dict| dict.set("T", text_string(&name)));
        }
        if let Some(label) = &changes.label {
            self.change_nodes(&field, |dict| {
                if label.trim().is_empty() {
                    dict.remove(b"TU");
                } else {
                    dict.set("TU", text_string(label.trim()));
                }
            });
        }

        let mut flags = field.flags;
        let mut set = |flag: i64, on: Option<bool>| match on {
            Some(true) => flags |= flag,
            Some(false) => flags &= !flag,
            None => {}
        };
        set(tree::REQUIRED, changes.required);
        set(tree::READ_ONLY, changes.read_only);
        if let Some(kind) = &changes.kind {
            if discriminant(kind) != discriminant(&super::kind_of(&self.draft, &field)) {
                return Err(invalid("a field can't become another kind"));
            }
            check_kind(kind)?;
            let (on, all) = flags_of(kind);
            flags = flags & !all | on;
            self.change_nodes(&field, |dict| write_kind(dict, kind));
            redraw = field.kind.is_written();
        }
        if flags != field.flags {
            self.change_nodes(&field, |dict| dict.set("Ff", flags));
            field.flags = flags;
            if let Some(kept) = self.tree.fields.get_mut(at) {
                kept.flags = flags;
            }
        }
        if let Some(format) = &changes.format {
            self.write_format(&field, format)?;
            redraw = true;
        }
        if let Some(default) = &changes.default {
            self.write_default(&field, default)?;
        }
        if let Some(style) = &changes.style {
            if !(0.0..=400.0).contains(&style.font_size) {
                return Err(invalid("the text size is out of range"));
            }
            for chain in &field.widgets {
                let Some(widget) = chain.last() else {
                    continue;
                };
                let look = self.look(chain, field.kind).restyled(style, field.kind);
                self.draft
                    .change(*widget, |dict| look.write(dict, field.kind));
            }
            if field.kind.is_switch() {
                self.redraw_switch(&field, true)?;
            }
            redraw |= field.kind.is_written();
        }
        if redraw {
            self.redraw(at)?;
        }
        self.touch(&field);
        Ok(())
    }

    /// Writes the scripts that other programs use to format a field.
    fn write_format(&mut self, field: &Field, format: &FieldFormat) -> Result<(), EngineError> {
        if !matches!(field.kind, Kind::Text | Kind::Dropdown) {
            return Err(invalid("this kind of field has no format"));
        }
        let mut actions = tree::inherited(&self.draft, field.node(), b"AA")
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        actions.remove(b"F");
        actions.remove(b"K");
        if let Some((shown, typed)) = script::written(format) {
            for (key, script) in [("F", shown), ("K", typed)] {
                if !script.is_empty() {
                    actions.set(
                        key,
                        dictionary! {
                            "S" => "JavaScript",
                            "JS" => text_string(&script),
                        },
                    );
                }
            }
        }
        self.change_nodes(field, |dict| {
            if actions.is_empty() {
                dict.remove(b"AA");
            } else {
                dict.set("AA", actions.clone());
            }
        });
        Ok(())
    }

    pub(super) fn set_state(&mut self, widget: &str, state: &str) -> Result<(), EngineError> {
        let (at, which, id) = self.find_widget(widget)?;
        let field = self.field(at)?;
        let state = clean(state);
        if !field.kind.is_switch() || state.is_empty() || state == "Off" {
            return Err(invalid("this value can't be used"));
        }
        let states = tree::switch_states(&self.draft, &field);
        let Some((old, name)) = states.get(which).cloned() else {
            return Err(invalid("unknown form field"));
        };
        if old == state {
            return Ok(());
        }
        let taken = |(i, (value, name)): (usize, &(String, Vec<u8>))| {
            i != which && (*value == state || tree::name_text(name) == state)
        };
        if states.iter().enumerate().any(taken) {
            return Err(invalid("another button has this value"));
        }
        self.open_form()?;
        self.redraw_switch(&field, false)?;
        let looks = self
            .draft
            .dict_at(id)
            .and_then(|dict| self.draft.entry_dict(dict, b"AP"))
            .cloned()
            .unwrap_or_default();
        let mut renamed = Dictionary::new();
        for (key, looks) in &looks {
            match self.draft.resolve(looks) {
                Object::Dictionary(states) => {
                    let mut states = states.clone();
                    if let Some(look) = states.remove(&name) {
                        states.set(state.as_bytes(), look);
                    }
                    renamed.set(key.as_slice(), states);
                }
                _ => renamed.set(key.as_slice(), looks.clone()),
            }
        }
        let new_name = || Object::Name(state.as_bytes().to_vec());
        self.draft.change(id, |dict| {
            dict.set("AP", renamed);
            if is_name(dict, b"AS", &name) {
                dict.set("AS", new_name());
            }
        });
        // The list of values, if there is one, no longer applies: names do.
        self.change_nodes(&field, |dict| {
            dict.remove(b"Opt");
            for key in ["V", "DV"] {
                if is_name(dict, key.as_bytes(), &name) {
                    dict.set(key, new_name());
                }
            }
        });
        self.touched.insert(id);
        Ok(())
    }

    pub(super) fn place(&mut self, places: &[WidgetPlace]) -> Result<(), EngineError> {
        self.open_form()?;
        let mut resized = BTreeSet::new();
        for WidgetPlace { id, rect } in places {
            let (at, _, id) = self.find_widget(id)?;
            check_rect(rect)?;
            let Some((page, _)) = self.tree.places.get(&id).copied() else {
                return Err(invalid("the field isn't on a page"));
            };
            let new = self.geometry(page)?.rect_to_page(rect);
            let old = rect_of(&self.draft, id);
            let same = |a: f64, b: f64| (a - b).abs() < 0.01;
            let same_size = old.is_some_and(|old| {
                same(old[2] - old[0], new[2] - new[0]) && same(old[3] - old[1], new[3] - new[1])
            });
            if !same_size {
                resized.insert(at);
            }
            self.draft.change(id, |dict| dict.set("Rect", numbers(new)));
            self.touched.insert(id);
        }
        for at in resized {
            let field = self.field(at)?;
            if field.kind.is_switch() {
                self.redraw_switch(&field, true)?;
            } else {
                self.redraw(at)?;
            }
        }
        Ok(())
    }

    pub(super) fn delete(&mut self, widgets: &[String]) -> Result<(), EngineError> {
        let mut gone = BTreeSet::new();
        for id in widgets {
            let (at, _, id) = self.find_widget(id)?;
            let field = self.field(at)?;
            let signed = field.kind == Kind::Signature
                && tree::inherited(&self.draft, field.node(), b"V").is_some();
            if signed {
                return Err(EngineError::NotEditable("the signature is signed".into()));
            }
            gone.insert(id);
        }
        if gone.is_empty() {
            return Ok(());
        }
        self.open_form()?;
        self.remove_widgets(&gone);
        Ok(())
    }

    /// Takes widgets off their pages and out of the form, with the fields that have none left.
    pub(super) fn remove_widgets(&mut self, gone: &BTreeSet<ObjectId>) {
        let pages: BTreeSet<PageIndex> = gone
            .iter()
            .filter_map(|id| self.tree.places.get(id).map(|(page, _)| *page))
            .collect();
        let is_gone = |removed: &BTreeSet<ObjectId>, entry: &Object| {
            entry.as_reference().is_ok_and(|id| removed.contains(&id))
        };
        for page in pages {
            if let Some(page) = self.state.page_id(page) {
                self.change_annots(page, |annots| annots.retain(|entry| !is_gone(gone, entry)));
            }
        }
        // From each widget up, as far as nothing else is left in the group.
        let mut removed = gone.clone();
        let chains: Vec<Vec<ObjectId>> = self
            .tree
            .fields
            .iter()
            .flat_map(|field| &field.widgets)
            .filter(|chain| chain.last().is_some_and(|id| gone.contains(id)))
            .cloned()
            .collect();
        for chain in chains {
            for pair in chain.windows(2).rev() {
                let [parent, child] = pair else {
                    continue;
                };
                if !removed.contains(child) {
                    break;
                }
                let kids: Vec<Object> = self
                    .draft
                    .dict_at(*parent)
                    .map(|dict| self.draft.array(dict, b"Kids").to_vec())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|kid| !is_gone(&removed, kid))
                    .collect();
                if kids.is_empty() {
                    removed.insert(*parent);
                } else {
                    self.draft.change(*parent, |dict| dict.set("Kids", kids));
                }
            }
        }
        if let Some(form) = self
            .draft
            .dict_at(self.root)
            .and_then(|catalog| catalog.get(b"AcroForm").ok()?.as_reference().ok())
        {
            for key in ["Fields", "CO"] {
                let Some(dict) = self.draft.dict_at(form).filter(|d| d.has(key.as_bytes())) else {
                    continue;
                };
                let mut entries = self.draft.array(dict, key.as_bytes()).to_vec();
                entries.retain(|entry| !is_gone(&removed, entry));
                self.draft.change(form, |dict| dict.set(key, entries));
            }
        }
        for id in removed {
            // Looks made since the last save would be left in the file without a use.
            let look = super::look_of(&self.draft, id).filter(|look| {
                !self.state.base.contains_key(look)
                    && self.uses.get(look).is_none_or(|uses| *uses < 2)
            });
            if let Some(look) = look {
                self.draft.set(look, Object::Null);
            }
            self.draft.set(id, Object::Null);
            self.touched.insert(id);
        }
    }
}
