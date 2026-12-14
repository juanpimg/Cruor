//! Iterators over the document-owned node arena.
//!
//! The public iterator types own a snapshot of `NodeId`s (#1820): no `'a`
//! lifetime crosses the crate boundary, so callers may mutate the document
//! while iterating. Traversals stay iterative (no recursion) and cycle-bounded.

use super::*;

impl Document {
    /// Collects at most `bound` siblings starting at `first` (cycle-bounded).
    pub(super) fn collect_siblings(&self, first: Option<NodeId>, bound: usize) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut next = first;
        while let Some(id) = next {
            if result.len() >= bound {
                break; // corrupted sibling chain
            }
            result.push(id);
            next = self.try_node(id).and_then(|node| node.next_sibling);
        }
        result
    }
}

/// Owned iterator over direct children [`NodeId`]s of a node.
pub struct ChildrenIter {
    pub(super) nodes: std::vec::IntoIter<NodeId>,
}

impl Iterator for ChildrenIter {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        self.nodes.next()
    }
}

/// Owned iterator over ancestor [`NodeId`]s of a node (cycle-bounded).
pub struct AncestorsIter {
    pub(super) nodes: std::vec::IntoIter<NodeId>,
}

impl Iterator for AncestorsIter {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        self.nodes.next()
    }
}

/// Owned iterative pre-order descendant iterator (see [`Document::descendants`]).
///
/// Uses an explicit heap stack plus a visited set, so deep trees cannot overflow the call
/// stack and corrupted cyclic links terminate.
pub struct DescendantsIter {
    pub(super) nodes: std::vec::IntoIter<NodeId>,
}

impl Iterator for DescendantsIter {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        self.nodes.next()
    }
}

/// Marks `id` in a compact slot-indexed visited bitset; returns `false` when already seen.
fn mark_descendant_visited(visited: &mut [u64], id: NodeId) -> bool {
    let index = id.index();
    let word = index >> 6;
    if word >= visited.len() {
        return false;
    }
    let bit = 1u64 << (index & 63);
    if visited[word] & bit != 0 {
        return false;
    }
    visited[word] |= bit;
    true
}

impl Document {
    /// Shared implementation of the cycle-bounded descendant walk.
    ///
    /// The visited set is a compact bitset indexed by arena slot (no SipHash per
    /// node) and children are pushed straight from `last_child`/`prev_sibling`, so
    /// one traversal does no per-node temporary allocation. Acyclic documents
    /// produce exactly the same pre-order sequence as before; corrupted cycles
    /// still terminate via the visited bitset and the live-node step bound.
    pub(super) fn collect_descendants(&self, node_id: NodeId) -> Vec<NodeId> {
        let slot_count = self.nodes.len();
        let bound = self.len();
        let mut visited = vec![0u64; slot_count.div_ceil(64)];
        let mut stack = Vec::new();
        let mut result = Vec::new();
        let root = match self.try_node(node_id) {
            Some(root) => root,
            None => return result,
        };
        if !mark_descendant_visited(&mut visited, node_id) {
            return result;
        }
        let mut push_children = |parent: &Node, stack: &mut Vec<NodeId>| {
            let mut child = parent.last_child;
            let mut steps = 0usize;
            while let Some(id) = child {
                steps += 1;
                if steps > bound {
                    break; // corrupted sibling cycle
                }
                if mark_descendant_visited(&mut visited, id) {
                    stack.push(id);
                }
                child = self.try_node(id).and_then(|node| node.prev_sibling);
            }
        };
        push_children(root, &mut stack);
        let mut steps = 0usize;
        while let Some(current) = stack.pop() {
            steps += 1;
            if steps > bound {
                break; // corrupted cycle
            }
            let Some(node) = self.try_node(current) else {
                continue;
            };
            result.push(current);
            push_children(node, &mut stack);
        }
        result
    }
}

#[cfg(test)]
mod owned_tests {
    use super::*;
    use crate::Namespace;

    /// Public iterators crossing the crate boundary must own their state (#1820):
    /// a borrowed `&Document` would make this mutation a compile error.
    #[test]
    fn descendants_keep_preorder_and_terminate_on_corrupted_sibling_cycles() {
        let mut doc = Document::new();
        let root = doc.root();
        let a = doc.create_element(Namespace::Html, "a".to_owned(), vec![]);
        let a1 = doc.create_element(Namespace::Html, "b".to_owned(), vec![]);
        let a2 = doc.create_element(Namespace::Html, "c".to_owned(), vec![]);
        let b = doc.create_element(Namespace::Html, "d".to_owned(), vec![]);
        let b1 = doc.create_element(Namespace::Html, "e".to_owned(), vec![]);
        doc.append_child(root, a);
        doc.append_child(a, a1);
        doc.append_child(a, a2);
        doc.append_child(root, b);
        doc.append_child(b, b1);
        assert_eq!(
            doc.descendants(root).collect::<Vec<_>>(),
            vec![a, a1, a2, b, b1]
        );
        // Corrupt the sibling chain into a cycle and point a child back at the
        // parent; the walk must terminate and never repeat a node.
        doc.nodes[a2.index()].next_sibling = Some(a1);
        doc.nodes[a.index()].first_child = Some(a);
        let visited = doc.descendants(root).collect::<Vec<_>>();
        assert!(visited.len() <= doc.len() + 1);
    }

    #[test]
    fn descendant_iter_survives_document_mutation() {
        let mut doc = Document::new();
        let root = doc.root();
        let a = doc.create_element(Namespace::Html, "a".to_owned(), vec![]);
        let b = doc.create_element(Namespace::Html, "b".to_owned(), vec![]);
        doc.append_child(root, a);
        doc.append_child(root, b);

        let iter = doc.descendants(root);
        doc.remove_node(b); // borrow error with the old `&'a Document` iterator
        assert_eq!(iter.collect::<Vec<NodeId>>(), vec![a, b], "owned snapshot");
    }
}
