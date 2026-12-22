//! Fragment tree tests (Servo Book: Layout 2020: box tree → fragment tree →
//! display list).
//!
//! `Fragment`/`FragmentTree` are crate-private by design: the public paint
//! contract is still `LayoutBox`. This integration test therefore compiles the
//! real `src/fragment.rs` into the test crate instead of duplicating it, and
//! provides the same `FragmentSource` view of `LayoutBox` that the crate
//! adapter (`src/fragment_layout.rs`) provides in production.
//!
//! PENDING_VERIFY: cargo test -p megi-layout --test fragment_tests

#[path = "../src/fragment.rs"]
mod fragment;

use std::collections::HashMap;

use megi_core::{Document, Namespace, NodeId};
use megi_css::{ComputedStyle, Display, Length, Position};
use megi_layout::{BoxType, LayoutBox, Rect, layout_document, layout_document_parallel};

use fragment::{Fragment, FragmentId, FragmentKind, FragmentNode, FragmentSource, FragmentTree};

const VIEWPORT: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};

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

fn block_style(width: Length, height: Length) -> ComputedStyle {
    let mut style = ComputedStyle::initial();
    style.display = Display::Block;
    style.width = width;
    style.height = height;
    // Fixed 16 px text keeps the line-breaking math below deterministic.
    style.font_size = 16.0;
    style
}

fn inline_style() -> ComputedStyle {
    let mut style = ComputedStyle::initial();
    style.display = Display::Inline;
    style.font_size = 16.0;
    style
}

fn document_shell() -> (Document, HashMap<NodeId, ComputedStyle>, NodeId) {
    let mut doc = Document::new();
    let html = doc.create_element(Namespace::Html, "html", vec![]);
    let body = doc.create_element(Namespace::Html, "body", vec![]);
    doc.append_child(doc.root(), html);
    doc.append_child(html, body);

    let mut styles = HashMap::new();
    styles.insert(html, block_style(Length::Auto, Length::Auto));
    styles.insert(body, block_style(Length::Auto, Length::Auto));
    (doc, styles, body)
}

#[test]
fn element_split_by_line_break_yields_two_fragments() {
    let (mut doc, mut styles, body) = document_shell();
    let paragraph = doc.create_element(Namespace::Html, "p", vec![]);
    let span = doc.create_element(Namespace::Html, "span", vec![]);
    let text = doc.create_text_node("aaaa bbbb");
    doc.append_child(body, paragraph);
    doc.append_child(paragraph, span);
    doc.append_child(span, text);

    // 35 px at 16 px font (8 px per character): "aaaa" fits, "bbbb" wraps, so
    // the span crosses exactly one line break and is reopened on the second line.
    styles.insert(paragraph, block_style(Length::Px(35.0), Length::Auto));
    styles.insert(span, inline_style());

    let layout = layout_document(&doc, &styles, VIEWPORT).expect("layout");
    let tree = FragmentTree::from_source(&layout);
    let pieces: Vec<&Fragment> = tree
        .paint_order()
        .into_iter()
        .filter(|fragment| fragment.node() == Some(span))
        .collect();

    assert_eq!(
        pieces.len(),
        2,
        "the span crosses one line break, so it yields two fragments"
    );
    let id = pieces[0].id();
    assert!(
        pieces.iter().all(|fragment| fragment.id() == id),
        "every piece of one box shares its FragmentId"
    );
    assert_ne!(
        pieces[0].lines(),
        pieces[1].lines(),
        "pieces cover different line boxes"
    );
}

