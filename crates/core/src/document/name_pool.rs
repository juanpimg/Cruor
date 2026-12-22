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

/// Append-only intern table mapping names to compact [`NameId`]s.
///
/// The owning document is the single source of ids: `NameId`s are only
/// meaningful against the pool that minted them (a cloned document carries an
/// identical pool, so its ids stay valid). Attribute-name interning reuses the
/// same table once the `Attribute` API exposes it.
#[derive(Clone, Debug)]
pub struct NamePool {
    /// `names[id]` is the name for `NameId(id)`; id 0 is the empty name.
    names: Vec<String>,
    ids: std::collections::HashMap<String, u32, NameHasherBuilder>,
    /// Most-recently-used ids, most recent first: element creation repeats a
    /// small working set of names (consecutive cells, spans, list items), so
    /// this bypasses the hash table on the hot path.
    recent: [u32; 8],
    recent_count: u8,
}

impl Default for NamePool {
    fn default() -> Self {
        Self::new()
    }
}

impl NamePool {
    /// Creates an empty pool (the empty name is id 0).
    pub fn new() -> Self {
        let mut ids = std::collections::HashMap::with_hasher(NameHasherBuilder::default());
        ids.insert(String::new(), 0);
        Self {
            names: vec![String::new()],
            ids,
            recent: [0; 8],
            recent_count: 0,
        }
    }

    /// Interns `name`, returning its id. Repeated names resolve through the
    /// MRU cache first, then the hash table; only first sightings allocate.
    #[inline]
    pub fn intern(&mut self, name: &str) -> NameId {
        let count = self.recent_count as usize;
        if let Some(pos) = self.recent[..count]
            .iter()
            .position(|&id| self.names[id as usize] == name)
        {
            let id = self.recent[pos];
            self.recent[..count].copy_within(0..pos, 1);
            self.recent[0] = id;
            return NameId(id);
        }
        let id = if let Some(&id) = self.ids.get(name) {
            id
        } else {
            let id = self.names.len() as u32;
            self.names.push(name.to_owned());
            self.ids.insert(name.to_owned(), id);
            id
        };
        let count = if count < 8 { count + 1 } else { count };
        self.recent[..count].copy_within(0..count - 1, 1);
        self.recent[0] = id;
        self.recent_count = count as u8;
        NameId(id)
    }

    /// Looks up an interned name without inserting it.
    #[inline]
    pub fn get(&self, name: &str) -> Option<NameId> {
        self.ids.get(name).map(|&id| NameId(id))
    }

    /// Resolves an id to its name.
    ///
    /// # Panics
    ///
    /// Panics when `id` was not minted by this pool.
    #[inline]
    pub fn resolve(&self, id: NameId) -> &str {
        &self.names[id.0 as usize]
    }

    /// Heap bytes owned by the pool (names plus the id table).
    pub(crate) fn estimate_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.names.capacity() * std::mem::size_of::<String>()
            + self.names.iter().map(|name| name.capacity()).sum::<usize>()
            + self.ids.capacity() * (std::mem::size_of::<String>() + 8)
    }
}

impl Document {
    /// Mutable access to this document's name pool (attribute construction).
    #[inline]
    pub fn name_pool_mut(&mut self) -> &mut NamePool {
        &mut self.name_pool
    }

    /// Interns an element name in this document's pool, returning its id.
    #[inline]
    pub fn intern_name(&mut self, name: &str) -> NameId {
        self.name_pool.intern(name)
    }

    /// Looks up an interned name without inserting it.
    #[inline]
    pub fn name_id(&self, name: &str) -> Option<NameId> {
        self.name_pool.get(name)
    }

    /// Resolves an interned name id to its string.
    ///
    /// # Panics
    ///
    /// Panics when `id` was not minted by this document's pool.
    #[inline]
    pub fn name_str(&self, id: NameId) -> &str {
        self.name_pool.resolve(id)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_deduplicates_and_resolves() {
        let mut pool = NamePool::new();
        let div = pool.intern("div");
        let span = pool.intern("span");
        assert_eq!(pool.intern("div"), div, "repeated names reuse the id");
        assert_ne!(div, span);
        assert_eq!(pool.resolve(div), "div");
        assert_eq!(pool.resolve(span), "span");
        assert_eq!(pool.resolve(NameId(0)), "", "id 0 is the empty name");
        assert_eq!(pool.get("span"), Some(span));
        assert_eq!(pool.get("missing"), None);
    }

    #[test]
    fn mru_cache_keeps_every_name_reachable() {
        // More distinct names than the MRU capacity: eviction must never
        // lose an id (the hash table is the source of truth).
        let mut pool = NamePool::new();
        let ids: Vec<NameId> = (0..32)
            .map(|index| pool.intern(&format!("tag-{index}")))
            .collect();
        for (index, &id) in ids.iter().enumerate() {
            assert_eq!(pool.get(&format!("tag-{index}")), Some(id));
            assert_eq!(pool.resolve(id), format!("tag-{index}"));
        }
        // Re-interning an evicted name returns the original id.
        assert_eq!(pool.intern("tag-0"), ids[0]);
    }
}
