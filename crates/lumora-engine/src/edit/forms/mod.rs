//! Form fields: reading them, filling them in and designing them.
//!
//! Fields are changed the way annotations are, as new objects over the parsed file, so undo and
//! saving need nothing special. Their looks are drawn here too, so every viewer shows the same.

mod data;
mod design;
mod detect;
mod fill;
mod flatten;
mod format;
mod look;
mod script;
mod tree;

pub(crate) use data::write as write_form_data;
pub use data::{FormTable, parse_form_data, parse_form_table};
pub(crate) use detect::{Shapes, detect, number_names};

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lopdf::{Dictionary, Object, ObjectId, Stream};

use super::appearance::ap_dict;
use super::draft::Draft;
use super::read::{format_id, parse_id};
use super::store::ObjectStore;
use super::{EditState, ObjectPatch};
use crate::error::EngineError;
use crate::form::{FieldKind, FieldOption, FieldWidget, Form, FormField, FormOp};
use crate::types::PageIndex;
use look::{Look, TextContent};
use tree::{Field, Kind, Tree};

/// Flags of widgets that aren't shown on screen.
const HIDDEN: i64 = 1 << 1;
const NO_VIEW: i64 = 1 << 5;
/// Largest compressed script kept.
const MAX_SCRIPT: usize = 256 * 1024;
/// Nesting searched for scripts within one object.
const MAX_NESTING: usize = 12;