#[test]
fn abspos_placeholder_preserves_paint_order() {
    let (mut doc, mut styles, body) = document_shell();
    let before = doc.create_element(Namespace::Html, "div", vec![]);
    let absolute = doc.create_element(Namespace::Html, "div", vec![]);
    let after = doc.create_element(Namespace::Html, "div", vec![]);
    doc.append_child(body, before);
    doc.append_child(body, absolute);
    doc.append_child(body, after);

    styles.insert(before, block_style(Length::Auto, Length::Px(10.0)));
    styles.insert(after, block_style(Length::Auto, Length::Px(10.0)));
    let mut abspos = block_style(Length::Px(20.0), Length::Px(20.0));
    abspos.position = Position::Absolute;
    abspos.top = Length::Px(0.0);
    abspos.left = Length::Px(0.0);
    styles.insert(absolute, abspos);

    let layout = layout_document(&doc, &styles, VIEWPORT).expect("layout");
    let tree = FragmentTree::from_source(&layout);

    assert_eq!(tree.abspos().len(), 1, "one hoisted out-of-flow fragment");
    assert_eq!(tree.abspos()[0].node(), Some(absolute));

    let order: Vec<(Option<NodeId>, FragmentKind)> = tree
        .paint_order()
        .into_iter()
        .map(|fragment| (fragment.node(), fragment.kind()))
        .collect();
    let position = |node: NodeId, kind: FragmentKind| {
        order
            .iter()
            .position(|entry| *entry == (Some(node), kind))
            .expect("fragment in paint order")
    };
    let before_at = position(before, FragmentKind::Box);
    let placeholder_at = position(absolute, FragmentKind::AbsposPlaceholder);
    let after_at = position(after, FragmentKind::Box);
    let painted_at = position(absolute, FragmentKind::Box);

    assert!(
        before_at < placeholder_at,
        "placeholder keeps the original tree slot"
    );
    assert!(
        placeholder_at < after_at,
        "placeholder is not hoisted before later siblings"
    );
    assert!(
        after_at < painted_at,
        "the out-of-flow fragment paints in the positioned phase"
    );

    let placeholder = tree
        .paint_order()
        .into_iter()
        .find(|fragment| fragment.kind() == FragmentKind::AbsposPlaceholder)
        .expect("placeholder fragment");
    assert_eq!(tree.resolve(placeholder).node(), Some(absolute));
}

#[test]
fn parallel_and_serial_routes_build_identical_fragment_trees() {
    let (mut doc, mut styles, body) = document_shell();
    let container = doc.create_element(Namespace::Html, "div", vec![]);
    doc.append_child(body, container);
    styles.insert(container, block_style(Length::Px(300.0), Length::Auto));

    // Enough contiguous in-flow children for the parallel BFC fan-out.
    for _ in 0..20 {
        let child = doc.create_element(Namespace::Html, "div", vec![]);
        doc.append_child(container, child);
        styles.insert(child, block_style(Length::Auto, Length::Px(5.0)));
    }
    let absolute = doc.create_element(Namespace::Html, "div", vec![]);
    doc.append_child(container, absolute);
    let mut abspos = block_style(Length::Px(10.0), Length::Px(10.0));
    abspos.position = Position::Absolute;
    abspos.top = Length::Px(1.0);
    abspos.left = Length::Px(1.0);
    styles.insert(absolute, abspos);

    let paragraph = doc.create_element(Namespace::Html, "p", vec![]);
    let span = doc.create_element(Namespace::Html, "span", vec![]);
    let text = doc.create_text_node("aaaa bbbb cccc dddd");
    doc.append_child(body, paragraph);
    doc.append_child(paragraph, span);
    doc.append_child(span, text);
    styles.insert(paragraph, block_style(Length::Px(40.0), Length::Auto));
    styles.insert(span, inline_style());

    let serial = layout_document(&doc, &styles, VIEWPORT).expect("serial layout");
    let parallel = layout_document_parallel(&doc, &styles, VIEWPORT, 4).expect("parallel layout");

    let serial_fragments = FragmentTree::from_source(&serial);
    let parallel_fragments = FragmentTree::from_source(&parallel);
    assert_trees_match(&serial_fragments, &parallel_fragments);
    assert_eq!(
        paint_keys(&serial_fragments),
        paint_keys(&parallel_fragments)
    );
}

