//! Per-document element-name interning pool (`NameId` minting/resolution).

use crate::{Document, ElementData, NameId, Namespace};

/// FNV-1a hasher for the name-interning table: short tag/attribute names do
/// not need SipHash's DoS resistance (the table is bounded by distinct
/// names in one document and lookups are by content, never correctness).
#[derive(Default)]
pub(crate) struct NameHasher(u64);

impl std::hash::Hasher for NameHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut hash = self.0.wrapping_add(0xcbf2_9ce4_8422_2325);
        for &byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        self.0 = hash;
    }

    #[inline]
    fn write_u8(&mut self, byte: u8) {
        self.write(&[byte]);
    }
}

pub(crate) type NameHasherBuilder = std::hash::BuildHasherDefault<NameHasher>;

impl Document {
    /// Interns an element name in this document's pool, returning its id.
    ///
    /// Repeated names (the norm: tags recur thousands of times) resolve
    /// through a small most-recently-used cache first, then the pool hash
    /// table; only first sightings allocate.
    pub fn intern_name(&mut self, name: &str) -> NameId {
        let count = self.recent_name_count as usize;
        if let Some(pos) = self.recent_name_ids[..count]
            .iter()
            .position(|&id| self.names[id as usize] == name)
        {
            let id = self.recent_name_ids[pos];
            self.recent_name_ids[..count].copy_within(0..pos, 1);
            self.recent_name_ids[0] = id;
            return NameId(id);
        }
        let id = if let Some(&id) = self.name_ids.get(name) {
            id
        } else {
            let id = self.names.len() as u32;
            self.names.push(name.to_owned());
            self.name_ids.insert(name.to_owned(), id);
            id
        };
        let count = if count < 8 { count + 1 } else { count };
        self.recent_name_ids[..count].copy_within(0..count - 1, 1);
        self.recent_name_ids[0] = id;
        self.recent_name_count = count as u8;
        NameId(id)
    }

    /// Looks up an interned name without inserting it.
    pub fn name_id(&self, name: &str) -> Option<NameId> {
        self.name_ids.get(name).map(|&id| NameId(id))
    }

    /// Resolves an interned name id to its string.
    ///
    /// # Panics
    ///
    /// Panics when `id` was not minted by this document's pool.
    #[inline]
    pub fn name_str(&self, id: NameId) -> &str {
        &self.names[id.0 as usize]
    }

    /// Returns the DOM `tagName` for `element`: uppercased local name for
    /// HTML elements, unchanged for foreign (SVG/MathML) elements,
    /// matching WHATWG DOM §4.4 "element tag name".
    pub fn tag_name(&self, element: &ElementData) -> String {
        if element.namespace == Namespace::Html {
            self.name_str(element.local_name).to_ascii_uppercase()
        } else {
            self.name_str(element.local_name).to_owned()
        }
    }
}
