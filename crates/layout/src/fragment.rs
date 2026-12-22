//! Fragment tree: the intermediate representation between the box tree and the
//! display list (Servo Book: Layout 2020, "box tree → fragment tree → display
//! list").
//!
//! Layout produces one fragment per box, but a box that crosses a line, column
//! or page boundary is represented by several fragments that share one
//! [`FragmentId`]. Absolutely and fixed positioned boxes are laid out
//! separately: their original tree slot keeps a [`Fragment::AbsposPlaceholder`]
//! so tree order (and with it the bookkeeping paint order relies on) survives
//! the hoisting, exactly like Servo's `AbsoluteOrFixedPositioned` fragment.
//!
//! The module is deliberately self-contained (only `megi_core` geometry and
//! `std`): the integration tests compile this file directly to exercise the
//! fragment algorithms without widening the crate's public API, and the crate
//! adapter lives in `fragment_layout.rs`.

// The paint-order projection is the display-list contract, but `megi-paint`
// still consumes `LayoutBox`: until the `layout → display` edge is approved
// (AGENTS.md §3) the projection has no in-crate caller, only the fragment
// tests. Keeping it here, crate-private and lint-allowed, is cheaper than
// widening the public API for a consumer that does not exist yet.
#![allow(dead_code)]

use std::collections::HashMap;
use std::ops::Range;

use megi_core::NodeId;
use megi_core::geometry::Rect;

/// Identity of the box a fragment belongs to.
///
/// Every piece produced by splitting one box keeps the same id, so consumers
/// can group the pieces again (Servo Book: Layout 2020, fragmenting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FragmentId(pub(crate) u32);

/// What a fragment represents in the fragment tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FragmentKind {
    /// Principal fragment of a box (block container, inline box, replaced box…).
    Box,
    /// Line box fragment produced by an inline formatting context.
    Line,
    /// Text run fragment.
    Text,
    /// Slot kept in the original tree position of a hoisted out-of-flow box.
    AbsposPlaceholder,
}

/// Shared payload of the in-flow fragment variants.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FragmentNode {
    pub(crate) id: FragmentId,
    pub(crate) node: Option<NodeId>,
    /// Border-box rectangle in absolute layout coordinates.
    pub(crate) rect: Rect,
    /// Half-open range of line boxes covered by this piece (empty for boxes
    /// that contain no line boxes).
    pub(crate) lines: Range<u32>,
    pub(crate) children: Vec<Fragment>,
}

/// Placeholder left in the tree for an absolutely/fixed positioned box.
///
/// The box itself is laid out out of flow and stored in
/// [`FragmentTree::abspos`]; keeping a marker in its original slot preserves
/// the tree order the display-list producer walks (Servo Book: Layout 2020).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AbsposPlaceholder {
    pub(crate) id: FragmentId,
    pub(crate) node: Option<NodeId>,
    /// Static-position rectangle recorded where the box appeared in tree order.
    pub(crate) rect: Rect,
    pub(crate) lines: Range<u32>,
    /// Index into [`FragmentTree::abspos`].
    pub(crate) abspos_index: usize,
}

/// One piece of a laid-out box.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Fragment {
    Box(FragmentNode),
    Line(FragmentNode),
    Text(FragmentNode),
    AbsposPlaceholder(AbsposPlaceholder),
}

