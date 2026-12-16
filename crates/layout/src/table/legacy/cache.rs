//! Per-table reuse of structured cell-content layout.
//!
//! Large tables repeat the same non-trivial cell subtrees (IANA's root database
//! has thousands of identical inline-flex status/type cells). The IFC layout of
//! a cell content box depends only on the cell style, content width, wrap flag,
//! vertical cell edges and the raw cell subtree. This cache keys those inputs
//! structurally (style identity, text, box kinds and flags), stores the laid-out
//! cell children relative to the content origin and the intrinsic content height.
//!
//! Entries are only materialized after a repeated key is seen a second time, so
//! unique cells pay just one structural hash and never clone or retain a template.
//! On a hit the cached children are cloned and their element [`NodeId`]s are
//! remapped onto the current cell's nodes in preorder, keeping paint and
//! hit-testing tied to the real DOM. Cells with plain single-text content, or with
//! positioning, floats, pseudo-elements or non-inline content, use the regular
//! layout path so containing-block and depth-limit semantics stay exact.

use super::*;
use crate::block::{MAX_LAYOUT_DEPTH, current_layout_depth, layout_box_contents};
use megi_core::NodeId;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

const MAX_LAYOUT_ENTRIES: usize = 8192;
/// Largest raw cell subtree the signature accepts; deeper cells use regular layout.
const MAX_SIGNATURE_DEPTH: usize = 32;
/// Cache is skipped while close to the recursion guard so a cached subtree can
/// never bypass the layout depth truncation of the regular walk.
const DEPTH_MARGIN: usize = 64;

#[derive(Default)]
struct U64Hasher(u64);

impl Hasher for U64Hasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for &byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        self.0 = hash;
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

type FastMap<V> = HashMap<u128, V, BuildHasherDefault<U64Hasher>>;

struct LayoutEntry {
    /// Raw element ids of the cell whose layout built the template.
    element_ids: Vec<NodeId>,
    /// Laid out cell children relative to the cell content origin.
    children: Vec<LayoutBox>,
    /// Final content height produced by `layout_box_contents`.
    content_height: f32,
}

/// A cell key and the point at which its layout template may be stored.
/// The key is the 128-bit structural fingerprint (see `hash_signature128`):
/// equality is treated as proof of identical layout inputs, the same trust
/// the CSS sharing context keys use.
struct PendingKey {
    hash: u128,
    element_ids: Vec<NodeId>,
}

enum Probe {
    Hit(Vec<LayoutBox>, f32),
    Miss(PendingKey),
    Skip,
}

pub(super) struct CellCache {
    ids_scratch: Vec<NodeId>,
    /// Fingerprints of signatures seen once; the second sighting lets
    /// `layout_cell` build a template.
    seen: HashSet<u128, BuildHasherDefault<U64Hasher>>,
    layouts: FastMap<LayoutEntry>,
    layout_count: usize,
}

impl CellCache {
    pub(super) fn new() -> Self {
        Self {
            ids_scratch: Vec::new(),
            seen: HashSet::default(),
            layouts: FastMap::default(),
            layout_count: 0,
        }
    }

    pub(super) fn layout_cell(
        &mut self,
        cell: &mut LayoutBox,
        measurer: &dyn TextMeasurer,
        pos: PositioningContext<'_>,
    ) {
        // Plain single-text and empty cells are cheap to lay out directly; their
        // cache hit path would cost about as much as measuring the one line.
        if cell.children.len() <= 1
            && cell
                .children
                .first()
                .is_none_or(|child| matches!(child.box_type, BoxType::TextNode(_)))
        {
            layout_box_contents(cell, None, false, measurer, pos);
            return;
        }
        match self.probe_layout(cell, pos.wrap_long_words) {
            Probe::Hit(children, height) => {
                pos.memo.clear();
                cell.children = children;
                cell.dimensions.content.height = height;
            }
            Probe::Miss(pending) => {
                layout_box_contents(cell, None, false, measurer, pos);
                let height = cell.dimensions.content.height;
                let x = cell.dimensions.content.x;
                let y = cell.dimensions.content.y;
                let mut template = cell.children.clone();
                for child in &mut template {
                    translate_box(child, -x, -y);
                }
                self.insert_layout(pending, template, height);
            }
            Probe::Skip => layout_box_contents(cell, None, false, measurer, pos),
        }
    }

