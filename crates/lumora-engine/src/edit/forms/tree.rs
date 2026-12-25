//! Finding the fields of a form and looking up what they inherit.

use std::collections::{BTreeSet, HashMap};

use lopdf::{Dictionary, Object, ObjectId};

use super::script::Rules;
use crate::edit::store::{ObjectStore, is_name};

/// Fields and widgets read from one document.
const MAX_ENTRIES: usize = 50_000;
/// Deepest nesting of field groups.
const MAX_DEPTH: usize = 32;
/// Longest text read from a stream.
const MAX_SCRIPT: usize = 1 << 20;
/// Choices read from one list.
const MAX_OPTIONS: usize = 10_000;

pub(super) const READ_ONLY: i64 = 1;
pub(super) const REQUIRED: i64 = 1 << 1;
pub(super) const MULTILINE: i64 = 1 << 12;
pub(super) const PASSWORD: i64 = 1 << 13;
pub(super) const NO_TOGGLE_TO_OFF: i64 = 1 << 14;
pub(super) const RADIO: i64 = 1 << 15;
pub(super) const PUSH_BUTTON: i64 = 1 << 16;
pub(super) const COMBO: i64 = 1 << 17;
pub(super) const EDITABLE: i64 = 1 << 18;
pub(super) const MULTI_SELECT: i64 = 1 << 21;
pub(super) const COMB: i64 = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Text,
    CheckBox,
    Radio,
    Button,
    Dropdown,
    List,
    Signature,
}

impl Kind {
    fn of(field_type: &[u8], flags: i64) -> Option<Self> {
        Some(match field_type {
            b"Tx" => Self::Text,
            b"Btn" if flags & PUSH_BUTTON != 0 => Self::Button,
            b"Btn" if flags & RADIO != 0 => Self::Radio,
            b"Btn" => Self::CheckBox,
            b"Ch" if flags & COMBO != 0 => Self::Dropdown,
            b"Ch" => Self::List,
            b"Sig" => Self::Signature,
            _ => return None,
        })
    }

    /// True for fields that show their value as text.
    pub(super) fn is_written(self) -> bool {
        matches!(self, Self::Text | Self::Dropdown | Self::List)
    }

    /// True for fields that are on or off.
    pub(super) fn is_switch(self) -> bool {
        matches!(self, Self::CheckBox | Self::Radio)
    }
}

/// The objects from the root of the field tree down to one of them.
pub(super) type Chain = Vec<ObjectId>;

/// A field, together with any others of the same name, which share its value.
#[derive(Debug, Clone)]
pub(super) struct Field {
    pub name: String,
    pub kind: Kind,
    pub flags: i64,
    /// The dictionaries that hold its value.
    pub nodes: Vec<Chain>,
    /// Where it is shown. A field shown once can be its own widget.
    pub widgets: Vec<Chain>,
}

impl Field {
    pub(super) fn id(&self) -> Option<ObjectId> {
        self.nodes.first()?.last().copied()
    }

    pub(super) fn node(&self) -> &[ObjectId] {
        self.nodes.first().map_or(&[], Vec::as_slice)
    }
}

/// The fields of a document.
#[derive(Debug, Default)]
pub(super) struct Tree {
    pub fields: Vec<Field>,
    /// The position of each widget: its page, and where it is in the list of the page.
    pub places: HashMap<ObjectId, (u32, usize)>,
    /// Roots of fields that a page shows but the form doesn't list.
    pub loose: BTreeSet<ObjectId>,
}

struct Walk<'s, S> {
    store: &'s S,
    fields: Vec<Field>,
    known: HashMap<(String, Kind), usize>,
    seen: BTreeSet<ObjectId>,
}

/// The value of an entry that fields inherit from the groups they are in.
pub(super) fn inherited<'s>(
    store: &'s impl ObjectStore,
    chain: &[ObjectId],
    key: &[u8],
) -> Option<&'s Object> {
    chain.iter().rev().find_map(|id| {
        let value = store.resolve(store.dict_at(*id)?.get(key).ok()?);
        (!value.is_null()).then_some(value)
    })
}

fn is_named(dict: &Dictionary) -> bool {
    dict.has(b"T")
}

