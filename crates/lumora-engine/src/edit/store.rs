//! Looking up objects of a PDF, wherever they are kept.

use std::collections::BTreeSet;

use lopdf::{Dictionary, Object, ObjectId, decode_text_string};

use super::geometry::PagePoint;
use crate::annotation::Color;

/// References followed before giving up (hostile files contain loops).
const MAX_REFERENCE_DEPTH: usize = 32;
/// Page tree levels searched for inherited attributes.
const MAX_TREE_DEPTH: usize = 64;
/// Numbers read from one array (points, quads).
const MAX_NUMBERS: usize = 200_000;
/// Characters kept from one text.
const MAX_TEXT: usize = 65_536;

const NULL: &Object = &Object::Null;

/// A set of PDF objects.
pub(super) trait ObjectStore {
    /// The object with this id.
    fn object(&self, id: ObjectId) -> Option<&Object>;

    /// Follows references; anything missing or circular is `Null`.
    fn resolve<'a>(&'a self, mut object: &'a Object) -> &'a Object {
        for _ in 0..MAX_REFERENCE_DEPTH {
            match object {
                Object::Reference(id) => match self.object(*id) {
                    Some(next) => object = next,
                    None => return NULL,
                },
                _ => return object,
            }
        }
        NULL
    }

    /// The dictionary with this id.
    fn dict_at(&self, id: ObjectId) -> Option<&Dictionary> {
        self.object(id)?.as_dict().ok()
    }

    /// An entry of a dictionary, with references followed.
    fn entry<'a>(&'a self, dict: &'a Dictionary, key: &[u8]) -> &'a Object {
        dict.get(key).map_or(NULL, |value| self.resolve(value))
    }

