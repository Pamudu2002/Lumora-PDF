//! Keeps one of several equal objects, such as a font that came along with every merged file.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use lopdf::{Dictionary, Document, Object, ObjectId};

use super::super::store::is_name;

/// Objects that refer to equal ones only become equal themselves after a round.
const MAX_ROUNDS: usize = 6;

pub(super) fn remove(document: &mut Document) {
    for _ in 0..MAX_ROUNDS {
        let twins = find(document);
        if twins.is_empty() {
            break;
        }
        for object in document.objects.values_mut() {
            redirect(object, &twins);
        }
        for id in twins.keys() {
            document.objects.remove(id);
        }
    }
}

/// True for things that pages use without caring which one it is. Pages, annotations, form fields
/// and layers are what they are, even when two look the same.
fn interchangeable(object: &Object) -> bool {
    match object {
        Object::Stream(stream) => !is_name(&stream.dict, b"Type", b"XRef"),
        Object::Dictionary(dict) => [&b"Font"[..], b"FontDescriptor", b"ExtGState", b"Encoding"]
            .iter()
            .any(|kind| is_name(dict, b"Type", kind)),
        _ => false,
    }
}

/// The objects to drop, with the ones that take their place.
fn find(document: &Document) -> BTreeMap<ObjectId, ObjectId> {
    let mut groups: HashMap<u64, Vec<ObjectId>> = HashMap::new();
    let mut twins = BTreeMap::new();
    for (id, object) in &document.objects {
        if !interchangeable(object) {
            continue;
        }
        let mut hasher = DefaultHasher::new();
        match object {
            Object::Stream(stream) => {
                stream.content.hash(&mut hasher);
                stream.dict.len().hash(&mut hasher);
            }
            Object::Dictionary(dict) => hash_dict(dict, &mut hasher),
            _ => {}
        }
        let group = groups.entry(hasher.finish()).or_default();
        // The hash only finds candidates.
        match group
            .iter()
            .find(|other| same(document.objects.get(other), object))
        {
            Some(first) => {
                twins.insert(*id, *first);
            }
            None => group.push(*id),
        }
    }
    twins
}

fn hash_dict(dict: &Dictionary, hasher: &mut DefaultHasher) {
    let mut entries: Vec<String> = dict
        .iter()
        .map(|(key, value)| format!("{key:?}{value:?}"))
        .collect();
    entries.sort_unstable();
    entries.hash(hasher);
}

fn same(a: Option<&Object>, b: &Object) -> bool {
    match (a, b) {
        (Some(Object::Stream(a)), Object::Stream(b)) => a.content == b.content && a.dict == b.dict,
        (Some(a), b) => a == b,
        (None, _) => false,
    }
}

fn redirect(object: &mut Object, twins: &BTreeMap<ObjectId, ObjectId>) {
    let in_dict = |dict: &mut Dictionary| {
        for (_, value) in dict.iter_mut() {
            redirect(value, twins);
        }
    };
    match object {
        Object::Reference(id) => {
            if let Some(first) = twins.get(id) {
                *id = *first;
            }
        }
        Object::Array(items) => items.iter_mut().for_each(|item| redirect(item, twins)),
        Object::Dictionary(dict) => in_dict(dict),
        Object::Stream(stream) => in_dict(&mut stream.dict),
        _ => {}
    }
}