impl<S: ObjectStore> Walk<'_, S> {
    fn name(&self, chain: &[ObjectId]) -> String {
        let parts: Vec<String> = chain
            .iter()
            .filter_map(|id| self.store.text(self.store.dict_at(*id)?, b"T"))
            .collect();
        parts.join(".")
    }

    fn children(&self, id: ObjectId) -> Vec<ObjectId> {
        self.store
            .dict_at(id)
            .map(|dict| self.store.array(dict, b"Kids"))
            .unwrap_or_default()
            .iter()
            .filter_map(|kid| kid.as_reference().ok())
            .collect()
    }

    /// Reads a node of the tree and what is below it.
    fn visit(&mut self, chain: Chain) {
        let Some(id) = chain.last().copied() else {
            return;
        };
        if chain.len() > MAX_DEPTH || self.seen.len() > MAX_ENTRIES || !self.seen.insert(id) {
            return;
        }
        let Some(dict) = self.store.dict_at(id) else {
            return;
        };
        let below = |kid: ObjectId| {
            let mut chain = chain.clone();
            chain.push(kid);
            chain
        };
        let (named, widgets): (Vec<ObjectId>, Vec<ObjectId>) = self
            .children(id)
            .into_iter()
            .partition(|kid| self.store.dict_at(*kid).is_some_and(is_named));
        let mut places: Vec<Chain> = Vec::new();
        for widget in widgets {
            if self.store.dict_at(widget).is_some() && self.seen.insert(widget) {
                places.push(below(widget));
            }
        }
        if places.is_empty() && dict.has(b"Rect") {
            places.push(chain.clone());
        }
        if named.is_empty() || !places.is_empty() {
            self.add(chain.clone(), places);
        }
        for kid in named {
            self.visit(below(kid));
        }
    }

    fn add(&mut self, node: Chain, widgets: Vec<Chain>) {
        let flags = inherited(self.store, &node, b"Ff")
            .and_then(|o| o.as_float_f64().ok())
            .unwrap_or(0.0) as i64;
        let kind = inherited(self.store, &node, b"FT")
            // Some programs put the type on the widgets.
            .or_else(|| inherited(self.store, widgets.first()?, b"FT"))
            .and_then(|o| Kind::of(o.as_name().ok()?, flags));
        let Some(kind) = kind else {
            return;
        };
        let name = self.name(&node);
        if let Some(twin) = self
            .known
            .get(&(name.clone(), kind))
            .and_then(|i| self.fields.get_mut(*i))
        {
            twin.nodes.push(node);
            twin.widgets.extend(widgets);
            return;
        }
        self.known.insert((name.clone(), kind), self.fields.len());
        self.fields.push(Field {
            name,
            kind,
            flags,
            nodes: vec![node],
            widgets,
        });
    }

    /// From a widget that isn't in the tree up to its root.
    fn chain_above(&self, widget: ObjectId) -> Chain {
        let mut chain = vec![widget];
        while let Some(parent) = chain
            .last()
            .and_then(|id| {
                self.store
                    .dict_at(*id)?
                    .get(b"Parent")
                    .ok()?
                    .as_reference()
                    .ok()
            })
            .filter(|parent| !chain.contains(parent) && self.store.dict_at(*parent).is_some())
        {
            if chain.len() >= MAX_DEPTH {
                break;
            }
            chain.push(parent);
        }
        chain.reverse();
        chain
    }
}

