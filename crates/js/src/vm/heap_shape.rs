//! Hidden-class shapes (split from `heap` for the per-file size cap).

use std::collections::HashMap;

use super::value::{ShapeId, StrId};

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
