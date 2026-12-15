//! Multi-line fast path for a single plain ASCII text node.
use super::*;

/// Builds the line boxes for a plain ASCII text child that wraps at spaces,
/// mirroring `tokenize_text` + `break_into_lines` + `try_format_simple_text_line`
/// exactly (collapsible spaces, greedy breaks, f32 width arithmetic, strut and
/// alignment) without generic token/style/line buffers.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_plain_wrapped_text_child(
    text: &str,
    measurer: &dyn TextMeasurer,
    child_style: &ComputedStyle,
    container_style: &ComputedStyle,
    container_width: f32,
    container_x: f32,
    container_y: f32,
    wrap_long_words: bool,
) -> Option<Vec<LayoutBox>> {
    if wrap_long_words
        || child_style.text_transform != TextTransform::None
        || child_style.white_space != WhiteSpace::Normal
        || container_style.text_align == TextAlign::Justify
        || container_style.text_overflow == megi_css::TextOverflow::Ellipsis
    {
        return None;
    }
    let letter_spacing = spacing_px(child_style.letter_spacing, child_style.font_size);
    let word_spacing = spacing_px(child_style.word_spacing, child_style.font_size);
    struct FastToken {
        start: usize,
        end: usize,
        width: f32,
        is_space: bool,
    }
    let bytes = text.as_bytes();
    let mut tokens: Vec<FastToken> = Vec::new();
    let mut space_width: Option<f32> = None;
    let mut pending_space = false;
    let mut index = 0usize;
    while index < bytes.len() {
        if matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
            pending_space = true;
            index += 1;
            while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
                index += 1;
            }
            continue;
        }
        if pending_space {
            let width = *space_width.get_or_insert_with(|| {
                shaped_width_with_spacing(measurer, " ", child_style, letter_spacing, word_spacing)
            });
            tokens.push(FastToken {
                start: 0,
                end: 0,
                width,
                is_space: true,
            });
            pending_space = false;
        }
        let start = index;
        while index < bytes.len() && !matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
            index += 1;
        }
        let width = shaped_width_with_spacing(
            measurer,
            &text[start..index],
            child_style,
            letter_spacing,
            word_spacing,
        );
        tokens.push(FastToken {
            start,
            end: index,
            width,
            is_space: false,
        });
    }
    if pending_space {
        let width = *space_width.get_or_insert_with(|| {
            shaped_width_with_spacing(measurer, " ", child_style, letter_spacing, word_spacing)
        });
        tokens.push(FastToken {
            start: 0,
            end: 0,
            width,
            is_space: true,
        });
    }
    if !tokens.iter().any(|token| !token.is_space) {
        return Some(Vec::new());
    }
    let mut lines: Vec<(usize, usize)> = Vec::with_capacity(tokens.len() / 4 + 1);
    let mut cur_start = 0usize;
    let mut current_width = 0.0_f32;
    let mut first_visible: Option<usize> = None;
    for current_end in 0..tokens.len() {
        if !tokens[current_end].is_space && first_visible.is_none() {
            first_visible = Some(current_end - cur_start);
        }
        current_width += tokens[current_end].width;
        while current_width > container_width {
            let mut last_break = None;
            let mut scan = current_end;
            loop {
                let relative = scan - cur_start;
                if first_visible.is_some_and(|first| first < relative) && tokens[scan].is_space {
                    last_break = Some(scan);
                    break;
                }
                if scan == cur_start {
                    break;
                }
                scan -= 1;
            }
            let Some(break_index) = last_break else {
                break;
            };
            let mut removed_width = 0.0_f32;
            for token in &tokens[cur_start..=break_index] {
                removed_width += token.width;
            }
            current_width = (current_width - removed_width).max(0.0);
            let mut line_start = cur_start;
            if tokens[line_start].is_space {
                line_start += 1;
            }
            lines.push((line_start, break_index));
            let removed_count = break_index - cur_start + 1;
            cur_start = break_index + 1;
            first_visible = match first_visible {
                Some(previous) if previous >= removed_count => Some(previous - removed_count),
                _ if cur_start <= current_end => tokens[cur_start..=current_end]
                    .iter()
                    .position(|token| !token.is_space),
                _ => None,
            };
        }
    }
    if cur_start < tokens.len() {
        let mut line_start = cur_start;
        if tokens[line_start].is_space {
            line_start += 1;
        }
        let mut line_end = tokens.len();
        while line_end > line_start && tokens[line_end - 1].is_space {
            line_end -= 1;
        }
        if line_start < line_end {
            lines.push((line_start, line_end));
        }
    }
    if lines.is_empty() {
        return Some(Vec::new());
    }
    let child_metrics = metrics_styled(measurer, child_style);
    let (ascent, descent) = line_box_extents(&child_metrics);
    let strut_metrics = metrics_styled(measurer, container_style);
    let strut_leading = strut_metrics.line_height - (strut_metrics.ascent + strut_metrics.descent);
    let strut_ascent = strut_metrics.ascent + strut_leading / 2.0;
    let strut_descent = strut_metrics.descent + strut_leading / 2.0;
    let max_ascent = strut_ascent.max(ascent);
    let max_descent = strut_descent.max(descent);
    let line_height = max_ascent + max_descent;
    let box_h = ascent + descent;
    let mut line_y = container_y;
    let mut line_boxes = Vec::with_capacity(lines.len());
    let child_style = Arc::new(child_style.clone());
    for (start, end) in lines {
        let mut line_text = String::with_capacity(text.len());
        let mut width = 0.0_f32;
        for token in &tokens[start..end] {
            if token.is_space {
                line_text.push(' ');
            } else {
                line_text.push_str(&text[token.start..token.end]);
            }
            width += token.width;
        }
        let remaining_width = (container_width - width).max(0.0);
        let align_offset = match container_style.text_align {
            TextAlign::Left | TextAlign::Justify => 0.0,
            TextAlign::Right => remaining_width,
            TextAlign::Center => remaining_width / 2.0,
        };
        let y = line_y + (max_ascent - ascent).clamp(0.0, (line_height - box_h).max(0.0));
        let mut text_box =
            LayoutBox::with_shared_style(BoxType::TextNode(line_text), Some(child_style.clone()));
        text_box.dimensions.content = Rect::new(container_x + align_offset, y, width, box_h);
        text_box.baseline = ascent;
        text_box.text_decoration_metrics = child_metrics.text_decoration;
        let mut line_box = LayoutBox::new(BoxType::LineBox, None);
        line_box.dimensions.content = Rect::new(container_x, line_y, container_width, line_height);
        line_box.baseline = max_ascent;
        line_box.children = vec![text_box];
        line_boxes.push(line_box);
        line_y += line_height;
    }
    Some(line_boxes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{IntrinsicMemo, PositioningContext};
    use crate::inline::layout_inline_formatting_context_with_measurer_and_pos;

    fn cell(text: &str, width: f32, align: TextAlign) -> LayoutBox {
        let mut style = ComputedStyle::initial();
        style.text_align = align;
        let mut container = LayoutBox::new(BoxType::AnonymousBlock, Some(style.clone()));
        container.dimensions.content = Rect::new(0.0, 0.0, width, 0.0);
        container.children.push(LayoutBox::new(
            BoxType::TextNode(text.to_string()),
            Some(style),
        ));
        container
    }

    fn layout_slow(mut container: LayoutBox, width: f32) -> LayoutBox {
        let memo = IntrinsicMemo::new();
        let mut pos =
            PositioningContext::from_containing_block(Rect::new(0.0, 0.0, width, 0.0), &memo);
        pos.wrap_long_words = true;
        layout_inline_formatting_context_with_measurer_and_pos(
            &mut container,
            None,
            &DefaultTextMeasurer,
            pos,
        );
        container
    }

    #[test]
    fn wrapped_plain_fast_path_matches_general_pipeline() {
        for text in [
            "alpha beta gamma delta epsilon",
            "  alpha   beta gamma  ",
            "one two three four five six seven",
        ] {
            for width in [80.0_f32, 96.0, 120.0] {
                for align in [TextAlign::Left, TextAlign::Right, TextAlign::Center] {
                    let mut fast = cell(text, width, align);
                    layout_inline_formatting_context_with_measurer(&mut fast, &DefaultTextMeasurer);
                    let slow = layout_slow(cell(text, width, align), width);
                    assert_eq!(
                        fast.children, slow.children,
                        "text={text:?} width={width} align={align:?}"
                    );
                }
            }
        }
    }
}
