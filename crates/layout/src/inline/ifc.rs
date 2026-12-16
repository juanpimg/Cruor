//! Inline formatting context entry points (CSS 2.2 §9.4.2).
use super::plain_wrap::try_plain_wrapped_text_child;
use super::*;
use crate::block::ChildrenLayout;

/// Lays out inline children inside a block container using [`DefaultTextMeasurer`].
pub fn layout_inline_formatting_context(layout_box: &mut LayoutBox) {
    let measurer = DefaultTextMeasurer;
    layout_inline_formatting_context_with_measurer(layout_box, &measurer);
}

/// Lays out inline children inside a block container with a custom [`TextMeasurer`].
pub fn layout_inline_formatting_context_with_measurer(
    layout_box: &mut LayoutBox,
    measurer: &dyn TextMeasurer,
) {
    let memo = crate::block::IntrinsicMemo::new();
    let pos = crate::block::PositioningContext::from_containing_block(
        layout_box.dimensions.content,
        &memo,
    );
    layout_inline_formatting_context_with_measurer_and_pos(layout_box, None, measurer, pos);
}

/// Fast path for a block container whose only child is one plain ASCII text
/// node that fits on a single line (the common plain table-cell shape). It
/// reproduces the `tokenize_text`, `break_into_lines` single-line,
/// `finalize_line` and `try_format_simple_text_line` pipeline byte-for-byte
/// (including collapsible spaces, token width accumulation order, strut
/// baseline math and text decoration) without allocating the token/style/line
/// intermediate buffers.
fn try_plain_text_child(
    layout_box: &mut LayoutBox,
    measurer: &dyn TextMeasurer,
    wrap_long_words: bool,
    plain_hint: Option<crate::block::PlainHint>,
) -> Option<ChildrenLayout> {
    if layout_box.children.len() != 1 {
        return None;
    }
    let child = &layout_box.children[0];
    if child.is_float
        || child
            .style
            .as_ref()
            .is_some_and(|style| style.position != megi_css::Position::Static)
    {
        return None;
    }
    let BoxType::TextNode(text) = &child.box_type else {
        return None;
    };
    let child_style = child.style.as_ref()?;
    let container_style = layout_box.style.as_ref()?;
    if !matches!(
        child_style.white_space,
        megi_css::WhiteSpace::Normal | megi_css::WhiteSpace::Nowrap
    ) || child_style.text_transform != megi_css::TextTransform::None
        || container_style.direction != megi_css::Direction::Ltr
        || container_style.unicode_bidi != megi_css::UnicodeBidi::Normal
    {
        return None;
    }
    // ASCII only (no bidi controls/CJK/soft hyphens); hyphens introduce extra
    // zero-width break tokens, so let the general path handle them.
    if !text.is_ascii() || text.as_bytes().contains(&b'-') {
        return None;
    }
    let container_width = layout_box.dimensions.content.width;
    if !container_width.is_finite() || container_width < 0.0 {
        return None;
    }
    let container_style = container_style.clone();
    let child_style = child_style.clone();
    let letter_spacing = spacing_px(child_style.letter_spacing, child_style.font_size);
    let word_spacing = spacing_px(child_style.word_spacing, child_style.font_size);
    // Table plain-cell hint: word widths already measured (bit-identically)
    // in the column intrinsic pass; the byte scan still computes
    // `identity`/`has_word` exactly as before.
    let hint = plain_hint.filter(|hint| hint.text_len == text.len());

    let bytes = text.as_bytes();
    let mut width = 0.0_f32;
    let mut untrimmed_width = 0.0_f32;
    let mut space_width: Option<f32> = None;
    let mut probe_space = || -> f32 {
        if hint.is_some() {
            0.0
        } else {
            *space_width.get_or_insert_with(|| {
                shaped_width_with_spacing(measurer, " ", &child_style, letter_spacing, word_spacing)
            })
        }
    };
    let mut pending_space = false;
    let mut has_word = false;
    // The collapsed line text equals the source text exactly when whitespace is
    // already single spaces between words (no leading/trailing runs); then the
    // original `String` is moved into the fragment instead of allocating a copy.
    let mut identity = true;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if matches!(byte, b' ' | b'\t' | b'\r' | b'\n') {
            let run_start = index;
            pending_space = true;
            index += 1;
            while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
                index += 1;
            }
            if !has_word || index - run_start != 1 || byte != b' ' {
                identity = false;
            }
            continue;
        }
        if pending_space {
            let space = probe_space();
            untrimmed_width += space;
            if has_word {
                width += space;
            }
            pending_space = false;
        }
        let start = index;
        while index < bytes.len() && !matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
            index += 1;
        }
        let segment = &text[start..index];
        let segment_width = if hint.is_some() {
            0.0
        } else {
            shaped_width_with_spacing(
                measurer,
                segment,
                &child_style,
                letter_spacing,
                word_spacing,
            )
        };
        untrimmed_width += segment_width;
        width += segment_width;
        has_word = true;
    }
    if pending_space {
        identity = false;
        untrimmed_width += probe_space();
    }
    if let Some(hint) = hint {
        width = hint.width;
        untrimmed_width = hint.untrimmed_width;
    }
    if !untrimmed_width.is_finite() {
        return None;
    }
    if untrimmed_width > container_width {
        if !has_word {
            layout_box.children.clear();
            return Some(ChildrenLayout::default());
        }
        let line_boxes = try_plain_wrapped_text_child(
            text,
            measurer,
            &child_style,
            &container_style,
            container_width,
            layout_box.dimensions.content.x,
            layout_box.dimensions.content.y,
            wrap_long_words,
        )?;
        layout_box.children = line_boxes;
        return Some(ChildrenLayout::default());
    }
    let result = ChildrenLayout::default();
    if !has_word {
        layout_box.children.clear();
        return Some(result);
    }

    let child_metrics = metrics_styled(measurer, &child_style);
    let (ascent, descent) = line_box_extents(&child_metrics);
    let strut_metrics = metrics_styled(measurer, &container_style);
    let strut_leading = strut_metrics.line_height - (strut_metrics.ascent + strut_metrics.descent);
    let strut_ascent = strut_metrics.ascent + strut_leading / 2.0;
    let strut_descent = strut_metrics.descent + strut_leading / 2.0;
    let max_ascent = strut_ascent.max(ascent);
    let max_descent = strut_descent.max(descent);
    let line_height = max_ascent + max_descent;
    let container_width = layout_box.dimensions.content.width;
    let container_x = layout_box.dimensions.content.x;
    let container_y = layout_box.dimensions.content.y;
    let remaining_width = (container_width - width).max(0.0);
    let align_offset = match container_style.text_align {
        megi_css::TextAlign::Left | megi_css::TextAlign::Justify => 0.0,
        megi_css::TextAlign::Right => remaining_width,
        megi_css::TextAlign::Center => remaining_width / 2.0,
    };
    let box_h = ascent + descent;
    let y = container_y + (max_ascent - ascent).clamp(0.0, (line_height - box_h).max(0.0));
    let line_text = if identity {
        match &mut layout_box.children[0].box_type {
            BoxType::TextNode(original) => std::mem::take(original),
            _ => return None,
        }
    } else {
        // Rebuild the collapsed string (single spaces between words, trimmed at
        // the edges) in a second walk that only copies segments.
        let mut rebuilt = String::with_capacity(text.len());
        let mut rebuilt_has_word = false;
        let mut pending = false;
        let mut i = 0usize;
        while i < bytes.len() {
            if matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                pending = true;
                i += 1;
                while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                    i += 1;
                }
                continue;
            }
            if pending && rebuilt_has_word {
                rebuilt.push(' ');
            }
            pending = false;
            let start = i;
            while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                i += 1;
            }
            rebuilt.push_str(&text[start..i]);
            rebuilt_has_word = true;
        }
        rebuilt
    };
    let mut text_box =
        LayoutBox::with_shared_style(BoxType::TextNode(line_text), Some(child_style));
    text_box.dimensions.content = Rect::new(container_x + align_offset, y, width, box_h);
    text_box.baseline = ascent;
    text_box.text_decoration_metrics = child_metrics.text_decoration;
    let mut line_box = LayoutBox::new(BoxType::LineBox, None);
    line_box.dimensions.content = Rect::new(container_x, container_y, container_width, line_height);
    line_box.baseline = max_ascent;
    line_box.children = vec![text_box];
    layout_box.children = vec![line_box];
    Some(result)
}