impl Fragment {
    /// Identity shared by every piece of the same box.
    pub(crate) fn id(&self) -> FragmentId {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => node.id,
            Fragment::AbsposPlaceholder(placeholder) => placeholder.id,
        }
    }

    /// DOM node this fragment came from, when the source box maps to one.
    pub(crate) fn node(&self) -> Option<NodeId> {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => node.node,
            Fragment::AbsposPlaceholder(placeholder) => placeholder.node,
        }
    }

    /// Border-box rectangle in absolute layout coordinates.
    pub(crate) fn rect(&self) -> Rect {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => node.rect,
            Fragment::AbsposPlaceholder(placeholder) => placeholder.rect,
        }
    }

    /// Half-open range of line boxes covered by this piece.
    pub(crate) fn lines(&self) -> Range<u32> {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => node.lines.clone(),
            Fragment::AbsposPlaceholder(placeholder) => placeholder.lines.clone(),
        }
    }

    /// Classification of this fragment.
    pub(crate) fn kind(&self) -> FragmentKind {
        match self {
            Fragment::Box(_) => FragmentKind::Box,
            Fragment::Line(_) => FragmentKind::Line,
            Fragment::Text(_) => FragmentKind::Text,
            Fragment::AbsposPlaceholder(_) => FragmentKind::AbsposPlaceholder,
        }
    }

    /// Child fragments in tree order (empty for placeholders).
    pub(crate) fn children(&self) -> &[Fragment] {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => &node.children,
            Fragment::AbsposPlaceholder(_) => &[],
        }
    }

    /// Splits this fragment at `line`, the first line box of the second piece.
    ///
    /// Both pieces keep the same [`FragmentId`] and DOM node: they are two
    /// fragments of one box, as when an inline box crosses a line break
    /// (Servo Book: Layout 2020, "fragmenting"). `second_rect` is the
    /// border-box rectangle the second piece must occupy.
    ///
    /// Returns `None` for placeholders and when `line` is not strictly inside
    /// this fragment's line range.
    pub(crate) fn split(&self, line: u32, second_rect: Rect) -> Option<(Fragment, Fragment)> {
        if matches!(self, Fragment::AbsposPlaceholder(_)) {
            return None;
        }
        let lines = self.lines();
        if line <= lines.start || line >= lines.end {
            return None;
        }
        let mut first = self.clone();
        let mut second = self.clone();
        {
            let node = first.in_flow_mut()?;
            node.lines = lines.start..line;
            // The first piece stops where the second starts; never grow it.
            let height = (second_rect.y - node.rect.y).max(0.0);
            node.rect.height = height.min(node.rect.height);
            node.children.clear();
        }
        {
            let node = second.in_flow_mut()?;
            node.lines = line..lines.end;
            node.rect = second_rect;
            node.children.clear();
        }
        for child in self.children() {
            if child.lines().end <= line {
                push_child(&mut first, child.clone());
            } else if child.lines().start >= line {
                push_child(&mut second, child.clone());
            } else if let Some((head, tail)) = child.split(line, second_rect) {
                push_child(&mut first, head);
                push_child(&mut second, tail);
            } else {
                // Not splittable (a placeholder): it paints independently of
                // line splitting, so it stays with the first piece.
                push_child(&mut first, child.clone());
            }
        }
        Some((first, second))
    }

    fn in_flow_mut(&mut self) -> Option<&mut FragmentNode> {
        match self {
            Fragment::Box(node) | Fragment::Line(node) | Fragment::Text(node) => Some(node),
            Fragment::AbsposPlaceholder(_) => None,
        }
    }
}

fn push_child(fragment: &mut Fragment, child: Fragment) {
    if let Some(node) = fragment.in_flow_mut() {
        node.children.push(child);
    }
}

/// Result of fragmenting a laid-out box tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FragmentTree {
    /// In-flow fragments in tree order (the root fragment of each formatting
    /// context; a whole document has exactly one).
    nodes: Vec<Fragment>,
    /// Hoisted absolutely/fixed positioned fragments in pre-order.
    abspos: Vec<Fragment>,
}

impl FragmentTree {
    /// Fragments the source tree.
    ///
    /// The same code runs for the serial and the parallel layout routes: the
    /// source tree is already laid out, so fragmenting is a pure walk.
    pub(crate) fn from_source<S: FragmentSource>(root: &S) -> Self {
        let mut builder = Builder::new();
        let mut next_line = 0;
        let root = builder.build(root, None, &mut next_line);
        builder.finish(root)
    }

    /// In-flow root fragments.
    pub(crate) fn root(&self) -> Option<&Fragment> {
        self.nodes.first()
    }

    /// Hoisted out-of-flow fragments, in the pre-order they were laid out.
    pub(crate) fn abspos(&self) -> &[Fragment] {
        &self.abspos
    }

    /// Resolves a placeholder to the fragment it stands for.
    ///
    /// Any other fragment is returned unchanged. Lifetimes are tied to the
    /// shorter of the tree and the fragment borrow, both of which come from
    /// this tree at every call site.
    pub(crate) fn resolve<'a>(&'a self, fragment: &'a Fragment) -> &'a Fragment {
        match fragment {
            Fragment::AbsposPlaceholder(placeholder) => self
                .abspos
                .get(placeholder.abspos_index)
                .unwrap_or(fragment),
            other => other,
        }
    }

    /// Order in which the display-list producer walks the tree.
    ///
    /// In-flow fragments come first with placeholders in their original slot;
    /// hoisted out-of-flow fragments follow in the positioned phase (Servo
    /// Book: Layout 2020). Stacking by `z-index` stays a paint concern.
    pub(crate) fn paint_order(&self) -> Vec<&Fragment> {
        let mut order = Vec::with_capacity(self.nodes.len() + self.abspos.len());
        // Iterative pre-order: fragments can be as deep as the box tree.
        let mut stack: Vec<&Fragment> = self.nodes.iter().chain(&self.abspos).collect();
        stack.reverse();
        while let Some(fragment) = stack.pop() {
            order.push(fragment);
            for child in fragment.children().iter().rev() {
                stack.push(child);
            }
        }
        order
    }
}