    fn probe_layout(&mut self, cell: &LayoutBox, wrap_long_words: bool) -> Probe {
        if current_layout_depth() + DEPTH_MARGIN >= MAX_LAYOUT_DEPTH {
            return Probe::Skip;
        }
        let width_bits = cell.dimensions.content.width.to_bits();
        // One streaming walk computes the 128-bit fingerprint and collects
        // the element ids in preorder (for the template remap on a hit).
        let mut ids = std::mem::take(&mut self.ids_scratch);
        ids.clear();
        let Some(hash) = hash_signature128(cell, width_bits, wrap_long_words, &mut ids) else {
            self.ids_scratch = ids;
            return Probe::Skip;
        };
        if let Some(entry) = self.layouts.get(&hash) {
            let cloned = clone_remapped_translated(
                &entry.children,
                &entry.element_ids,
                &ids,
                cell.dimensions.content.x,
                cell.dimensions.content.y,
            );
            self.ids_scratch = ids;
            return match cloned {
                Some(children) => Probe::Hit(children, entry.content_height),
                None => Probe::Skip,
            };
        }
        // Delay template materialization until a signature repeats: unique
        // cells only pay the streaming fingerprint above.
        if self.seen.remove(&hash) {
            return Probe::Miss(PendingKey {
                hash,
                element_ids: ids,
            });
        }
        self.seen.insert(hash);
        self.ids_scratch = ids;
        Probe::Skip
    }
    fn insert_layout(&mut self, pending: PendingKey, children: Vec<LayoutBox>, height: f32) {
        if let Some(entry) = self.layouts.get_mut(&pending.hash) {
            entry.element_ids = pending.element_ids;
            entry.children = children;
            entry.content_height = height;
            return;
        }
        if self.layout_count >= MAX_LAYOUT_ENTRIES {
            return;
        }
        self.layout_count += 1;
        self.layouts.insert(
            pending.hash,
            LayoutEntry {
                element_ids: pending.element_ids,
                children,
                content_height: height,
            },
        );
    }
}

/// Folds one 64-bit word into a signature hash (same rotate-xor-multiply
/// family as `hash_key` below).
#[inline]
fn mix_hash(hash: &mut u64, word: u64) {
    *hash = (*hash ^ word)
        .rotate_left(5)
        .wrapping_mul(0x517c_c1b7_2722_0a95);
}
/// Streaming structural fingerprint of a cell (128-bit dual stream over the
/// same fields `encode_box` used to serialize), collecting element ids in
/// preorder for the template remap. Fingerprint equality is treated as
/// proof of identical layout inputs (the same trust as the CSS sharing
/// context keys); the walk gates on `is_cacheable`/depth exactly as before.
fn hash_signature128(
    cell: &LayoutBox,
    width_bits: u32,
    wrap_long_words: bool,
    ids: &mut Vec<NodeId>,
) -> Option<u128> {
    let mut first = 0xcbf2_9ce4_8422_2325u64;
    let mut second = 0x8422_2325_cbf2_9ce4u64;
    mix_both(&mut first, &mut second, style_key(cell));
    mix_both(&mut first, &mut second, u64::from(width_bits));
    mix_both(&mut first, &mut second, u64::from(wrap_long_words));
    for edge in [
        cell.dimensions.padding.top,
        cell.dimensions.padding.bottom,
        cell.dimensions.border.top,
        cell.dimensions.border.bottom,
    ] {
        mix_both(&mut first, &mut second, u64::from(edge.to_bits()));
    }
    mix_both(&mut first, &mut second, cell.children.len() as u64);
    for child in &cell.children {
        hash_box128(child, &mut first, &mut second, ids, 0)?;
    }
    Some((first as u128) << 64 | second as u128)
}

#[inline]
fn mix_both(first: &mut u64, second: &mut u64, word: u64) {
    mix_hash(first, word);
    *second = (*second ^ word.wrapping_add(0x1656_67b1_9e37_79f9))
        .rotate_left(11)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
}