/// The streams that hold scripts.
pub(super) fn script_streams(objects: &BTreeMap<ObjectId, Object>) -> BTreeSet<ObjectId> {
    fn search(object: &Object, depth: usize, found: &mut BTreeSet<ObjectId>) {
        if depth > MAX_NESTING {
            return;
        }
        match object {
            Object::Array(items) => items.iter().for_each(|o| search(o, depth + 1, found)),
            Object::Dictionary(dict) => {
                for (key, value) in dict {
                    match value {
                        Object::Reference(id) if key == b"JS" => {
                            found.insert(*id);
                        }
                        value => search(value, depth + 1, found),
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    for object in objects.values() {
        search(object, 0, &mut found);
    }
    found.retain(
        |id| matches!(objects.get(id), Some(Object::Stream(s)) if s.content.len() <= MAX_SCRIPT),
    );
    found
}

/// A widget's rectangle in page space, normalized.
fn rect_of(store: &impl ObjectStore, widget: ObjectId) -> Option<[f64; 4]> {
    let points = store.points(store.dict_at(widget)?, b"Rect");
    let [a, b] = points[..] else {
        return None;
    };
    let rect = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
    rect.iter().all(|v| v.is_finite()).then_some(rect)
}

fn is_hidden(store: &impl ObjectStore, widget: ObjectId) -> bool {
    let flags = store.dict_at(widget).and_then(|d| store.number(d, b"F"));
    flags.unwrap_or(0.0) as i64 & (HIDDEN | NO_VIEW) != 0
}

fn max_length(store: &impl ObjectStore, field: &Field) -> Option<u32> {
    let length = tree::inherited(store, field.node(), b"MaxLen")?
        .as_float_f64()
        .ok()?;
    (length >= 1.0).then_some(length as u32)
}

/// The settings of a field for the UI.
fn kind_of(store: &impl ObjectStore, field: &Field) -> FieldKind {
    let flag = |flag: i64| field.flags & flag != 0;
    let options = || {
        let options = tree::options(store, field.node()).into_iter();
        options
            .map(|(value, label)| FieldOption { value, label })
            .collect()
    };
    match field.kind {
        Kind::Text => {
            let max_length = max_length(store, field);
            let (multiline, password) = (flag(tree::MULTILINE), flag(tree::PASSWORD));
            FieldKind::Text {
                multiline,
                password,
                comb: flag(tree::COMB) && !multiline && !password && max_length.is_some(),
                max_length,
            }
        }
        Kind::CheckBox => FieldKind::CheckBox,
        Kind::Radio => FieldKind::Radio,
        Kind::Dropdown => FieldKind::Dropdown {
            options: options(),
            editable: flag(tree::EDITABLE),
        },
        Kind::List => FieldKind::List {
            options: options(),
            multiple: flag(tree::MULTI_SELECT),
        },
        Kind::Button => FieldKind::Button,
        Kind::Signature => FieldKind::Signature,
    }
}

impl EditState {
    fn field_tree(&self) -> Tree {
        match self
            .root_ids()
            .ok()
            .and_then(|(root, _)| self.dict_at(root))
        {
            Some(catalog) => Tree::read(self, catalog, &self.pages),
            None => Tree::default(),
        }
    }

    fn form_dict(&self) -> Option<&Dictionary> {
        let (root, _) = self.root_ids().ok()?;
        self.entry_dict(self.dict_at(root)?, b"AcroForm")
    }

    /// The order in which Tab visits the widgets.
    fn tab_order(&self, tree: &Tree) -> HashMap<ObjectId, u32> {
        let mut stops: Vec<(u32, (i64, i64), usize, ObjectId)> = Vec::new();
        let by: Vec<Option<String>> = self
            .pages
            .iter()
            .map(|page| self.name(self.dict_at(*page)?, b"Tabs"))
            .collect();
        for (id, (page, at)) in &tree.places {
            let shown = || {
                let rect = rect_of(self, *id)?;
                self.geometry(*page)?
                    .bounds(&[(rect[0], rect[1]), (rect[2], rect[3])])
            };
            // Fields that are almost on one line count as one row.
            let step = |v: f32| (v / 8.0).round() as i64;
            let place = match by.get(*page as usize).and_then(Option::as_deref) {
                Some("R") => shown().map(|r| (step(r.y + r.height / 2.0), r.x as i64)),
                Some("C") => shown().map(|r| (step(r.x), r.y as i64)),
                _ => None,
            };
            stops.push((*page, place.unwrap_or_default(), *at, *id));
        }
        stops.sort_unstable();
        let order = stops.into_iter().enumerate();
        order.map(|(i, (.., id))| (id, i as u32)).collect()
    }

    /// The document's form.
    pub(crate) fn form(&self) -> Form {
        let tree = self.field_tree();
        let order = self.tab_order(&tree);
        let form = self.form_dict();
        let mut needs_scripts = false;
        let fields: Vec<FormField> = tree
            .fields
            .iter()
            .filter_map(|field| {
                let rules = tree::rules(self, field);
                needs_scripts |= rules.unknown;
                let states = if field.kind.is_switch() {
                    tree::switch_states(self, field)
                } else {
                    Vec::new()
                };
                let widgets = field.widgets.iter().enumerate().filter_map(|(at, chain)| {
                    let id = *chain.last()?;
                    let (page, _) = *tree.places.get(&id)?;
                    let r = rect_of(self, id).filter(|_| !is_hidden(self, id))?;
                    Some(FieldWidget {
                        id: format_id(id),
                        page,
                        rect: self.geometry(page)?.bounds(&[(r[0], r[1]), (r[2], r[3])])?,
                        order: order.get(&id).copied().unwrap_or(0),
                        state: states.get(at).map(|(value, _)| value.clone()),
                    })
                });
                let first = field.widgets.first().map_or(field.node(), Vec::as_slice);
                Some(FormField {
                    id: format_id(field.id()?),
                    name: field.name.clone(),
                    label: tree::inherited(self, field.node(), b"TU")
                        .and_then(|o| tree::string(self, o))
                        .filter(|label| !label.trim().is_empty()),
                    kind: kind_of(self, field),
                    value: tree::value(self, field, b"V"),
                    default: tree::value(self, field, b"DV"),
                    required: field.flags & tree::REQUIRED != 0,
                    read_only: field.flags & tree::READ_ONLY != 0,
                    calculated: rules.calculation.is_some(),
                    format: rules.format,
                    range: rules.range,
                    style: Look::read(self, form, first, field.kind).style(),
                    widgets: widgets.collect(),
                })
            })
            .collect();
        let has_xfa = form.is_some_and(|form| form.has(b"XFA"));
        let rendered_later = self.root_ids().ok().and_then(|(root, _)| {
            self.dict_at(root)?
                .get(b"NeedsRendering")
                .ok()?
                .as_bool()
                .ok()
        });
        Form {
            xfa_only: has_xfa && (fields.is_empty() || rendered_later == Some(true)),
            fields,
            needs_scripts,
        }
    }

    /// Applies a change to the form. Returns the widgets that changed.
    pub(super) fn apply_form(
        &mut self,
        op: FormOp,
    ) -> Result<(Vec<String>, ObjectPatch), EngineError> {
        let mut editor = Editor::new(self)?;
        match op {
            FormOp::Fill(values) => editor.fill(values)?,
            FormOp::Import(data) => editor.import(data)?,
            FormOp::Reset(ids) => editor.reset(ids.as_deref())?,
            FormOp::Clear(ids) => editor.clear(ids.as_deref())?,
            FormOp::Add(fields) => editor.add(&fields)?,
            FormOp::Update { id, changes } => editor.update(&id, changes)?,
            FormOp::SetState { widget, state } => editor.set_state(&widget, &state)?,
            FormOp::Place(places) => editor.place(&places)?,
            FormOp::Delete(widgets) => editor.delete(&widgets)?,
            FormOp::Flatten(ids) => editor.flatten(ids.as_deref())?,
        }
        let Editor { draft, touched, .. } = editor;
        if touched.is_empty() {
            return Ok((Vec::new(), ObjectPatch::new(Vec::new())));
        }
        let (objects, next_id) = draft.finish();
        self.next_id = next_id;
        let undo = self.swap(ObjectPatch::new(objects.into_iter().collect()));
        Ok((touched.into_iter().map(format_id).collect(), undo))
    }
}

/// A change to the form in the making.
struct Editor<'a> {
    state: &'a EditState,
    draft: Draft<'a>,
    tree: Tree,
    root: ObjectId,
    /// Widgets that changed.
    touched: BTreeSet<ObjectId>,
    /// How many widgets use an appearance.
    uses: HashMap<ObjectId, u32>,
}

impl<'a> Editor<'a> {
    fn new(state: &'a EditState) -> Result<Self, EngineError> {
        let (root, _) = state.root_ids()?;
        let tree = state.field_tree();
        let mut uses = HashMap::new();
        for id in tree.places.keys() {
            if let Some(look) = look_of(state, *id) {
                *uses.entry(look).or_insert(0) += 1;
            }
        }
        Ok(Self {
            state,
            draft: Draft::over(state),
            tree,
            root,
            touched: BTreeSet::new(),
            uses,
        })
    }

    fn form_dict(&self) -> Option<&Dictionary> {
        let catalog = self.draft.dict_at(self.root)?;
        self.draft.entry_dict(catalog, b"AcroForm")
    }

    /// The form dictionary, ready to be changed. Called before the first change to a field.
    fn open_form(&mut self) -> Result<ObjectId, EngineError> {
        let id = self.draft.own_entry(self.root, "AcroForm")?;
        let Some(form) = self.draft.dict_at(id) else {
            return Ok(id);
        };
        let draw_all = form
            .get(b"NeedAppearances")
            .and_then(Object::as_bool)
            .unwrap_or(false);
        // Programs that know Adobe's other form format would show its values instead.
        if form.has(b"XFA") || draw_all {
            self.draft.change(id, |form| {
                form.remove(b"XFA");
                form.remove(b"NeedAppearances");
            });
        }
        if draw_all {
            for at in 0..self.tree.fields.len() {
                self.redraw(at)?;
            }
        }
        Ok(id)
    }

    fn field(&self, at: usize) -> Result<Field, EngineError> {
        let field = self.tree.fields.get(at).cloned();
        field.ok_or_else(|| super::ops::invalid("unknown form field"))
    }

    fn find(&self, id: &str) -> Result<usize, EngineError> {
        parse_id(id)
            .and_then(|id| self.tree.by_id(id))
            .ok_or_else(|| super::ops::invalid("unknown form field"))
    }

    /// The field and the position among its widgets of a widget.
    fn find_widget(&self, id: &str) -> Result<(usize, usize, ObjectId), EngineError> {
        parse_id(id)
            .and_then(|id| {
                let (field, at) = self.tree.by_widget(id)?;
                Some((field, at, id))
            })
            .ok_or_else(|| super::ops::invalid("unknown form field"))
    }

    fn look(&self, chain: &[ObjectId], kind: Kind) -> Look {
        Look::read(&self.draft, self.form_dict(), chain, kind)
    }

    fn page_id(&self, page: PageIndex) -> Result<ObjectId, EngineError> {
        self.state.page_id(page).ok_or(EngineError::PageOutOfRange {
            page,
            page_count: self.state.pages.len() as u32,
        })
    }

    /// Gives a widget a single look, in place of the one it has.
    fn show(&mut self, widget: ObjectId, look: Stream) -> Result<(), EngineError> {
        let current = look_of(&self.draft, widget).filter(|id| {
            // What the file already has may be needed again to undo, and its data isn't kept.
            !self.state.base.contains_key(id) && self.uses.get(id).is_none_or(|uses| *uses < 2)
        });
        if let Some(id) = current {
            self.draft.set(id, look);
        } else {
            let id = self.draft.add(look)?;
            self.draft
                .change(widget, |dict| dict.set("AP", ap_dict(id)));
        }
        self.touched.insert(widget);
        Ok(())
    }

    /// Draws a field with its value.
    fn redraw(&mut self, at: usize) -> Result<(), EngineError> {
        let field = self.field(at)?;
        if field.kind.is_switch() {
            return self.redraw_switch(&field, false);
        }
        if !field.kind.is_written() {
            return Ok(());
        }
        let values = tree::value(&self.draft, &field, b"V");
        let options = tree::options(&self.draft, field.node());
        let format = tree::rules(&self.draft, &field).format;
        for chain in &field.widgets {
            let Some(&widget) = chain.last() else {
                continue;
            };
            let Some(rect) = rect_of(&self.draft, widget) else {
                continue;
            };
            let size = (rect[2] - rect[0], rect[3] - rect[1]);
            let look = self.look(chain, field.kind);
            let stream = if field.kind == Kind::List {
                let lines: Vec<(&str, bool)> = options
                    .iter()
                    .map(|(value, label)| (label.as_str(), values.contains(value)))
                    .collect();
                // Scrolled so that the first selected line can be seen.
                let rows = look.list_rows(size);
                let first = lines.iter().position(|(_, on)| *on).unwrap_or(0);
                let top = if first < rows { 0 } else { first + 1 - rows };
                let node = field.id().unwrap_or(widget);
                let scrolled = self.draft.dict_at(node).is_some_and(|d| d.has(b"TI"));
                if top > 0 || scrolled {
                    self.draft.change(node, |dict| dict.set("TI", top as i64));
                }
                look.list(size, &lines, top)
            } else {
                let kept = values.first().map_or("", String::as_str);
                let label = (field.kind == Kind::Dropdown)
                    .then(|| options.iter().find(|(value, _)| value == kept))
                    .flatten()
                    .map_or(kept, |(_, label)| label);
                let mut shown = format::show(&format, label);
                let is_text = field.kind == Kind::Text;
                if is_text && field.flags & tree::PASSWORD != 0 {
                    shown.text = "*".repeat(shown.text.chars().count());
                }
                let multiline = is_text && field.flags & tree::MULTILINE != 0;
                let content = TextContent {
                    text: &shown.text,
                    multiline,
                    cells: max_length(&self.draft, &field)
                        .filter(|_| is_text && !multiline && field.flags & tree::COMB != 0),
                    red: shown.red,
                };
                look.text(size, &content)
            };
            self.show(widget, stream)?;
        }
        Ok(())
    }

    /// Draws both states of checkboxes and radio buttons: of all, or only where they are missing.
    fn redraw_switch(&mut self, field: &Field, all: bool) -> Result<(), EngineError> {
        let states = tree::switch_states(&self.draft, field);
        for (chain, (_, state)) in field.widgets.iter().zip(states) {
            let Some(&widget) = chain.last() else {
                continue;
            };
            let looks = self
                .draft
                .dict_at(widget)
                .and_then(|dict| self.draft.entry_dict(dict, b"AP"))
                .map(|ap| self.draft.entry(ap, b"N"));
            let has_look = matches!(looks, Some(Object::Dictionary(n)) if n.has(&state));
            if has_look && !all {
                continue;
            }
            let Some(rect) = rect_of(&self.draft, widget) else {
                continue;
            };
            let size = (rect[2] - rect[0], rect[3] - rect[1]);
            let look = self.look(chain, field.kind);
            let round = field.kind == Kind::Radio;
            let on = self.draft.add(look.switch(size, round, true))?;
            let off = self.draft.add(look.switch(size, round, false))?;
            let mut both = Dictionary::new();
            both.set(state, Object::Reference(on));
            both.set("Off", Object::Reference(off));
            self.draft.change(widget, |dict| {
                let mut ap = Dictionary::new();
                ap.set("N", both);
                dict.set("AP", ap);
                if !dict.has(b"AS") {
                    dict.set("AS", "Off");
                }
            });
            self.touched.insert(widget);
        }
        Ok(())
    }

    /// Changes the list of a page's annotations.
    fn change_annots(&mut self, page: ObjectId, change: impl FnOnce(&mut Vec<Object>)) {
        let annots = self
            .draft
            .dict_at(page)
            .and_then(|dict| dict.get(b"Annots").ok());
        let list = match annots {
            Some(Object::Reference(id)) => Some(*id),
            _ => None,
        };
        let mut entries = annots
            .and_then(|o| self.draft.resolve(o).as_array().ok())
            .cloned()
            .unwrap_or_default();
        change(&mut entries);
        match list {
            Some(id) => self.draft.set(id, entries),
            None => self.draft.change(page, |dict| dict.set("Annots", entries)),
        }
    }
}

/// The single look of a widget.
fn look_of(store: &impl ObjectStore, widget: ObjectId) -> Option<ObjectId> {
    let ap = store.entry_dict(store.dict_at(widget)?, b"AP")?;
    let id = ap.get(b"N").ok()?.as_reference().ok()?;
    matches!(store.object(id), Some(Object::Stream(_))).then_some(id)
}
