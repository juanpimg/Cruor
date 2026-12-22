//! Layout of failed images (WHATWG HTML §4.8.4.3, "updating the image data").
//!
//! A browser renders an `<img>` it could not fetch, decode or allow as a *broken
//! image*: with visible `alt` text an ordinary inline box containing that text;
//! without any, a replaced box with Chrome's 16 px broken-image icon as its
//! intrinsic size (0×0 for an exactly-empty `alt=""`, which suppresses the icon)
//! — never the guessed 300×150 default box. CSS/`width`/`height` specified sizes
//! still win through the normal replaced sizing, using the icon's 1:1 ratio for
//! the unspecified axis. The render stage marks the failure with
//! [`megi_layout::BROKEN_IMAGE_SIZE`] in the replaced-size map; deferred or
//! capped images have no entry and keep their placeholder (they are not failures).
//!
//! Measured against Chrome 159 (headless screenshots, `--no-network` pages):
//! a no-`alt` broken image contributes a 16 px line at every font size (the
//! icon is fixed-size, not em-relative), `alt=""` contributes 0, `width="40"`
//! alone gives 40×40, and `width="40" height="30"` gives exactly 40×30.

use megi_core::Document;
use std::collections::HashMap;

use megi_core::{Node, NodeId};

/// True when `node_id` is an `<img>` whose data failed to load.
pub(super) fn is_broken_image(
    node_id: NodeId,
    tag: &str,
    replaced_sizes: Option<&HashMap<NodeId, (f32, f32)>>,
) -> bool {
    tag == "img"
        && replaced_sizes
            .and_then(|sizes| sizes.get(&node_id))
            .is_some_and(|&size| size == crate::BROKEN_IMAGE_SIZE)
}

/// Intrinsic size of a broken `<img>` that paints the icon (or nothing) instead
/// of flowing alt text: `Some` when the image carries no visible alt text.
///
/// * No `alt` attribute, or a whitespace-only one: the 16×16 icon Chrome paints.
/// * `alt=""` (exactly empty): 0×0 — the icon is suppressed.
/// * Visible alt text: `None` — the inline-box-with-label path below applies.
///
/// `width`/`height` attributes fold in as a specified size over the icon's 1:1
/// ratio (`width` alone → square of that width), matching Chrome's used size
/// for broken images; CSS-specified sizes still override via replaced sizing.
pub(super) fn broken_icon_intrinsic(doc: &Document, node: &Node) -> Option<(f32, f32)> {
    let element = node.as_element()?;
    let base = match element.get_attribute(doc, "alt") {
        None => (16.0, 16.0),
        Some(alt) if alt.is_empty() => (0.0, 0.0),
        Some(alt) if alt.trim().is_empty() => (16.0, 16.0),
        Some(_) => return None,
    };
    let attr_width = super::replaced_size::attribute_number(doc, Some(element), "width");
    let attr_height = super::replaced_size::attribute_number(doc, Some(element), "height");
    Some(match (attr_width, attr_height) {
        (Some(width), Some(height)) => (width, height),
        (Some(width), None) => (width, width),
        (None, Some(height)) => (height, height),
        (None, None) => base,
    })
}

/// Text content of a broken image with visible alt text, replacing the 16 px
/// icon Chrome paints before the text with an em space (paint has no glyph for
/// the icon inline in a text run).
pub(super) fn broken_image_label(doc: &Document, node: &Node) -> String {
    match node
        .as_element()
        .and_then(|element| element.get_attribute(doc, "alt"))
    {
        Some(alt) if !alt.trim().is_empty() => format!("\u{2003}{}", alt.trim()),
        Some(_) => String::new(),
        None => "\u{2003}".to_owned(),
    }
}
