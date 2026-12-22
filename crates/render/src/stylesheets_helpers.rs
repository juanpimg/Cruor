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
pub(super) fn attr(
    document: &megi_core::Document,
    element: &megi_core::ElementData,
    name: &str,
) -> Option<String> {
    element
        .attributes
        .iter()
        .find(|attribute| {
            attribute.namespace == Namespace::None
                && document
                    .name_str(attribute.local_name)
                    .eq_ignore_ascii_case(name)
        })
        .map(|attribute| attribute.value_str())
}

/// Visits every node in document order (iterative pre-order traversal) without
/// materializing a `Vec` of the whole tree or a temporary child list per node.
/// Returning `false` from `visit` stops the walk early. The visited count is
/// bounded by the live-node count so corrupted cyclic sibling chains terminate.
///
/// Each node is resolved from the arena exactly once: pending next-siblings are
/// pushed while descending into the first child and popped when a subtree ends,
/// instead of validating every edge once for the stack and again when popped.
pub(crate) fn visit_nodes_in_document_order(
    doc: &Document,
    mut visit: impl FnMut(NodeId) -> bool,
) -> bool {
    let Some(root) = doc.try_node(doc.root()) else {
        return true;
    };
    let mut current = root.first_child;
    let mut pending: Vec<NodeId> = Vec::with_capacity(8);
    let max_nodes = doc.len();
    let mut visited = 0usize;
    while let Some(node_id) = current {
        visited += 1;
        if visited > max_nodes {
            break;
        }
        let Some(node) = doc.try_node(node_id) else {
            current = pending.pop();
            continue;
        };
        if !visit(node_id) {
            return false;
        }
        if let Some(child) = node.first_child {
            if let Some(next) = node.next_sibling {
                pending.push(next);
            }
            current = Some(child);
        } else if let Some(next) = node.next_sibling {
            current = Some(next);
        } else {
            current = pending.pop();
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

#[cfg(test)]
mod tests {
    use super::*;
    use megi_core::{Attribute, Document, Namespace};

    #[test]
    fn visitor_matches_descendants_preorder() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let body = doc.create_element(Namespace::Html, "body", vec![]);
        let id_a = Attribute::new(doc.name_pool_mut(), "id", "a");
        let a = doc.create_element(Namespace::Html, "div", vec![id_a]);
        let a1 = doc.create_element(Namespace::Html, "span", vec![]);
        let a2 = doc.create_element(Namespace::Html, "p", vec![]);
        let b = doc.create_element(Namespace::Html, "section", vec![]);
        let text = doc.create_node(NodeKind::Text("hello".encode_utf16().collect()));
        for (p, c) in [
            (doc.root(), html),
            (html, body),
            (body, a),
            (a, a1),
            (a, a2),
            (body, b),
            (a2, text),
        ] {
            assert!(doc.append_child(p, c));
        }
        let mut walked = Vec::new();
        assert!(visit_nodes_in_document_order(&doc, |id| {
            walked.push(id);
            true
        }));
        let expected: Vec<NodeId> = doc.descendants(doc.root()).collect();
        assert_eq!(walked, expected);
        let mut early = Vec::new();
        assert!(!visit_nodes_in_document_order(&doc, |id| {
            early.push(id);
            early.len() < 3
        }));
        assert_eq!(early, expected[..3]);
    }
}
