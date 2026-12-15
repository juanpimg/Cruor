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

type FastMap<V> = HashMap<u64, V, BuildHasherDefault<U64Hasher>>;

struct LayoutEntry {
    key: Vec<u8>,
    /// Raw element ids of the cell whose layout built the template.
    element_ids: Vec<NodeId>,
    /// Laid out cell children relative to the cell content origin.
    children: Vec<LayoutBox>,
    /// Final content height produced by `layout_box_contents`.
    content_height: f32,
}

/// A cell key and the point at which its layout template may be stored.
struct PendingKey {
    hash: u64,
    key: Vec<u8>,
    element_ids: Vec<NodeId>,
}

enum Probe {
    Hit(Vec<LayoutBox>, f32),
    Miss(PendingKey),
    Skip,
}

pub(super) struct CellCache {
    key_scratch: Vec<u8>,
    ids_scratch: Vec<NodeId>,
    /// Hashes of signatures seen once; the second sighting lets `layout_cell`
    /// build a template. Full keys are built lazily when a hash repeats.
    seen: HashSet<u64, BuildHasherDefault<U64Hasher>>,
    layouts: FastMap<Vec<LayoutEntry>>,
    layout_count: usize,
}

impl CellCache {
    pub(super) fn new() -> Self {
        Self {
            key_scratch: Vec::new(),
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
                let x = cell.dimensions.content.x;
                let y = cell.dimensions.content.y;
                let mut children = children;
                for child in &mut children {
                    translate_box(child, x, y);
                }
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
        // Phase 1: streaming signature hash. Unique cells (the majority on
        // large tables) stop here: no key bytes are built, stored or cloned,
        // and no element-id list is collected.
        let Some(hash) = hash_signature(cell, width_bits, wrap_long_words) else {
            return Probe::Skip;
        };
        // Phase 2 (known hash only): build the exact key + ids.
        let mut scratch: Option<(Vec<u8>, Vec<NodeId>)> = None;
        if self.layouts.contains_key(&hash) {
            let mut key = std::mem::take(&mut self.key_scratch);
            let mut ids = std::mem::take(&mut self.ids_scratch);
            key.clear();
            ids.clear();
            if build_signature(cell, width_bits, wrap_long_words, &mut key, &mut ids).is_none() {
                self.key_scratch = key;
                self.ids_scratch = ids;
                return Probe::Skip;
            }
            let hit = self.layouts.get(&hash).and_then(|bucket| {
                let entry = bucket
                    .iter()
                    .find(|entry| entry.key.as_slice() == key.as_slice())?;
                Some((
                    clone_remapped(&entry.children, &entry.element_ids, &ids)?,
                    entry.content_height,
                ))
            });
            if let Some((children, height)) = hit {
                self.key_scratch = key;
                self.ids_scratch = ids;
                return Probe::Hit(children, height);
            }
            // Hash collision: fall through with the built key in hand.
            scratch = Some((key, ids));
        }
        // Delay template materialization until a signature repeats: unique
        // cells only pay the streaming hash above.
        if self.seen.remove(&hash) {
            let (key, ids) = match scratch {
                Some(pair) => pair,
                None => {
                    let mut key = std::mem::take(&mut self.key_scratch);
                    let mut ids = std::mem::take(&mut self.ids_scratch);
                    key.clear();
                    ids.clear();
                    if build_signature(cell, width_bits, wrap_long_words, &mut key, &mut ids)
                        .is_none()
                    {
                        self.key_scratch = key;
                        self.ids_scratch = ids;
                        return Probe::Skip;
                    }
                    (key, ids)
                }
            };
            let pending = PendingKey {
                hash,
                key: key.clone(),
                element_ids: ids.clone(),
            };
            self.key_scratch = key;
            self.ids_scratch = ids;
            return Probe::Miss(pending);
        }
        self.seen.insert(hash);
        if let Some((key, ids)) = scratch {
            self.key_scratch = key;
            self.ids_scratch = ids;
        }
        Probe::Skip
    }
    fn insert_layout(&mut self, pending: PendingKey, children: Vec<LayoutBox>, height: f32) {
        if let Some(bucket) = self.layouts.get_mut(&pending.hash)
            && let Some(entry) = bucket
                .iter_mut()
                .find(|entry| entry.key.as_slice() == pending.key.as_slice())
        {
            entry.element_ids = pending.element_ids;
            entry.children = children;
            entry.content_height = height;
            return;
        }
        if self.layout_count >= MAX_LAYOUT_ENTRIES {
            return;
        }
        self.layout_count += 1;
        self.layouts
            .entry(pending.hash)
            .or_default()
            .push(LayoutEntry {
                key: pending.key,
                element_ids: pending.element_ids,
                children,
                content_height: height,
            });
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
/// Streaming equivalent of the prefix `build_signature` writes for the cell
/// itself, folded into a hash instead of bytes.
fn hash_signature(cell: &LayoutBox, width_bits: u32, wrap_long_words: bool) -> Option<u64> {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    mix_hash(&mut hash, style_key(cell));
    mix_hash(&mut hash, u64::from(width_bits));
    mix_hash(&mut hash, u64::from(wrap_long_words));
    for edge in [
        cell.dimensions.padding.top,
        cell.dimensions.padding.bottom,
        cell.dimensions.border.top,
        cell.dimensions.border.bottom,
    ] {
        mix_hash(&mut hash, u64::from(edge.to_bits()));
    }
    mix_hash(&mut hash, cell.children.len() as u64);
    for child in &cell.children {
        hash_box(child, &mut hash, 0)?;
    }
    Some(hash)
}

/// Streaming twin of `encode_box`: same fields in the same order, folded
/// into `hash` instead of appended to a byte key. Used only to decide
/// whether building the exact key is worthwhile; equality still gates on
/// the full key, so a divergence here can only cost a missed template.
fn hash_box(layout_box: &LayoutBox, hash: &mut u64, depth: usize) -> Option<()> {
    if depth > MAX_SIGNATURE_DEPTH || !is_cacheable(layout_box) {
        return None;
    }
    match &layout_box.box_type {
        BoxType::TextNode(text) => {
            mix_hash(hash, 1);
            mix_hash(hash, style_key(layout_box));
            mix_hash(hash, text.len() as u64);
            let bytes = text.as_bytes();
            let (chunks, remainder) = bytes.as_chunks::<8>();
            for chunk in chunks {
                mix_hash(hash, u64::from_le_bytes(*chunk));
            }
            if !remainder.is_empty() {
                let mut tail = [0u8; 8];
                tail[..remainder.len()].copy_from_slice(remainder);
                mix_hash(
                    hash,
                    u64::from_le_bytes(tail) ^ ((remainder.len() as u64) << 56),
                );
            }
        }
        BoxType::InlineNode(_) => {
            mix_hash(hash, 2);
            mix_hash(hash, style_key(layout_box));
        }
        BoxType::InlineBlock(_) => {
            mix_hash(hash, 3);
            mix_hash(hash, style_key(layout_box));
        }
        BoxType::Replaced(_) => {
            mix_hash(hash, 4);
            mix_hash(hash, style_key(layout_box));
            match layout_box.intrinsic_size {
                Some((width, height)) => {
                    mix_hash(hash, 1);
                    mix_hash(hash, u64::from(width.to_bits()));
                    mix_hash(hash, u64::from(height.to_bits()));
                }
                None => mix_hash(hash, 0),
            }
        }
        BoxType::LineBreak => {
            mix_hash(hash, 5);
            mix_hash(hash, style_key(layout_box));
        }
        _ => return None,
    }
    mix_hash(hash, u64::from(layout_box.colspan));
    mix_hash(hash, u64::from(layout_box.rowspan));
    mix_hash(hash, layout_box.children.len() as u64);
    for child in &layout_box.children {
        hash_box(child, hash, depth + 1)?;
    }
    Some(())
}

/// Appends a structural cell signature to `out` and collects raw element ids.
fn build_signature(
    cell: &LayoutBox,
    width_bits: u32,
    wrap_long_words: bool,
    out: &mut Vec<u8>,
    ids: &mut Vec<NodeId>,
) -> Option<()> {
    push_u64(out, style_key(cell));
    out.extend_from_slice(&width_bits.to_le_bytes());
    out.push(u8::from(wrap_long_words));
    // Vertical edges participate in border-box min/max-height resolution.
    for edge in [
        cell.dimensions.padding.top,
        cell.dimensions.padding.bottom,
        cell.dimensions.border.top,
        cell.dimensions.border.bottom,
    ] {
        out.extend_from_slice(&edge.to_bits().to_le_bytes());
    }
    push_u64(out, cell.children.len() as u64);
    for child in &cell.children {
        encode_box(child, out, ids, 0)?;
    }
    Some(())
}

fn encode_box(
    layout_box: &LayoutBox,
    out: &mut Vec<u8>,
    ids: &mut Vec<NodeId>,
    depth: usize,
) -> Option<()> {
    if depth > MAX_SIGNATURE_DEPTH || !is_cacheable(layout_box) {
        return None;
    }
    match &layout_box.box_type {
        BoxType::TextNode(text) => {
            out.push(1);
            push_u64(out, style_key(layout_box));
            push_u64(out, text.len() as u64);
            out.extend_from_slice(text.as_bytes());
        }
        BoxType::InlineNode(node_id) => {
            out.push(2);
            push_u64(out, style_key(layout_box));
            ids.push(*node_id);
        }
        BoxType::InlineBlock(node_id) => {
            out.push(3);
            push_u64(out, style_key(layout_box));
            ids.push(*node_id);
        }
        BoxType::Replaced(node_id) => {
            out.push(4);
            push_u64(out, style_key(layout_box));
            ids.push(*node_id);
            encode_intrinsic_size(out, layout_box.intrinsic_size);
        }
        BoxType::LineBreak => {
            out.push(5);
            push_u64(out, style_key(layout_box));
        }
        _ => return None,
    }
    out.extend_from_slice(&layout_box.colspan.to_le_bytes());
    out.extend_from_slice(&layout_box.rowspan.to_le_bytes());
    push_u64(out, layout_box.children.len() as u64);
    for child in &layout_box.children {
        encode_box(child, out, ids, depth + 1)?;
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

fn encode_intrinsic_size(out: &mut Vec<u8>, size: Option<(f32, f32)>) {
    match size {
        Some((width, height)) => {
            out.push(1);
            out.extend_from_slice(&width.to_bits().to_le_bytes());
            out.extend_from_slice(&height.to_bits().to_le_bytes());
        }
        None => out.push(0),
    }
}

fn push_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn clone_remapped(
    source: &[LayoutBox],
    old_ids: &[NodeId],
    new_ids: &[NodeId],
) -> Option<Vec<LayoutBox>> {
    if old_ids.len() != new_ids.len() {
        return None;
    }
    let mut children = Vec::with_capacity(source.len());
    for child in source {
        let mut copy = child.clone();
        remap_node_ids(&mut copy, old_ids, new_ids)?;
        children.push(copy);
    }
    Some(children)
}

fn remap_node_ids(node: &mut LayoutBox, old_ids: &[NodeId], new_ids: &[NodeId]) -> Option<()> {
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
    for child in &mut node.children {
        remap_node_ids(child, old_ids, new_ids)?;
    }
    Some(())
}
