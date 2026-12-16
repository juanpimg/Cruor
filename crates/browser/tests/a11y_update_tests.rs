//! Incremental accessibility updates (AccessKit `TreeUpdate` pattern).
//!
//! Written but not executed: this work package runs without cargo.
// PENDING_VERIFY: cargo test -p megi-browser --test a11y_update_tests

use megi_browser::a11y::{A11yNode, AccessibilityTree, SnapshotNode, TreeId, diff};
use megi_webview::core::NodeId;

fn id(index: usize) -> NodeId {
    NodeId::from_index(index)
}

fn node(
    index: usize,
    parent: Option<usize>,
    role: &str,
    name: &str,
    children: &[usize],
) -> A11yNode {
    A11yNode {
        snapshot: SnapshotNode {
            id: id(index),
            parent: parent.map(id),
            role: role.to_owned(),
            name: name.to_owned(),
            disabled: false,
            hidden: false,
            focusable: matches!(role, "button" | "link"),
            checked: None,
            pressed: None,
            expanded: None,
            level: None,
            value: None,
            live: None,
            description: String::new(),
        },
        children: children.iter().copied().map(id).collect(),
    }
}

fn tree(nodes: Vec<A11yNode>) -> AccessibilityTree {
    AccessibilityTree::new(TreeId::ROOT, None, nodes)
}

#[test]
fn renaming_one_node_updates_only_that_node() {
    let old = tree(vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Save", &[]),
    ]);
    let new = tree(vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Saved", &[]),
    ]);

    let update = diff(&old, &new);

    assert_eq!(update.tree_id, old.tree_id);
    assert_eq!(
        update.nodes,
        vec![(id(2), new.nodes[1].clone())],
        "only the renamed node is published, and it is published complete"
    );
    assert!(update.focused.is_none(), "focus did not change");
}

#[test]
fn adding_a_child_sends_the_complete_node() {
    let old = tree(vec![node(1, None, "main", "", &[])]);
    let new = tree(vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Send", &[]),
    ]);

    let update = diff(&old, &new);

    let (updated_id, child) = update
        .nodes
        .iter()
        .find(|(node, _)| *node == id(2))
        .expect("the added child is published");
    assert_eq!(*updated_id, id(2));
    assert_eq!(
        child, &new.nodes[1],
        "the whole node is sent, never a field delta"
    );
    assert!(
        update.nodes.iter().any(|(node, _)| *node == id(1)),
        "the parent's child list changed, so AccessKit needs the parent too"
    );
}

#[test]
fn unchanged_trees_generate_an_empty_update() {
    let current = tree(vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Save", &[]),
    ]);

    let update = diff(&current, &current);

    assert_eq!(update.tree_id, current.tree_id);
    assert!(update.is_empty(), "nothing changed: {update:?}");
    assert!(update.nodes.is_empty());
    assert!(update.focused.is_none());
}

#[test]
fn focus_change_is_reported_without_resending_nodes() {
    let nodes = vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Save", &[]),
    ];
    let old = AccessibilityTree::new(TreeId::ROOT, None, nodes.clone());
    let new = AccessibilityTree::new(TreeId::ROOT, Some(id(2)), nodes);

    let update = diff(&old, &new);

    assert_eq!(update.focused, Some(id(2)));
    assert!(update.nodes.is_empty(), "focus is not a node change");
}

#[test]
fn removing_a_child_refreshes_the_parent_instead_of_the_removed_node() {
    let old = tree(vec![
        node(1, None, "main", "", &[2]),
        node(2, Some(1), "button", "Gone", &[]),
    ]);
    let new = tree(vec![node(1, None, "main", "", &[])]);

    let update = diff(&old, &new);

    assert_eq!(
        update.nodes,
        vec![(id(1), new.nodes[0].clone())],
        "the parent is resent with its new child list"
    );
    assert!(
        !update.nodes.iter().any(|(node, _)| *node == id(2)),
        "a removed node is never published"
    );
}

#[test]
fn a_new_tree_id_resends_every_node_and_focus() {
    let old = AccessibilityTree::new(TreeId(1), None, vec![node(1, None, "main", "", &[])]);
    let new = AccessibilityTree::new(TreeId(2), Some(id(1)), vec![node(1, None, "main", "", &[])]);

    let update = diff(&old, &new);

    assert_eq!(update.tree_id, TreeId(2));
    assert_eq!(update.nodes.len(), 1);
    assert_eq!(
        update.focused,
        Some(id(1)),
        "a fresh tree must establish focus"
    );
}

#[test]
fn from_snapshot_derives_children_from_parent_links() {
    let document = megi_webview::html::parse_document("<main><button>Send</button></main>", true);
    let body = document.body().expect("body");

    let tree = AccessibilityTree::from_snapshot(TreeId::ROOT, None, &document, body);

    let main = tree
        .nodes
        .iter()
        .find(|node| node.snapshot.role == "main")
        .expect("main node");
    let button = tree
        .nodes
        .iter()
        .find(|node| node.snapshot.role == "button")
        .expect("button node");
    assert!(main.children.contains(&button.id()));
    assert_eq!(button.snapshot.parent, Some(main.id()));
}