fn hash_box128(
    layout_box: &LayoutBox,
    first: &mut u64,
    second: &mut u64,
    ids: &mut Vec<NodeId>,
    depth: usize,
) -> Option<()> {
    if depth > MAX_SIGNATURE_DEPTH || !is_cacheable(layout_box) {
        return None;
    }
    match &layout_box.box_type {
        BoxType::TextNode(text) => {
            mix_both(first, second, 1);
            mix_both(first, second, style_key(layout_box));
            mix_both(first, second, text.len() as u64);
            let bytes = text.as_bytes();
            let (chunks, remainder) = bytes.as_chunks::<8>();
            for chunk in chunks {
                mix_both(first, second, u64::from_le_bytes(*chunk));
            }
            if !remainder.is_empty() {
                let mut tail = [0u8; 8];
                tail[..remainder.len()].copy_from_slice(remainder);
                mix_both(
                    first,
                    second,
                    u64::from_le_bytes(tail) ^ ((remainder.len() as u64) << 56),
                );
            }
        }
        BoxType::InlineNode(node_id) => {
            mix_both(first, second, 2);
            mix_both(first, second, style_key(layout_box));
            ids.push(*node_id);
        }
        BoxType::InlineBlock(node_id) => {
            mix_both(first, second, 3);
            mix_both(first, second, style_key(layout_box));
            ids.push(*node_id);
        }
        BoxType::Replaced(node_id) => {
            mix_both(first, second, 4);
            mix_both(first, second, style_key(layout_box));
            ids.push(*node_id);
            match layout_box.intrinsic_size {
                Some((width, height)) => {
                    mix_both(first, second, 1);
                    mix_both(first, second, u64::from(width.to_bits()));
                    mix_both(first, second, u64::from(height.to_bits()));
                }
                None => mix_both(first, second, 0),
            }
        }
        BoxType::LineBreak => {
            mix_both(first, second, 5);
            mix_both(first, second, style_key(layout_box));
        }
        _ => return None,
    }
    mix_both(first, second, u64::from(layout_box.colspan));
    mix_both(first, second, u64::from(layout_box.rowspan));
    mix_both(first, second, layout_box.children.len() as u64);
    for child in &layout_box.children {
        hash_box128(child, first, second, ids, depth + 1)?;
    }
    Some(())
}

fn is_cacheable(layout_box: &LayoutBox) -> bool {
    if layout_box.is_float
        || layout_box.float_side != megi_css::Float::None
        || layout_box.position != megi_css::Position::Static
        || layout_box.z_index != 0
        || layout_box.opacity.to_bits() != 1.0_f32.to_bits()
        || layout_box.is_pseudo
        || layout_box.is_top_layer
        || layout_box.backdrop_color.is_some()
        || layout_box.clip.is_some()
        || layout_box.inherited_clip.is_some()
        || layout_box.establishes_stacking_context
    {
        return false;
    }
    layout_box
        .style
        .as_ref()
        .is_none_or(|style| style.position == megi_css::Position::Static)
}

fn style_key(layout_box: &LayoutBox) -> u64 {
    layout_box
        .style
        .as_ref()
        .map_or(0, |style| std::sync::Arc::as_ptr(style) as usize as u64)
}

fn clone_remapped_translated(
    source: &[LayoutBox],
    old_ids: &[NodeId],
    new_ids: &[NodeId],
    dx: f32,
    dy: f32,
) -> Option<Vec<LayoutBox>> {
    if old_ids.len() != new_ids.len() {
        return None;
    }
    let mut children = Vec::with_capacity(source.len());
    for child in source {
        let mut copy = child.clone();
        remap_and_translate(&mut copy, old_ids, new_ids, dx, dy)?;
        children.push(copy);
    }
    Some(children)
}

/// Fused remap+translate walk (previously two separate walks): remaps the
/// element id by linear position lookup (templates hold a handful of ids)
/// and shifts the content origin, exactly as `remap_node_ids` followed by
/// `translate_box` did.
fn remap_and_translate(
    node: &mut LayoutBox,
    old_ids: &[NodeId],
    new_ids: &[NodeId],
    dx: f32,
    dy: f32,
) -> Option<()> {
    match &mut node.box_type {
        BoxType::BlockNode(id)
        | BoxType::InlineNode(id)
        | BoxType::InlineBlock(id)
        | BoxType::Replaced(id)
        | BoxType::Table(id)
        | BoxType::InlineTable(id)
        | BoxType::TableRowGroup(id)
        | BoxType::TableRow(id)
        | BoxType::TableCell(id)
        | BoxType::TableCaption(id)
        | BoxType::TableColumn(id) => {
            let position = old_ids.iter().position(|old| old == id)?;
            *id = new_ids[position];
        }
        BoxType::TextNode(_)
        | BoxType::AnonymousBlock
        | BoxType::LineBox
        | BoxType::LineBreak
        | BoxType::AnonymousTableRow
        | BoxType::AnonymousTableCell => {}
    }
    node.dimensions.content.x += dx;
    node.dimensions.content.y += dy;
    for child in &mut node.children {
        remap_and_translate(child, old_ids, new_ids, dx, dy)?;
    }
    Some(())
}