/// Minimal view of a box tree that the fragment builder needs.
///
/// Implemented by `LayoutBox` through the crate adapter in `fragment_layout.rs`;
/// tests may implement it for their own trees.
pub(crate) trait FragmentSource: Sized {
    /// DOM node of this box, when it maps to one.
    fn source_node(&self) -> Option<NodeId>;
    /// Border-box rectangle in absolute layout coordinates.
    fn source_rect(&self) -> Rect;
    /// In-flow fragment class of this box.
    fn source_kind(&self) -> FragmentKind;
    /// `true` for absolutely/fixed positioned boxes (hoisted out of the tree).
    fn source_is_out_of_flow(&self) -> bool;
    /// Child boxes in tree order.
    fn source_children(&self) -> &[Self];
}

/// Mutable state of one fragmenting pass.
#[derive(Default)]
struct Builder {
    /// Slots reserved in pre-order; `None` until the fragment is complete.
    abspos: Vec<Option<Fragment>>,
    ids: HashMap<(NodeId, FragmentKind), FragmentId>,
    next_id: u32,
}

impl Builder {
    fn new() -> Self {
        Self::default()
    }

    fn fresh_id(&mut self) -> FragmentId {
        let id = FragmentId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Pieces of one DOM box share an id so splitting can be observed later.
    fn id_for(&mut self, node: Option<NodeId>, kind: FragmentKind) -> FragmentId {
        let Some(node) = node else {
            return self.fresh_id();
        };
        if let Some(id) = self.ids.get(&(node, kind)) {
            return *id;
        }
        let id = self.fresh_id();
        self.ids.insert((node, kind), id);
        id
    }

    fn build<S: FragmentSource>(
        &mut self,
        source: &S,
        line: Option<u32>,
        next_line: &mut u32,
    ) -> Fragment {
        let kind = source.source_kind();
        debug_assert_ne!(kind, FragmentKind::AbsposPlaceholder);
        let id = self.id_for(source.source_node(), kind);
        if source.source_is_out_of_flow() {
            // Reserve the slot first so nested out-of-flow fragments get
            // higher indices and the positioned phase stays in pre-order.
            let index = self.abspos.len();
            self.abspos.push(None);
            let fragment = self.build_in_flow(source, kind, id, line);
            self.abspos[index] = Some(fragment);
            return Fragment::AbsposPlaceholder(AbsposPlaceholder {
                id,
                node: source.source_node(),
                rect: source.source_rect(),
                lines: line.map_or(0..0, one_line),
                abspos_index: index,
            });
        }
        // A line box consumes the next line index of its formatting context.
        let line = if kind == FragmentKind::Line {
            let index = *next_line;
            *next_line += 1;
            Some(index)
        } else {
            line
        };
        self.build_in_flow(source, kind, id, line)
    }

    fn build_in_flow<S: FragmentSource>(
        &mut self,
        source: &S,
        kind: FragmentKind,
        id: FragmentId,
        line: Option<u32>,
    ) -> Fragment {
        let mut next_line = 0;
        let mut children = Vec::with_capacity(source.source_children().len());
        for child in source.source_children() {
            children.push(self.build(child, line, &mut next_line));
        }
        let node = FragmentNode {
            id,
            node: source.source_node(),
            rect: source.source_rect(),
            lines: line_range(line, &children),
            children,
        };
        match kind {
            FragmentKind::Line => Fragment::Line(node),
            FragmentKind::Text => Fragment::Text(node),
            FragmentKind::Box | FragmentKind::AbsposPlaceholder => Fragment::Box(node),
        }
    }

    fn finish(self, root: Fragment) -> FragmentTree {
        FragmentTree {
            nodes: vec![root],
            abspos: self.abspos.into_iter().flatten().collect(),
        }
    }
}

/// Half-open line range of the single line `line`.
fn one_line(line: u32) -> Range<u32> {
    line..line.saturating_add(1)
}

/// Line range covered by a fragment: its own line when it sits in one, or the
/// union of its children's ranges otherwise.
fn line_range(line: Option<u32>, children: &[Fragment]) -> Range<u32> {
    if let Some(line) = line {
        return one_line(line);
    }
    let mut range: Option<Range<u32>> = None;
    for child in children {
        let child = child.lines();
        if child.start >= child.end {
            continue;
        }
        range = Some(match range {
            Some(acc) => acc.start.min(child.start)..acc.end.max(child.end),
            None => child,
        });
    }
    range.unwrap_or(0..0)
}
