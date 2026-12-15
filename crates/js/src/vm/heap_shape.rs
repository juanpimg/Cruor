//! Hidden-class shapes (split from `heap` for the per-file size cap).

use std::collections::HashMap;

use super::heap::Heap;
use super::value::{ObjId, ShapeId, StrId};

/// Hidden class mapping property keys (`StrId`) to dense slot indices and transition edges.
#[derive(Debug, Default)]
pub struct Shape {
    /// `(key, slot)` pairs sorted ascending by key. Cloning a shape for
    /// a transition is then a memcpy (measured: HashMap clones cost
    /// ~3.4 ms per realm in ~2600 transitions during prelude setup);
    /// lookups binary-search. Slot values keep append-order numbering.
    pub props: Vec<(StrId, u32)>,
    pub transitions: HashMap<StrId, ShapeId>,
}

impl Shape {
    /// Slot index for `key` if owned.
    #[must_use]
    pub fn slot_of(&self, key: StrId) -> Option<u32> {
        self.props
            .binary_search_by(|(k, _)| k.0.cmp(&key.0))
            .ok()
            .map(|i| self.props[i].1)
    }

    /// Whether `key` is an own property.
    #[must_use]
    pub fn owns(&self, key: StrId) -> bool {
        self.slot_of(key).is_some()
    }

    /// Inserts `(key, slot)` keeping `props` sorted by key. The caller
    /// guarantees `key` is absent; `slot` is the append-order index.
    pub fn insert_property(&mut self, key: StrId, slot: u32) {
        let pos = self.props.partition_point(|(k, _)| k.0 < key.0);
        self.props.insert(pos, (key, slot));
    }

    /// Fresh shape with the same props and no transitions yet.
    #[must_use]
    pub fn clone_shape(&self) -> Self {
        Self {
            props: self.props.clone(),
            transitions: HashMap::new(),
        }
    }
}

impl Heap {
    /// Collects enumerable property keys across own + prototype chain (and array indices).
    pub fn enum_keys(&mut self, id: ObjId) -> Vec<StrId> {
        let mut keys = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if let Some(elems) = self.array_elements(id) {
            let len = elems.len();
            for i in 0..len {
                let s = i.to_string();
                let sid = self.intern(&s);
                if seen.insert(sid) {
                    keys.push(sid);
                }
            }
        }
        let mut cur = Some(id);
        while let Some(oid) = cur {
            let Some(obj) = self.object(oid) else {
                break;
            };
            let shape_id = obj.shape;
            let next = obj.proto;
            let mut own: Vec<(u32, StrId)> = self.shapes[shape_id.0 as usize]
                .props
                .iter()
                .map(|&(k, slot)| (slot, k))
                .collect();
            own.retain(|&(_, k)| self.is_enumerable(oid, k));
            own.sort_unstable_by_key(|(slot, _)| *slot);
            for (_, k) in own {
                if seen.insert(k) {
                    keys.push(k);
                }
            }
            cur = next;
        }
        // ECMA-262 7.3.19: integer indices first, ascending; rest keep order.
        keys.sort_by_key(|&key| {
            let text = self.get_str(key);
            match text.parse::<u32>() {
                Ok(v) if v < u32::MAX && text == v.to_string() => (0, v),
                _ => (1, 0),
            }
        });
        keys
    }
}
