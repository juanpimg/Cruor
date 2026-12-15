//! `display: contents` flattening shared by the sequential and parallel box-tree
//! builders.
//!
//! CSS Display 3 §2.5 ("Box Generation: the `none` and `contents` keywords"):
//! "The element itself does not generate any boxes, but its children and
//! pseudo-elements still generate boxes and text sequences as normal. For the
//! purposes of box generation and layout, the element must be treated as if it
//! had been replaced in the element tree by its contents." The rule applies at
//! every nesting level, so a wrapper must be flattened at every level of its
//! chain — and because the element generates no box, it consumes no box depth.

use super::*;

/// Slot-indexed view of the per-element computed styles used while building the
/// box tree. The public layout entry points receive a `HashMap<NodeId, ComputedStyle>`;
/// looking every element child up in that map costs ~10 ms on large documents, so the
/// tree builder indexes it once per pass and then does O(1) array lookups. Entries whose
/// arena slot is out of range or belongs to a different generation fall back to the map,
/// preserving exact key semantics.
pub(super) struct StyleTable<'a> {
    slots: Vec<Option<(NodeId, &'a ComputedStyle)>>,
    fallback: &'a HashMap<NodeId, ComputedStyle>,
}

impl<'a> StyleTable<'a> {
    pub(super) fn new(doc: &Document, styles: &'a HashMap<NodeId, ComputedStyle>) -> Self {
        let mut slots: Vec<Option<(NodeId, &'a ComputedStyle)>> = vec![None; doc.len()];
        for (&id, style) in styles {
            let index = id.index();
            if index < slots.len() {
                slots[index] = Some((id, style));
            }
        }
        Self {
            slots,
            fallback: styles,
        }
    }

    #[inline]
    pub(super) fn get(&self, node_id: NodeId) -> Option<&'a ComputedStyle> {
        if let Some(Some((id, style))) = self.slots.get(node_id.index())
            && *id == node_id
        {
            return Some(*style);
        }
        self.fallback.get(&node_id)
    }
}

/// Visits every box-generating child of `node_id` in tree order, hoisting the
/// children of `display: contents` elements in their place.
///
/// `visit` receives the node id of a node that does generate a box; the caller
/// builds it one level below the box being built (`depth + 1`), exactly like a
/// direct child, because a `contents` wrapper has been treated as replaced by its
/// contents. Only box-generating ancestors are charged against
/// `MAX_TREE_BUILD_DEPTH`: a chain of wrappers can be deeper than that allowance
/// and its content still paints, which is the point — an earlier version spent
/// the budget on the wrappers and returned without visiting anything, so the
/// whole subtree vanished from the box tree.
///
/// The walk keeps its own explicit stack instead of recursing: a programmatically
/// built DOM can nest wrappers arbitrarily deep, and hoisting must cost heap, not
/// Rust stack. Nothing here truncates the chain, so there is nothing to report.
/// The sequential builder in `box_for_node.rs` hoists inline for the same reason
/// and to keep its per-box call chain one frame deep.
pub(super) fn visit_hoisted_children(
    doc: &Document,
    node_id: NodeId,
    styles: &StyleTable<'_>,
    visit: &mut impl FnMut(NodeId),
) {
    let first = doc.node(node_id).first_child;
    if !siblings_contain_contents(doc, styles, first) {
        // Common case: nothing to hoist, so walk the sibling chain directly and
        // keep the hot path allocation-free.
        let mut child = first;
        while let Some(child_id) = child {
            visit(child_id);
            child = doc.node(child_id).next_sibling;
        }
        return;
    }
    let mut stack: Vec<NodeId> = Vec::new();
    push_children_reversed(doc, first, &mut stack);
    while let Some(child_id) = stack.pop() {
        if is_contents(styles, child_id) {
            push_children_reversed(doc, doc.node(child_id).first_child, &mut stack);
        } else {
            visit(child_id);
        }
    }
}

fn siblings_contain_contents(
    doc: &Document,
    styles: &StyleTable<'_>,
    first: Option<NodeId>,
) -> bool {
    let mut child = first;
    while let Some(child_id) = child {
        if is_contents(styles, child_id) {
            return true;
        }
        child = doc.node(child_id).next_sibling;
    }
    false
}

pub(super) fn is_contents(styles: &StyleTable<'_>, node_id: NodeId) -> bool {
    styles
        .get(node_id)
        .is_some_and(|style| style.display == Display::Contents)
}

/// Appends the sibling chain starting at `first` so that `Vec::pop` yields it in
/// document order.
pub(super) fn push_children_reversed(
    doc: &Document,
    first: Option<NodeId>,
    stack: &mut Vec<NodeId>,
) {
    let start = stack.len();
    let mut child = first;
    while let Some(child_id) = child {
        stack.push(child_id);
        child = doc.node(child_id).next_sibling;
    }
    stack[start..].reverse();
}
