//! Derived layout metadata consumed by paint (WP-4.6/4.10 contract): stacking
//! contexts and inherited clip rectangles, filled in one tree walk after layout.
//!
//! The walk is driven by the fragment tree (Servo Book: Layout 2020): every box
//! has exactly one in-flow fragment, and an absolutely/fixed positioned box is
//! reached through the placeholder left in its original slot, so the metadata
//! pass and the display-list producer see the same tree order.

use megi_core::Rect;
use megi_css::Position;

use crate::LayoutBox;
use crate::fragment::{Fragment, FragmentTree};

/// Fills in the derived layout metadata consumed by paint (WP-4.6/4.10 contract):
///
/// * `establishes_stacking_context` per CSS 2.2 Appendix E (root element, `fixed`
///   boxes, positioned boxes with a non-`auto` `z-index`, and `opacity < 1`);
/// * `clip`: absolute-coordinate clip rectangle inherited from ancestors and narrowed
///   by every box whose `overflow` is not `visible` (CSS 2.2 §11.1). The clipping box
///   itself carries its own padding box.
pub(crate) fn finalize_layout_metadata(
    root: &mut LayoutBox,
    fragments: &FragmentTree,
    is_root: bool,
) {
    let Some(fragment) = fragments.nodes().first() else {
        // No fragment tree (empty document): the root still owns the stacking
        // context paint starts from.
        root.establishes_stacking_context = is_root;
        return;
    };
    finalize_node(root, fragment, fragments, None, None, is_root);
}

fn finalize_node(
    node: &mut LayoutBox,
    fragment: &Fragment,
    fragments: &FragmentTree,
    inherited_clip: Option<Rect>,
    containing_block_clip: Option<Rect>,
    is_root: bool,
) {
    // Top-layer elements escape ancestor overflow/clipping (#1546).
    let base_clip = if node.is_top_layer {
        None
    } else {
        inherited_clip
    };
    let mut effective_clip = base_clip;
    if let Some(style) = node.style.as_ref()
        && style.clips()
    {
        // CSS Overflow 3 §3 keeps the axes independent: only the clipping axis is
        // narrowed, the other keeps an effectively unbounded (but finite) extent so
        // `Rect::intersect` and paint never see Inf/NaN (#2327).
        const UNCLIPPED_EXTENT: f32 = 1.0e9;
        let padding_box = node.dimensions.padding_box();
        let axis = |clips: bool, start: f32, size: f32| {
            if clips {
                (start, size)
            } else {
                (-UNCLIPPED_EXTENT, 2.0 * UNCLIPPED_EXTENT)
            }
        };
        let (x, width) = axis(style.clips_x(), padding_box.x, padding_box.width);
        let (y, height) = axis(style.clips_y(), padding_box.y, padding_box.height);
        let own = Rect::new(x, y, width, height);
        effective_clip = Some(match base_clip {
            Some(parent_clip) => parent_clip.intersect(own).unwrap_or(Rect::new(
                own.x.max(parent_clip.x),
                own.y.max(parent_clip.y),
                0.0,
                0.0,
            )),
            None => own,
        });
    }
    node.inherited_clip = base_clip;
    node.clip = effective_clip;

    node.establishes_stacking_context = is_root
        || node.is_top_layer
        || node.style.as_ref().is_some_and(|style| {
            style.opacity.is_nan()
                || style.opacity < 1.0
                || matches!(style.position, Position::Fixed)
                || (style.position != Position::Static && style.z_index.is_some())
        });

    // A positioned box becomes the containing block of its absolute/fixed
    // descendants: they inherit the clip in effect at this box, not the clip
    // accumulated by any static intermediary that CSS 2.2 §11.1.1 skips (#1707).
    let positioned = node
        .style
        .as_ref()
        .is_some_and(|style| !matches!(style.position, Position::Static));
    let cb_clip_for_children = if is_root || positioned {
        effective_clip
    } else {
        containing_block_clip
    };

    let children = fragments.resolve(fragment).children();
    debug_assert_eq!(
        children.len(),
        node.children.len(),
        "fragment tree and box tree disagree on child count"
    );
    for (child, child_fragment) in node.children.iter_mut().zip(children) {
        let out_of_flow = child
            .style
            .as_ref()
            .is_some_and(|style| matches!(style.position, Position::Absolute | Position::Fixed));
        let child_clip = if out_of_flow {
            cb_clip_for_children
        } else {
            effective_clip
        };
        finalize_node(
            child,
            child_fragment,
            fragments,
            child_clip,
            cb_clip_for_children,
            false,
        );
    }
}
