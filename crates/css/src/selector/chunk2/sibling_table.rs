//! [`SiblingTable::build`](super::SiblingTable::build) implementation, split
//! out of `chunk2.rs` for the per-file size cap.

use super::super::*;
use super::SiblingTable;

impl SiblingTable {
    pub(crate) fn build(doc: &Document, parent: NodeId) -> Self {
        #[cfg(test)]
        super::SIBLING_TABLES_BUILT.with(|count| count.set(count.get() + 1));
        let mut elements: Vec<(NodeId, (Namespace, megi_core::NameId))> = Vec::new();
        let mut totals: HashMap<(Namespace, megi_core::NameId), usize> = HashMap::new();
        for child in doc.children(parent) {
            if let Some(element) = doc.node(child).as_element() {
                // Key by interned id instead of allocating the folded name per
                // child. Parsed HTML names are already lowercased in the pool;
                // a raw uppercase name folds to the lowercase id when present.
                let name_id = if element.namespace == Namespace::Html {
                    let name = doc.name_str(element.local_name);
                    if name.bytes().any(|byte| byte.is_ascii_uppercase()) {
                        doc.name_id(&name.to_ascii_lowercase())
                            .unwrap_or(element.local_name)
                    } else {
                        element.local_name
                    }
                } else {
                    element.local_name
                };
                let key = (element.namespace, name_id);
                *totals.entry(key).or_default() += 1;
                elements.push((child, key));
            }
        }
        let mut seen: HashMap<(Namespace, megi_core::NameId), usize> = HashMap::new();
        let mut entries = HashMap::with_capacity(elements.len());
        let total = elements.len();
        for (position, (node, key)) in elements.iter().enumerate() {
            let count = seen.entry(*key).or_default();
            *count += 1;
            let type_total = totals.get(key).copied().unwrap_or(0);
            entries.insert(
                *node,
                (
                    position + 1,
                    total - position,
                    *count,
                    type_total - *count + 1,
                ),
            );
        }
        Self { entries }
    }
}
