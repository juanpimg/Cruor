//! Additive text-width measurement for intrinsic sizing.

use super::*;

/// `(minimum, maximum, trimmed)` widths of one collapsed text run for an
/// additive measurer: each word measured once (the minimum is the widest
/// word, or the total for `nowrap`), spaces measured once and reused.
/// Collapsed runs hold only single-space separators, so a byte scan for
/// `b' '` tokenizes exactly. `trimmed` is the width with leading/trailing
/// spaces removed, accumulated in the same addition order the plain-text
/// fast path (`try_plain_text_child`) uses, so table layout can reuse it
/// bit-identically instead of re-measuring every word (see
/// `table::legacy::columns::plain_cell_intrinsic`).
pub(crate) fn additive_text_widths(
    measurer: &dyn TextMeasurer,
    collapsed: &str,
    style: &ComputedStyle,
) -> (f32, f32, f32) {
    let letter_spacing = crate::inline::spacing_px(style.letter_spacing, style.font_size);
    let word_spacing = crate::inline::spacing_px(style.word_spacing, style.font_size);
    let mut total = 0.0f32;
    let mut trimmed = 0.0f32;
    let mut widest_word = 0.0f32;
    let mut space_width: Option<f32> = None;
    let mut pending_space: Option<f32> = None;
    let mut has_word = false;
    let bytes = collapsed.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b' ' {
            let width = *space_width.get_or_insert_with(|| {
                crate::inline::shaped_width_with_spacing(
                    measurer,
                    " ",
                    style,
                    letter_spacing,
                    word_spacing,
                )
            });
            total += width;
            pending_space = Some(width);
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && bytes[index] != b' ' {
            index += 1;
        }
        let width = crate::inline::shaped_width_with_spacing(
            measurer,
            &collapsed[start..index],
            style,
            letter_spacing,
            word_spacing,
        );
        total += width;
        if has_word {
            if let Some(space) = pending_space.take() {
                trimmed += space;
            }
        } else {
            pending_space = None;
        }
        trimmed += width;
        widest_word = widest_word.max(width);
        has_word = true;
    }
    if !has_word {
        return (0.0, total, trimmed);
    }
    let min_content = if matches!(style.white_space, WhiteSpace::Nowrap) {
        total
    } else {
        widest_word
    };
    (min_content, total, trimmed)
}

/// CSS Text 1 §4.1.1: a collapsible whitespace-only run at the start or end of
/// an inline formatting context is removed. It carries no word separation, so
/// counting it in max-content widths inflates inline wrappers such as
/// `<a>\n  <img>\n</a>`.
pub(super) fn is_collapsible_whitespace(box_: &LayoutBox) -> bool {
    let BoxType::TextNode(text) = &box_.box_type else {
        return false;
    };
    let preserved = box_
        .style
        .as_ref()
        .is_some_and(|style| matches!(style.white_space, WhiteSpace::Pre | WhiteSpace::PreWrap));
    !preserved && text.chars().all(char::is_whitespace)
}

/// Indices of the first and last children that contribute to intrinsic widths.
pub(super) fn contributing_child_range(layout_box: &LayoutBox) -> (usize, usize) {
    let children = &layout_box.children;
    let first = children
        .iter()
        .position(|child| !is_collapsible_whitespace(child))
        .unwrap_or(children.len());
    let last = children
        .iter()
        .rposition(|child| !is_collapsible_whitespace(child))
        .unwrap_or(0);
    (first, last)
}

/// Whether the CSS whitespace-collapse loop would change `text`: every
/// whitespace character must already be a single non-repeated ASCII space.
pub(crate) fn needs_whitespace_collapse(text: &str) -> bool {
    let mut previous_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if ch != ' ' || previous_space {
                return true;
            }
            previous_space = true;
        } else {
            previous_space = false;
        }
    }
    false
}