impl Tree {
    /// Reads the fields of a document with this catalog and these pages.
    pub(super) fn read(store: &impl ObjectStore, catalog: &Dictionary, pages: &[ObjectId]) -> Self {
        let mut walk = Walk {
            store,
            fields: Vec::new(),
            known: HashMap::new(),
            seen: BTreeSet::new(),
        };
        if let Some(form) = store.entry_dict(catalog, b"AcroForm") {
            for field in store.array(form, b"Fields") {
                if let Ok(id) = field.as_reference() {
                    walk.visit(vec![id]);
                }
            }
        }
        let mut places = HashMap::new();
        let mut loose = BTreeSet::new();
        for (page, page_id) in pages.iter().enumerate() {
            let Some(dict) = store.dict_at(*page_id) else {
                continue;
            };
            for (at, entry) in store.array(dict, b"Annots").iter().enumerate() {
                let Ok(id) = entry.as_reference() else {
                    continue;
                };
                let is_widget = store
                    .dict_at(id)
                    .is_some_and(|d| is_name(d, b"Subtype", b"Widget"));
                if !is_widget || places.len() > MAX_ENTRIES {
                    continue;
                }
                places.entry(id).or_insert((page as u32, at));
                if !walk.seen.insert(id) {
                    continue;
                }
                // A widget the form doesn't list, like those on copied pages.
                let chain = walk.chain_above(id);
                let named = chain
                    .iter()
                    .rposition(|id| store.dict_at(*id).is_some_and(is_named));
                let Some(named) = named else {
                    continue;
                };
                let node = chain[..=named].to_vec();
                loose.extend(node.first());
                walk.add(node, vec![chain]);
            }
        }
        Self {
            fields: walk.fields,
            places,
            loose,
        }
    }

    pub(super) fn by_id(&self, id: ObjectId) -> Option<usize> {
        self.fields.iter().position(|f| f.id() == Some(id))
    }