    /// An entry that is a dictionary.
    fn entry_dict<'a>(&'a self, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
        self.entry(dict, key).as_dict().ok()
    }

    /// An entry that is an array; empty when it isn't.
    fn array<'a>(&'a self, dict: &'a Dictionary, key: &[u8]) -> &'a [Object] {
        self.entry(dict, key)
            .as_array()
            .map_or(&[], |a| a.as_slice())
    }

    /// The pages of a document with this catalog, in order. Like PDFium, takes everything in the
    /// tree that has no children for a page, whatever it says it is.
    fn pages_of(&self, catalog: &Dictionary) -> Vec<ObjectId> {
        let mut pages = Vec::new();
        let Some(root) = catalog.get(b"Pages").and_then(Object::as_reference).ok() else {
            return pages;
        };
        let mut nodes = BTreeSet::from([root]);
        let mut stack = vec![self.kids(root).unwrap_or(&[]).iter()];
        while let Some(level) = stack.last_mut() {
            let Some(kid) = level.next() else {
                stack.pop();
                continue;
            };
            let Ok(id) = kid.as_reference() else {
                continue;
            };
            match self.kids(id) {
                Some(kids) if stack.len() < MAX_TREE_DEPTH && nodes.insert(id) => {
                    stack.push(kids.iter());
                }
                Some(_) => {}
                None => pages.push(id),
            }
        }
        pages
    }

    /// The children of a page tree node; `None` for a page.
    fn kids(&self, id: ObjectId) -> Option<&[Object]> {
        let kids = self.dict_at(id)?.get(b"Kids").ok()?;
        self.resolve(kids).as_array().ok().map(Vec::as_slice)
    }

    /// A page attribute as written, looked up through the page tree.
    fn inherited_raw(&self, page_id: ObjectId, key: &[u8]) -> Option<&Object> {
        let mut dict = self.dict_at(page_id)?;
        for _ in 0..MAX_TREE_DEPTH {
            if let Ok(value) = dict.get(key) {
                return Some(value);
            }
            dict = self.resolve(dict.get(b"Parent").ok()?).as_dict().ok()?;
        }
        None
    }

    /// A page attribute, looked up through the page tree.
    fn inherited(&self, page_id: ObjectId, key: &[u8]) -> Option<&Object> {
        self.inherited_raw(page_id, key).map(|v| self.resolve(v))
    }

    /// A page box, normalized; `None` when missing or empty.
    fn page_box(&self, page_id: ObjectId, key: &[u8]) -> Option<[f64; 4]> {
        let values = self.inherited(page_id, key)?.as_array().ok()?;
        let mut v = [0.0; 4];
        for (slot, value) in v.iter_mut().zip(values.get(..4)?) {
            *slot = self.resolve(value).as_float_f64().ok()?;
        }
        let out = [
            v[0].min(v[2]),
            v[1].min(v[3]),
            v[0].max(v[2]),
            v[1].max(v[3]),
        ];
        (out.iter().all(|c| c.is_finite()) && out[2] > out[0] && out[3] > out[1]).then_some(out)
    }

    /// The part of a page that is shown, using the same box rules as PDFium.
    fn shown_box(&self, page_id: ObjectId) -> [f64; 4] {
        let media = self
            .page_box(page_id, b"MediaBox")
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let Some(crop) = self.page_box(page_id, b"CropBox") else {
            return media;
        };
        let both = [
            media[0].max(crop[0]),
            media[1].max(crop[1]),
            media[2].min(crop[2]),
            media[3].min(crop[3]),
        ];
        if both[2] > both[0] && both[3] > both[1] {
            both
        } else {
            media
        }
    }

    /// Degrees a page is turned clockwise for display, as written.
    fn rotation(&self, page_id: ObjectId) -> i64 {
        self.inherited(page_id, b"Rotate")
            .and_then(|o| o.as_float_f64().ok())
            .unwrap_or(0.0) as i64
    }

    fn number(&self, dict: &Dictionary, key: &[u8]) -> Option<f64> {
        self.resolve(dict.get(key).ok()?).as_float_f64().ok()
    }

    fn name(&self, dict: &Dictionary, key: &[u8]) -> Option<String> {
        self.resolve(dict.get(key).ok()?).as_name().ok().map(lossy)
    }

    /// A text string with control characters (other than line breaks) removed.
    fn text(&self, dict: &Dictionary, key: &[u8]) -> Option<String> {
        let raw = decode_text_string(self.resolve(dict.get(key).ok()?)).ok()?;
        Some(
            raw.replace("\r\n", "\n")
                .replace('\r', "\n")
                .chars()
                .filter(|c| *c == '\n' || !c.is_control())
                .take(MAX_TEXT)
                .collect(),
        )
    }

    /// The number pairs of an array entry.
    fn points(&self, dict: &Dictionary, key: &[u8]) -> Vec<PagePoint> {
        dict.get(key)
            .map(|o| self.pairs(self.resolve(o)))
            .unwrap_or_default()
    }

    fn pairs(&self, array: &Object) -> Vec<PagePoint> {
        let Ok(items) = array.as_array() else {
            return Vec::new();
        };
        let number = |o: &Object| self.resolve(o).as_float_f64().unwrap_or(f64::NAN);
        items
            .iter()
            .take(MAX_NUMBERS)
            .map(number)
            .collect::<Vec<_>>()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0], p[1]))
            .collect()
    }

    /// A color array: gray, RGB or CMYK.
    fn color(&self, dict: &Dictionary, key: &[u8]) -> Option<Color> {
        let parts: Vec<f64> = self
            .array(dict, key)
            .iter()
            .take(5)
            .map(|o| {
                self.resolve(o)
                    .as_float_f64()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
            })
            .collect();
        let rgb = match parts[..] {
            [gray] => [gray; 3],
            [r, g, b] => [r, g, b],
            [c, m, y, k] => [c, m, y].map(|v| (1.0 - v) * (1.0 - k)),
            _ => return None,
        };
        let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
        Some(Color { r, g, b })
    }
}

pub(super) fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// True for a dictionary with this /Type (or `key`).
pub(super) fn is_name(dict: &Dictionary, key: &[u8], name: &[u8]) -> bool {
    dict.get(key)
        .and_then(Object::as_name)
        .is_ok_and(|n| n == name)
}