pub(crate) fn layout_inline_formatting_context_with_measurer_and_pos(
    layout_box: &mut LayoutBox,
    definite_height: Option<f32>,
    measurer: &dyn TextMeasurer,
    pos: crate::block::PositioningContext<'_>,
) -> ChildrenLayout {
    // Inline token collection below takes the container's children apart and
    // builds fresh line boxes, so addresses and structure seen by earlier
    // intrinsic probes no longer describe the tree: drop the pass memo.
    pos.memo.clear();
    if let Some(result) =
        try_plain_text_child(layout_box, measurer, pos.wrap_long_words, pos.plain_hint)
    {
        return result;
    }
    let mut result = ChildrenLayout::default();
    let container_width = layout_box.dimensions.content.width;
    let container_x = layout_box.dimensions.content.x;
    let container_y = layout_box.dimensions.content.y;
    let container_style = layout_box
        .style
        .take()
        .unwrap_or_else(|| Arc::new(ComputedStyle::initial()));

    // 1. Flatten children into a sequential stream of inline tokens. Atomic
    // inline-level boxes (inline-block/replaced) are laid out here so the line breaker
    // knows their margin box and baseline; floats are moved out of band so the breaker
    // can place them in the formatting context (CSS 2.2 §9.5).
    // Rough one-pass estimate of the token/text volume so the per-IFC buffers are
    // allocated once instead of growing through several reallocations. Nested inline
    // boxes are underestimated on purpose: the estimate never needs to be exact.
    let mut estimated_tokens = 2usize;
    let mut estimated_text = 0usize;
    let mut control_direction = None;
    fn estimate(boxes: &[LayoutBox], tokens: &mut usize, text: &mut usize) {
        for child in boxes {
            match &child.box_type {
                BoxType::TextNode(txt) => {
                    *text += txt.len();
                    *tokens += txt.len() / 5 + 3;
                }
                BoxType::InlineNode(_) => {
                    *tokens += 2;
                    estimate(&child.children, tokens, text);
                }
                _ => *tokens += 1,
            }
        }
    }
    for child in &layout_box.children {
        if control_direction.is_none() {
            control_direction = bidi_control_direction(child);
        }
    }
    estimate(
        &layout_box.children,
        &mut estimated_tokens,
        &mut estimated_text,
    );
    let mut tokens = Vec::with_capacity(estimated_tokens);
    let mut text_pool = String::with_capacity(estimated_text + 64);
    let mut styles: Vec<Arc<ComputedStyle>> = Vec::with_capacity(16);
    let mut inline_children = std::mem::take(&mut layout_box.children);
    let mut out_of_flow = Vec::new();
    let mut floats: Vec<LayoutBox> = Vec::new();
    collect_inline_tokens(
        &mut inline_children,
        measurer,
        &mut text_pool,
        &mut styles,
        &mut tokens,
        container_width,
        definite_height,
        pos,
        &mut out_of_flow,
        &mut floats,
    );

    // CSS 2.2 §9.6/§10.3.7: out-of-flow descendants are positioned after their
    // containing block's geometry is known, against the nearest positioned
    // ancestor (tracked by `pos`). The IFC container origin supplies the static
    // position when the box's offsets leave it unspecified.
    let place_out_of_flow = |layout_box: &mut LayoutBox, out_of_flow: Vec<LayoutBox>| {
        for mut child in out_of_flow {
            let fixed = child
                .style
                .as_ref()
                .is_some_and(|style| style.position == megi_css::Position::Fixed);
            let (cb, cb_height) = if fixed {
                (pos.viewport, Some(pos.viewport.height))
            } else {
                (pos.abs_cb, pos.abs_cb_height)
            };
            crate::block::layout_absolutely_positioned(
                &mut child,
                cb,
                cb_height,
                container_x,
                container_y,
                pos,
                measurer,
            );
            layout_box.children.push(child);
        }
    };

    if tokens.is_empty() {
        layout_box.children.clear();
        place_out_of_flow(layout_box, out_of_flow);
        layout_box.style = Some(container_style);
        return result;
    }

    // 2. Strut metrics for the containing block container per CSS 2.2 §10.8
    let strut_metrics = metrics_styled(measurer, &container_style);
    let strut_leading = strut_metrics.line_height - (strut_metrics.ascent + strut_metrics.descent);
    let strut_ascent = strut_metrics.ascent + strut_leading / 2.0;
    let strut_descent = strut_metrics.descent + strut_leading / 2.0;

    let bidi_active = container_style.direction == megi_css::Direction::Rtl
        || container_style.unicode_bidi != megi_css::UnicodeBidi::Normal
        || crate::bidi::contains_rtl_or_bidi(&text_pool)
        || control_direction.is_some();
    let mut persistent_active_boxes: Vec<ActiveBoxInfo> = Vec::new();
    let mut line_boxes: Vec<LayoutBox> = Vec::new();
    let mut current_line_y = container_y;

    if floats.is_empty() {
        // 3. Break tokens into lines at valid soft wrap opportunities.
        // A flex item shrunk below its min-content width also allows breaks inside
        // an otherwise unbreakable word (CSS Flexbox 1 §4.5, min-width: auto -> 0).
        let lines = break_into_lines(
            tokens,
            &mut text_pool,
            &styles,
            container_width,
            measurer,
            pos.wrap_long_words,
        );

        if lines.is_empty() {
            layout_box.children.clear();
            place_out_of_flow(layout_box, out_of_flow);
            layout_box.style = Some(container_style);
            return result;
        }

        // 4. Construct LineBox layout boxes and resolve baseline / vertical-align.
        for mut line in lines {
            if bidi_active {
                reorder_line_tokens_bidi(
                    &mut line.tokens,
                    &mut text_pool,
                    &styles,
                    &container_style,
                    control_direction,
                );
            }
            let ctx = LineContext {
                container_x,
                line_y: current_line_y,
                container_width,
                percentage_width: container_width,
                container_style: &container_style,
                strut_ascent,
                strut_descent,
                justify: line.justified && container_style.text_align == TextAlign::Justify,
                ends_with_forced_break: line.ends_with_forced_break,
                quirks: pos.quirks,
            };
            let (line_box, new_active) = format_line(
                line.tokens,
                &text_pool,
                &styles,
                &ctx,
                measurer,
                persistent_active_boxes,
            );

            current_line_y += line_box.dimensions.content.height;
            persistent_active_boxes = new_active;
            line_boxes.push(line_box);
        }
    } else {
        // 5. Float-aware path (CSS 2.2 §9.5): a float nested in this IFC shortens the
        // line boxes it intersects, and lines below it recover the full content width.
        let tokens = if pos.wrap_long_words {
            split_long_words(tokens, &mut text_pool, &styles, container_width, measurer)
        } else {
            tokens
        };
        let content = layout_box.dimensions.content;
        let mut flow = FloatFlow::new(content, definite_height, measurer, pos);
        let mut breaker = FloatLineBreaker::new(tokens, floats);
        while let Some(mut line) = breaker.next_line(
            current_line_y,
            &mut flow,
            &mut text_pool,
            &styles,
            container_width,
            measurer,
        ) {
            if bidi_active {
                reorder_line_tokens_bidi(
                    &mut line.tokens,
                    &mut text_pool,
                    &styles,
                    &container_style,
                    control_direction,
                );
            }
            let ctx = LineContext {
                container_x: line.left,
                line_y: current_line_y,
                container_width: line.width,
                percentage_width: container_width,
                container_style: &container_style,
                strut_ascent,
                strut_descent,
                justify: line.justified && container_style.text_align == TextAlign::Justify,
                ends_with_forced_break: line.ends_with_forced_break,
                quirks: pos.quirks,
            };
            let (line_box, new_active) = format_line(
                line.tokens,
                &text_pool,
                &styles,
                &ctx,
                measurer,
                persistent_active_boxes,
            );

            current_line_y += line_box.dimensions.content.height;
            persistent_active_boxes = new_active;
            line_boxes.push(line_box);
        }

        let (placed_floats, float_extent) = flow.into_parts();
        result.set_float_extent(float_extent);
        // Floats first: they paint in the float phase regardless of child order, and the
        // line boxes follow in flow order.
        let mut children = placed_floats;
        children.append(&mut line_boxes);
        layout_box.children = children;
        place_out_of_flow(layout_box, out_of_flow);
        layout_box.style = Some(container_style);
        return result;
    }

    layout_box.children = line_boxes;
    place_out_of_flow(layout_box, out_of_flow);
    layout_box.style = Some(container_style);
    result
}