    pub(super) fn by_name(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    /// The field shown by a widget, and which of its widgets that is.
    pub(super) fn by_widget(&self, widget: ObjectId) -> Option<(usize, usize)> {
        self.fields.iter().enumerate().find_map(|(at, field)| {
            let which = field
                .widgets
                .iter()
                .position(|w| w.last() == Some(&widget))?;
            Some((at, which))
        })
    }
}

/// Text of a string object, or of a stream when its data was kept.
pub(super) fn string(store: &impl ObjectStore, object: &Object) -> Option<String> {
    let mut holder = Dictionary::new();
    match store.resolve(object) {
        Object::Stream(stream) => {
            let bytes = stream
                .decompressed_content_with_limit(MAX_SCRIPT)
                .unwrap_or_else(|_| stream.content.clone());
            holder.set("T", Object::string_literal(bytes));
        }
        value @ Object::String(..) => holder.set("T", value.clone()),
        Object::Name(name) => return Some(name_text(name)),
        Object::Integer(n) => return Some(n.to_string()),
        Object::Real(n) => return Some(super::format::plain_number(*n)),
        _ => return None,
    }
    store.text(&holder, b"T")
}

/// A name as text. Names should be UTF-8, but older files have other bytes.
pub(super) fn name_text(name: &[u8]) -> String {
    std::str::from_utf8(name).map_or_else(
        |_| name.iter().map(|b| char::from(*b)).collect(),
        str::to_string,
    )
}

/// The names of the looks a switch has when it is on.
pub(super) fn on_states(store: &impl ObjectStore, widget: ObjectId) -> Vec<Vec<u8>> {
    let looks = store
        .dict_at(widget)
        .and_then(|dict| store.entry_dict(dict, b"AP"));
    let mut names: Vec<Vec<u8>> = Vec::new();
    for key in [&b"N"[..], b"D"] {
        let states = looks.and_then(|ap| match store.entry(ap, key) {
            Object::Dictionary(states) => Some(states),
            _ => None,
        });
        for (name, _) in states.into_iter().flatten() {
            if name != b"Off" && !names.contains(name) {
                names.push(name.clone());
            }
        }
        if !names.is_empty() {
            break;
        }
    }
    names
}

/// For each widget of a switch: the value that turns it on and the name of that look.
pub(super) fn switch_states(store: &impl ObjectStore, field: &Field) -> Vec<(String, Vec<u8>)> {
    let names: Vec<Vec<u8>> = field
        .widgets
        .iter()
        .map(|chain| {
            chain
                .last()
                .and_then(|id| on_states(store, *id).into_iter().next())
                .unwrap_or_else(|| b"Yes".to_vec())
        })
        .collect();
    // Values can be listed apart, when they aren't proper names.
    let listed: Vec<String> = inherited(store, field.node(), b"Opt")
        .and_then(|o| o.as_array().ok())
        .map(|a| a.iter().filter_map(|o| string(store, o)).collect())
        .unwrap_or_default();
    let mut distinct = listed.clone();
    distinct.sort();
    distinct.dedup();
    let usable = listed.len() == names.len() && distinct.len() == listed.len();
    names
        .into_iter()
        .enumerate()
        .map(|(at, name)| {
            let value = listed.get(at).filter(|_| usable).cloned();
            (value.unwrap_or_else(|| name_text(&name)), name)
        })
        .collect()
}

/// The choices of a list, as value and text.
pub(super) fn options(store: &impl ObjectStore, chain: &[ObjectId]) -> Vec<(String, String)> {
    let Some(entries) = inherited(store, chain, b"Opt").and_then(|o| o.as_array().ok()) else {
        return Vec::new();
    };
    entries
        .iter()
        .take(MAX_OPTIONS)
        .filter_map(|entry| match store.resolve(entry) {
            Object::Array(pair) => {
                let value = string(store, pair.first()?)?;
                let label = pair.get(1).and_then(|o| string(store, o));
                Some((value.clone(), label.unwrap_or(value)))
            }
            other => string(store, other).map(|text| (text.clone(), text)),
        })
        .collect()
}

/// A field's value (`key` V) or default value (DV). Empty when there is none.
pub(super) fn value(store: &impl ObjectStore, field: &Field, key: &[u8]) -> Vec<String> {
    let raw = inherited(store, field.node(), key);
    if field.kind.is_switch() {
        let states = switch_states(store, field);
        let of_name = |name: &[u8]| {
            let found = states.iter().find(|(_, state)| state == name);
            found.map(|(value, _)| value.clone())
        };
        let set = match raw {
            Some(Object::Name(name)) => of_name(name),
            // Some programs write the state as text.
            Some(text @ Object::String(..)) => string(store, text).and_then(|text| {
                let found = states
                    .iter()
                    .find(|(value, name)| *value == text || name_text(name) == text);
                found.map(|(value, _)| value.clone())
            }),
            _ => None,
        };
        let shown = || {
            field.widgets.iter().find_map(|chain| {
                let dict = store.dict_at(*chain.last()?)?;
                of_name(dict.get(b"AS").ok()?.as_name().ok()?)
            })
        };
        return set
            .or_else(|| (key == b"V" && raw.is_none()).then(shown)?)
            .into_iter()
            .collect();
    }
    let values: Vec<String> = match raw {
        Some(Object::Array(items)) if field.kind == Kind::List => items
            .iter()
            .take(MAX_OPTIONS)
            .filter_map(|o| string(store, o))
            .collect(),
        Some(other) if field.kind.is_written() => string(store, other).into_iter().collect(),
        _ => Vec::new(),
    };
    values.into_iter().filter(|v| !v.is_empty()).collect()
}

/// The script of an action, or an empty text when it is no script.
fn script(store: &impl ObjectStore, action: Option<&Object>) -> Option<String> {
    let action = store.resolve(action?).as_dict().ok()?;
    let is_script = store.name(action, b"S")? == "JavaScript";
    is_script.then(|| {
        action
            .get(b"JS")
            .ok()
            .and_then(|js| string(store, js))
            // Can't be read, so it can't be known either.
            .unwrap_or_else(|| "?".into())
    })
}

/// What the scripts of a field amount to.
pub(super) fn rules(store: &impl ObjectStore, field: &Field) -> Rules {
    let mut rules = Rules::default();
    let trigger = |key: &[u8]| {
        let actions = inherited(store, field.node(), b"AA")?.as_dict().ok()?;
        script(store, actions.get(key).ok())
    };
    match field.kind {
        Kind::Text | Kind::Dropdown => {
            // The format script comes last because it knows more than the one for typing.
            for key in [&b"K"[..], b"F"] {
                if let Some(script) = trigger(key) {
                    rules.read_format(&script);
                }
            }
            if let Some(script) = trigger(b"V") {
                rules.read_check(&script);
            }
            if let Some(script) = trigger(b"C") {
                rules.read_calculation(&script);
            }
        }
        Kind::Button | Kind::CheckBox | Kind::Radio | Kind::List => {
            rules.unknown = field.widgets.iter().any(|chain| {
                let dict = chain.last().and_then(|id| store.dict_at(*id));
                script(store, dict.and_then(|d| d.get(b"A").ok()))
                    .is_some_and(|script| !script.trim().is_empty())
            });
        }
        Kind::Signature => {}
    }
    rules
}
