//! Incremental accessibility tree updates.
//!
//! AccessKit represents the UI as a tree of complete nodes: a node that is
//! added or changed in any way (including its child list) is sent in full,
//! never as a field delta, and the platform adapter keeps the rest of the tree
//! in its central cache. [`diff`] turns two states of Megi's accessibility tree
//! into the minimal [`A11yUpdate`] a backend has to publish.
//!
//! // Servo Book: AccessKit TreeUpdate

use std::collections::HashMap;

use super::*;

/// Identity of one accessibility tree.
///
/// Mirrors `accesskit::TreeId`: every top-level browsing context (or the
/// browser UI) publishes its own tree, and node ids are only unique inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TreeId(pub u64);

impl TreeId {
    /// The application's root tree (browser chrome), like `accesskit::TreeId::ROOT`.
    pub const ROOT: TreeId = TreeId(0);
}

/// One node of a Megi accessibility tree, ready to be published to AccessKit.
///
/// An AccessKit node is complete: it carries its own properties *and* its child
/// ids. The properties come from the DOM snapshot (#1516); `children` is the
/// exposed subtree derived from each node's `parent` link, in document order.
/// Because children are part of the node, adding or removing a child also marks
/// its parent as changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A11yNode {
    /// DOM-derived properties: identity, parent, role, name and widget states.
    pub snapshot: SnapshotNode,
    /// Exposed children, in document order.
    pub children: Vec<NodeId>,
}

impl A11yNode {
    /// DOM node id this accessibility node stands for.
    pub fn id(&self) -> NodeId {
        self.snapshot.id
    }
}

/// Complete accessibility tree of one [`TreeId`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessibilityTree {
    /// Identity the node ids belong to.
    pub tree_id: TreeId,
    /// Node that currently has keyboard focus, if any.
    pub focused: Option<NodeId>,
    /// Nodes in document order (the order [`snapshot`] produces).
    pub nodes: Vec<A11yNode>,
}

impl AccessibilityTree {
    /// Builds a tree from already exposed nodes.
    pub fn new(tree_id: TreeId, focused: Option<NodeId>, nodes: Vec<A11yNode>) -> Self {
        Self {
            tree_id,
            focused,
            nodes,
        }
    }

    /// Builds the tree of the DOM under `root`, deriving child lists from the
    /// `parent` links of [`snapshot`] (nodes without an exposed parent are
    /// top-level entries).
    pub fn from_snapshot(
        tree_id: TreeId,
        focused: Option<NodeId>,
        document: &Document,
        root: NodeId,
    ) -> Self {
        let snapshots = snapshot(document, root);
        let mut children: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for node in &snapshots {
            if let Some(parent) = node.parent {
                children.entry(parent).or_default().push(node.id);
            }
        }
        let nodes = snapshots
            .into_iter()
            .map(|snapshot| A11yNode {
                children: children.remove(&snapshot.id).unwrap_or_default(),
                snapshot,
            })
            .collect();
        Self::new(tree_id, focused, nodes)
    }
}

/// Minimal change set that takes a platform adapter from one tree state to the
/// next: the Megi form of `accesskit::TreeUpdate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct A11yUpdate {
    /// Tree the update applies to.
    pub tree_id: TreeId,
    /// Focus to publish: `Some` only when it changed, or on a full resend.
    /// `None` means the adapter's cached focus is still current. AccessKit
    /// requires a focused node, so a backend falls back to the root when
    /// nothing is focused.
    pub focused: Option<NodeId>,
    /// Changed nodes, each one complete; unchanged nodes are never resent.
    pub nodes: Vec<(NodeId, A11yNode)>,
}

impl A11yUpdate {
    /// Whether the update publishes nothing (the adapter is already current).
    pub fn is_empty(&self) -> bool {
        self.focused.is_none() && self.nodes.is_empty()
    }
}

/// Computes the minimal update that turns `old` into `new`.
///
/// A node is published when it appears, when its child list changed (a child
/// was added or removed), or when any of its properties changed; every
/// published node is sent complete. Unchanged nodes are not resent. A
/// different `tree_id` means the adapter has never seen this tree, so every
/// node is sent and focus is established. Removed nodes disappear through the
/// refreshed child list of their parent; when the whole document is replaced,
/// assign a fresh `tree_id` so the adapter rebuilds the tree from scratch.
pub fn diff(old: &AccessibilityTree, new: &AccessibilityTree) -> A11yUpdate {
    if old.tree_id != new.tree_id {
        return A11yUpdate {
            tree_id: new.tree_id,
            focused: new.focused,
            nodes: new
                .nodes
                .iter()
                .map(|node| (node.id(), node.clone()))
                .collect(),
        };
    }
    let old_by_id: HashMap<NodeId, &A11yNode> =
        old.nodes.iter().map(|node| (node.id(), node)).collect();
    let mut changed = Vec::new();
    for node in &new.nodes {
        match old_by_id.get(&node.id()) {
            Some(previous) if *previous == node => {}
            _ => changed.push((node.id(), node.clone())),
        }
    }
    let focused = if old.focused != new.focused {
        new.focused
    } else {
        None
    };
    A11yUpdate {
        tree_id: new.tree_id,
        focused,
        nodes: changed,
    }
}
