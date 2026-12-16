//! Line-box extents: baseline, strut and participant maxima (CSS 2.2 §10.8.1).
use super::super::*;

/// Result of the first formatting pass over one line's tokens.
pub(super) struct LineExtents {
    pub(super) line_height: f32,
    pub(super) baseline_y_in_line: f32,
    pub(super) line_content_width: f32,
    pub(super) justify_space_count: usize,
    pub(super) anchor_extents: Vec<(usize, bool, f32, f32)>,
}

/// Accumulates the baseline-aligned extents of every token participant and
/// selects the line box height per document mode (see the selection below).
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_line_extents(
    tokens: &[InlineToken],
    styles: &[Arc<ComputedStyle>],
    container_width: f32,
    container_font_size: f32,
    strut_ascent: f32,
    strut_descent: f32,
    justify: bool,
    quirks: bool,
    ends_with_forced_break: bool,
    measurer: &dyn TextMeasurer,
) -> LineExtents {
    // 1. Baseline and line box height (CSS 2.2 §10.8.1), while also accumulating the
    // line content width needed by text-align/justify (single pass over the tokens).
    let mut line_content_width = 0.0_f32;
    let mut justify_space_count = 0usize;
    //
    // Baseline-aligned content (baseline/sub/super/length/middle/text-top/text-bottom)
    // determines the line box ascent and descent. `vertical-align: top|bottom` boxes
    // are collected as *aligned subtrees*: their extents are measured over all their
    // baseline-aligned descendants and they are anchored to the line box edges, which
    // can make the line box taller than the baseline-aligned content.
    //
    // Contributions accumulate per participant kind (text, atomics, inline-box
    // fonts); the selection below folds in the strut per document mode.
    let mut content_ascent = 0.0_f32;
    let mut content_descent = 0.0_f32;
    let mut atomic_ascent = 0.0_f32;
    let mut atomic_descent = 0.0_f32;
    let mut box_ascent = 0.0_f32;
    let mut box_descent = 0.0_f32;
    let mut has_text = false;
    let mut has_atomic = false;
    let mut has_forced_break = false;
    let mut has_box_start = false;
    let mut box_metrics_cache: Option<(u32, FontMetrics)> = None;
    let mut frame_aligns: Vec<VerticalAlign> = Vec::new();
    // Open `top`/`bottom` aligned subtrees: (BoxStart index, is_top, ascent, descent).
    let mut open_anchors: Vec<(usize, bool, f32, f32)> = Vec::new();
    // Aligned-subtree extents keyed by the index of their `BoxStart` token.
    let mut anchor_extents: Vec<(usize, bool, f32, f32)> = Vec::new();

    for (index, token) in tokens.iter().enumerate() {
        line_content_width += token_advance(token, styles, container_width);
        if justify && matches!(token, InlineToken::Space { text, .. } if *text != '\0') {
            justify_space_count += 1;
        }
        match token {
            InlineToken::BoxStart { style, .. } => {
                has_box_start = true;
                let style_id = *style;
                let style = &styles[style_id as usize];
                let metrics = match box_metrics_cache {
                    Some((cached_id, cached)) if cached_id == style_id => cached,
                    _ => {
                        let fetched = metrics_styled(measurer, style);
                        box_metrics_cache = Some((style_id, fetched));
                        fetched
                    }
                };
                let (ascent, descent) = line_box_extents(&metrics);
                // The box itself always contributes to every open aligned subtree.
                for anchor in &mut open_anchors {
                    anchor.2 = anchor.2.max(ascent);
                    anchor.3 = anchor.3.max(descent);
                }
                let is_top = matches!(style.vertical_align, VerticalAlign::Top);
                let is_bottom = matches!(style.vertical_align, VerticalAlign::Bottom);
                if open_anchors.is_empty() && !is_top && !is_bottom {
                    // Box extents only size a text-less `<br>` line (the break
                    // takes its owning box's font metrics in Chrome); in every
                    // other line the box's contents speak for themselves.
                    let (a, d) = align_extents(
                        style.vertical_align,
                        ascent,
                        descent,
                        container_font_size,
                        strut_ascent,
                        strut_descent,
                    );
                    box_ascent = box_ascent.max(a);
                    box_descent = box_descent.max(d);
                }
                if is_top || is_bottom {
                    open_anchors.push((index, is_top, ascent, descent));
                }
                frame_aligns.push(style.vertical_align);
            }
            InlineToken::BoxEnd { .. } => {
                if let Some(vertical_align) = frame_aligns.pop()
                    && matches!(vertical_align, VerticalAlign::Top | VerticalAlign::Bottom)
                    && let Some((start, is_top, ascent, descent)) = open_anchors.pop()
                {
                    anchor_extents.push((start, is_top, ascent, descent));
                }
            }
            InlineToken::Word {
                ascent, descent, ..
            }
            | InlineToken::Space {
                ascent, descent, ..
            } => {
                has_text = true;
                let (ascent, descent) = (*ascent, *descent);
                if !open_anchors.is_empty() {
                    // Inside a top/bottom aligned subtree: only the subtree extent grows.
                    for anchor in &mut open_anchors {
                        anchor.2 = anchor.2.max(ascent);
                        anchor.3 = anchor.3.max(descent);
                    }
                } else {
                    let vertical_align = frame_aligns
                        .last()
                        .copied()
                        .unwrap_or(VerticalAlign::Baseline);
                    let (a, d) = align_extents(
                        vertical_align,
                        ascent,
                        descent,
                        container_font_size,
                        strut_ascent,
                        strut_descent,
                    );
                    content_ascent = content_ascent.max(a);
                    content_descent = content_descent.max(d);
                }
            }
            InlineToken::Atomic {
                baseline,
                height,
                vertical_align,
                ..
            } => {
                has_atomic = true;
                let ascent = *baseline;
                let descent = (*height - *baseline).max(0.0);
                if !open_anchors.is_empty() {
                    for anchor in &mut open_anchors {
                        anchor.2 = anchor.2.max(ascent);
                        anchor.3 = anchor.3.max(descent);
                    }
                } else if matches!(vertical_align, VerticalAlign::Top | VerticalAlign::Bottom) {
                    anchor_extents.push((
                        index,
                        *vertical_align == VerticalAlign::Top,
                        ascent,
                        descent,
                    ));
                } else {
                    let (a, d) = align_extents(
                        *vertical_align,
                        ascent,
                        descent,
                        container_font_size,
                        strut_ascent,
                        strut_descent,
                    );
                    atomic_ascent = atomic_ascent.max(a);
                    atomic_descent = atomic_descent.max(d);
                }
            }
            InlineToken::ForcedBreak => {
                has_forced_break = true;
            }
            InlineToken::HyphenationPoint { .. } | InlineToken::Float => {}
        }
    }
    // Boxes still open at the end of the line are split across lines; their aligned
    // subtree still contributes to this line box.
    while let Some((start, is_top, ascent, descent)) = open_anchors.pop() {
        anchor_extents.push((start, is_top, ascent, descent));
    }

    let mut max_top_height: f32 = 0.0;
    let mut max_bottom_height: f32 = 0.0;
    for (_, is_top, ascent, descent) in &anchor_extents {
        let height = ascent + descent;
        if *is_top {
            max_top_height = max_top_height.max(height);
        } else {
            max_bottom_height = max_bottom_height.max(height);
        }
    }
    // Line-box sizing measured against Chrome 159 (both document modes):
    //
    // * Standards, line with text or atomic items: the strut and every
    //   participant count — text, atomics and inline-box font extents alike
    //   (a 16px broken-image icon in a 16px container makes a ~20px line:
    //   icon above the baseline, strut descent below; an empty 40px span on a
    //   text line still raises it to its own line height).
    // * Standards, empty forced-break line: max(strut, owning-box extents);
    //   this also covers the breaker's token-less blank line between two
    //   forced breaks (e.g. in `<pre>`), where the strut wins by default.
    // * Quirks (`BackCompat`), replaced-only line: the items alone size the
    //   line (a 10px image in a 40px container makes a 10px line); text lines
    //   keep the standards rule. Quirks forced-break lines take the owning
    //   box's extents only (or the strut for a direct-child break).
    // * No participants at all (empty inline boxes, trailing fragment after
    //   a final `<br>`): zero height in both modes.
    let (max_ascent, max_descent) = if has_text || has_atomic {
        if quirks && !has_text {
            (atomic_ascent, atomic_descent)
        } else {
            (
                strut_ascent
                    .max(content_ascent)
                    .max(atomic_ascent)
                    .max(box_ascent),
                strut_descent
                    .max(content_descent)
                    .max(atomic_descent)
                    .max(box_descent),
            )
        }
    } else if has_forced_break || ends_with_forced_break {
        if quirks {
            if has_box_start {
                (box_ascent, box_descent)
            } else {
                (strut_ascent, strut_descent)
            }
        } else {
            (strut_ascent.max(box_ascent), strut_descent.max(box_descent))
        }
    } else {
        (0.0, 0.0)
    };
    let line_height = (max_ascent + max_descent)
        .max(max_top_height)
        .max(max_bottom_height);
    let baseline_y_in_line = max_ascent;
    LineExtents {
        line_height,
        baseline_y_in_line,
        line_content_width,
        justify_space_count,
        anchor_extents,
    }
}
