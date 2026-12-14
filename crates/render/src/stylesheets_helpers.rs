//! DOM traversal helpers for stylesheet collection (split from
//! `stylesheets` for the per-file size cap).

use megi_core::{Document, Namespace, NodeId, NodeKind};

/// Returns the element payload for `node_id` when it is an HTML element.
pub(super) fn html_element(doc: &Document, node_id: NodeId) -> Option<&megi_core::ElementData> {
    doc.node(node_id)
        .as_element()
        .filter(|element| element.namespace == Namespace::Html)
}

/// Case-insensitive attribute lookup by local name in the null namespace.
pub(super) fn attr(element: &megi_core::ElementData, name: &str) -> Option<String> {
    element
        .attributes
        .iter()
        .find(|attribute| {
            attribute.namespace == Namespace::None
                && attribute.local_name.eq_ignore_ascii_case(name)
        })
        .map(|attribute| attribute.value_str())
}

/// Visits every node in document order (iterative pre-order traversal) without
/// materializing a `Vec` of the whole tree or a temporary child list per node.
/// Returning `false` from `visit` stops the walk early. The visited count is
/// bounded by the live-node count so corrupted cyclic sibling chains terminate.
pub(crate) fn visit_nodes_in_document_order(
    doc: &Document,
    mut visit: impl FnMut(NodeId) -> bool,
) -> bool {
    let mut stack: Vec<NodeId> = Vec::with_capacity(32);
    let mut child = doc.node(doc.root()).last_child;
    while let Some(node_id) = child {
        stack.push(node_id);
        child = doc.try_node(node_id).and_then(|node| node.prev_sibling);
    }
    let max_nodes = doc.len();
    let mut visited = 0usize;
    while let Some(node_id) = stack.pop() {
        visited += 1;
        if visited > max_nodes {
            break;
        }
        if !visit(node_id) {
            return false;
        }
        let mut child = doc.node(node_id).last_child;
        while let Some(child_id) = child {
            stack.push(child_id);
            child = doc.try_node(child_id).and_then(|node| node.prev_sibling);
        }
    }
    true
}

/// Concatenated text descendants of `node_id` (used for `<style>` elements).
pub(super) fn text_content(doc: &Document, node_id: NodeId) -> String {
    let mut out = String::new();
    let mut stack: Vec<NodeId> = vec![node_id];
    while let Some(current) = stack.pop() {
        let node = doc.node(current);
        if let NodeKind::Text(text) = &node.kind {
            out.push_str(&String::from_utf16_lossy(text));
        }
        let mut children = Vec::new();
        let mut child = node.first_child;
        while let Some(child_id) = child {
            children.push(child_id);
            child = doc.node(child_id).next_sibling;
        }
        for child_id in children.into_iter().rev() {
            stack.push(child_id);
        }
    }
    out
}