fn paint_keys(tree: &FragmentTree) -> Vec<(u32, FragmentKind)> {
    tree.paint_order()
        .into_iter()
        .map(|fragment| (fragment.id().0, fragment.kind()))
        .collect()
}

fn assert_trees_match(expected: &FragmentTree, actual: &FragmentTree) {
    match (expected.root(), actual.root()) {
        (Some(expected_root), Some(actual_root)) => {
            assert_fragments_match(expected_root, actual_root, "root0");
        }
        (None, None) => {}
        _ => panic!("root presence differs between trees"),
    }
    assert_eq!(
        expected.abspos().len(),
        actual.abspos().len(),
        "abspos count"
    );
    for (index, (expected, actual)) in expected.abspos().iter().zip(actual.abspos()).enumerate() {
        assert_fragments_match(expected, actual, &format!("abspos{index}"));
    }
}

fn assert_fragments_match(expected: &Fragment, actual: &Fragment, path: &str) {
    assert_eq!(expected.id(), actual.id(), "id mismatch at {path}");
    assert_eq!(expected.kind(), actual.kind(), "kind mismatch at {path}");
    assert_eq!(expected.node(), actual.node(), "node mismatch at {path}");
    assert_eq!(
        expected.lines(),
        actual.lines(),
        "line range mismatch at {path}"
    );

    // Parallel workers may sum subpixel values in a different order, so the
    // geometry is compared with the same tolerance the layout parallel tests use.
    let expected_rect = expected.rect();
    let actual_rect = actual.rect();
    let tol = 1e-4_f32
        .max(expected_rect.y.abs() * 2e-6)
        .max(expected_rect.height.abs() * 2e-6);
    assert!(
        (expected_rect.x - actual_rect.x).abs() <= 1e-4
            && (expected_rect.y - actual_rect.y).abs() <= tol
            && (expected_rect.width - actual_rect.width).abs() <= 1e-4
            && (expected_rect.height - actual_rect.height).abs() <= tol,
        "rect mismatch at {path}: expected {expected_rect:?}, got {actual_rect:?} (tol={tol})"
    );

    assert_eq!(
        expected.children().len(),
        actual.children().len(),
        "child count mismatch at {path}"
    );
    for (index, (expected, actual)) in expected
        .children()
        .iter()
        .zip(actual.children())
        .enumerate()
    {
        assert_fragments_match(expected, actual, &format!("{path}/{index}"));
    }
}

#[test]
fn split_produces_two_pieces_that_share_the_fragment_id() {
    let id = FragmentId(7);
    let first_line = Fragment::Text(FragmentNode {
        id,
        node: None,
        rect: Rect::new(0.0, 0.0, 10.0, 10.0),
        lines: 0..1,
        children: Vec::new(),
    });
    let second_line = Fragment::Text(FragmentNode {
        id,
        node: None,
        rect: Rect::new(0.0, 10.0, 10.0, 10.0),
        lines: 1..2,
        children: Vec::new(),
    });
    let spanning = Fragment::Text(FragmentNode {
        id,
        node: None,
        rect: Rect::new(0.0, 0.0, 10.0, 20.0),
        lines: 0..2,
        children: vec![first_line, second_line],
    });

    let second_rect = Rect::new(0.0, 10.0, 10.0, 10.0);
    let (head, tail) = spanning
        .split(1, second_rect)
        .expect("fragment spans line 1");

    assert_eq!(head.id(), id);
    assert_eq!(tail.id(), id);
    assert_eq!(head.lines(), 0..1);
    assert_eq!(tail.lines(), 1..2);
    assert_eq!(head.rect(), Rect::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(tail.rect(), second_rect);
    assert_eq!(head.children().len(), 1);
    assert_eq!(tail.children().len(), 1);
    assert_eq!(head.children()[0].lines(), 0..1);
    assert_eq!(tail.children()[0].lines(), 1..2);

    // A fragment that does not cover the line cannot be split there.
    assert!(head.split(1, second_rect).is_none());
}
