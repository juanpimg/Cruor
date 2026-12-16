//! Adapter from the laid-out box tree to the fragment tree.
//!
//! This is the only place that knows how [`LayoutBox`] maps onto the
//! format-independent [`Fragment`] model: the fragment builder itself stays
//! free of layout types so it can be exercised by the integration tests
//! without widening the public API (Servo Book: Layout 2020).

use megi_core::NodeId;
use megi_core::geometry::Rect;
use megi_css::Position;

use crate::box_tree::{BoxType, LayoutBox};
use crate::fragment::{FragmentKind, FragmentSource, FragmentTree};

impl FragmentSource for LayoutBox {
    fn source_node(&self) -> Option<NodeId> {
        self.node_id()
    }

    fn source_rect(&self) -> Rect {
        self.dimensions.border_box()
    }

    fn source_kind(&self) -> FragmentKind {
        match &self.box_type {
            BoxType::LineBox => FragmentKind::Line,
            BoxType::TextNode(_) => FragmentKind::Text,
            _ => FragmentKind::Box,
        }
    }

    fn source_is_out_of_flow(&self) -> bool {
        matches!(self.position, Position::Absolute | Position::Fixed)
    }

    fn source_children(&self) -> &[Self] {
        &self.children
    }
}

/// Builds the fragment tree of a laid-out document.
///
/// The serial and parallel layout routes both end in the same [`LayoutBox`]
/// tree, so they share this producer.
pub(crate) fn build(root: &LayoutBox) -> FragmentTree {
    FragmentTree::from_source(root)
}
