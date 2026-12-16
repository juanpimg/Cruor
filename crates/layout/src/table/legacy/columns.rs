use super::*;
use crate::block::{
    IntrinsicMemo, PlainHint, additive_text_widths, intrinsic_content_widths,
    intrinsic_content_widths_uncached, is_inline_level, needs_whitespace_collapse,
};

/// Resolves the used `border-spacing` of a table box.
///
/// CSS 2.1 §17.6.1: the initial value is `0`. The HTML UA stylesheet provides `2px` for
/// `<table>` elements, and author declarations (including `border-spacing: 0`) override it.
/// A value of `(0.0, 0.0)` is therefore a valid explicit spacing, not "unspecified".
pub(super) fn border_spacing(style: &megi_css::ComputedStyle) -> (f32, f32) {
    let (mut horizontal, mut vertical) = style.border_spacing;
    if horizontal.is_nan() || vertical.is_nan() {
        horizontal = DEFAULT_BORDER_SPACING;
        vertical = DEFAULT_BORDER_SPACING;
    }
    (horizontal.max(0.0), vertical.max(0.0))
}

/// Computes `(column_count, Vec<(min_width, max_width)>)` for the table grid.
pub(super) fn collect_row_cell_metrics(
    row: &mut LayoutBox,
    cells: &mut Vec<CellMetrics>,
    hints: &mut Vec<Option<PlainHint>>,
    column_count: &mut usize,
    available_width: f32,
    measurer: &dyn TextMeasurer,
    memo: &IntrinsicMemo,
) {
    let mut next_column = 0usize;
    for cell in row.children.iter_mut() {
        if !is_cell(cell) {
            continue;
        }
        let colspan = usize::from(cell.colspan.max(1))
            .min(MAX_TABLE_COLUMNS.saturating_sub(next_column).max(1));
        let (min_width, max_width, hint) =
            cell_intrinsic_widths(cell, available_width, measurer, memo);
        hints.push(hint);
        // CSS 2.1 §17.5.2.2: a percentage `width` on a cell that spans one column
        // reserves that share of the table; spanning cells keep content sizing.
        let percent = if colspan == 1 {
            cell.style.as_ref().and_then(|style| match style.width {
                Length::Percent(percent) => Some((percent / 100.0).clamp(0.0, 1.0)),
                _ => None,
            })
        } else {
            None
        };
        cells.push(CellMetrics {
            column: next_column,
            colspan,
            min_width,
            max_width,
            percent,
        });
        *column_count = (*column_count)
            .max(next_column + colspan)
            .min(MAX_TABLE_COLUMNS);
        next_column += colspan;
    }
}

/// `(column_count, per-column (min, max) widths, per-column percent shares,
/// per-cell plain hints in traversal order)` from [`compute_column_widths`].
pub(super) type ColumnWidths = (
    usize,
    Vec<(f32, f32)>,
    Vec<Option<f32>>,
    Vec<Option<PlainHint>>,
);

pub(super) fn compute_column_widths(
    table: &mut LayoutBox,
    available_width: f32,
    measurer: &dyn TextMeasurer,
    memo: &IntrinsicMemo,
) -> ColumnWidths {
    let mut cells: Vec<CellMetrics> = Vec::with_capacity(8);
    let mut hints: Vec<Option<PlainHint>> = Vec::with_capacity(8);
    let mut column_count = 0usize;
    // Direct iteration over rows/row-groups: the old `rows_of_mut` helper allocated a
    // boxed `dyn Iterator` per table child.
    for child in table.children.iter_mut() {
        if is_row(child) {
            collect_row_cell_metrics(
                child,
                &mut cells,
                &mut hints,
                &mut column_count,
                available_width,
                measurer,
                memo,
            );
        } else if matches!(child.box_type, BoxType::TableRowGroup(_)) {
            for row in child.children.iter_mut() {
                if is_row(row) {
                    collect_row_cell_metrics(
                        row,
                        &mut cells,
                        &mut hints,
                        &mut column_count,
                        available_width,
                        measurer,
                        memo,
                    );
                }
            }
        }
    }
    let mut columns: Vec<(f32, f32)> = vec![(0.0, 0.0); column_count.max(1)];
    let mut percents: Vec<Option<f32>> = vec![None; column_count.max(1)];
    for cell in &cells {
        if cell.colspan != 1 || cell.column >= columns.len() {
            continue;
        }
        columns[cell.column].0 = columns[cell.column].0.max(cell.min_width);
        columns[cell.column].1 = columns[cell.column].1.max(cell.max_width);
        if let Some(percent) = cell.percent {
            let slot = &mut percents[cell.column];
            *slot = Some(slot.map_or(percent, |current: f32| current.max(percent)));
        }
    }
    // Spanning cells: make the spanned column sum wide enough.
    let spacing_h = table
        .style
        .as_ref()
        .map(|style| border_spacing(style).0)
        .unwrap_or(0.0);
    for cell in &cells {
        if cell.colspan <= 1 {
            continue;
        }
        let start = cell.column;
        let end = (cell.column + cell.colspan).min(columns.len());
        if end <= start {
            continue;
        }
        let spacing = spacing_h * (end - start - 1) as f32;
        let current_min: f32 = columns[start..end]
            .iter()
            .map(|column| column.0)
            .sum::<f32>()
            + spacing;
        if current_min < cell.min_width {
            let share = (cell.min_width - current_min) / (end - start) as f32;
            for column in &mut columns[start..end] {
                column.0 += share;
            }
        }
        let current_max: f32 = columns[start..end]
            .iter()
            .map(|column| column.1)
            .sum::<f32>()
            + spacing;
        if current_max < cell.max_width {
            let share = (cell.max_width - current_max) / (end - start) as f32;
            for column in &mut columns[start..end] {
                column.1 += share;
            }
        }
    }
    (columns.len(), columns, percents, hints)
}

/// Min/max content widths of a cell, including its own horizontal decoration,
/// plus the plain-text hint for cells shaped exactly like the final-layout
/// plain fast path (`try_plain_text_child`): word widths measured here are
/// handed to that cell's layout instead of being re-measured word by word.
pub(super) fn cell_intrinsic_widths(
    cell: &mut LayoutBox,
    available_width: f32,
    measurer: &dyn TextMeasurer,
    memo: &IntrinsicMemo,
) -> (f32, f32, Option<PlainHint>) {
    resolve_horizontal_edges(cell, available_width);
    if let Some((minimum, maximum, hint)) = plain_cell_intrinsic(cell, measurer) {
        // See the advanced path: an empty cell's intrinsic width is zero (#695).
        let clamped = crate::table::clamp_cell_max_width(cell, available_width, minimum, maximum);
        return (clamped.0, clamped.1, Some(hint));
    }
    let (minimum, maximum) = if cell.children.iter().all(is_inline_level) {
        intrinsic_content_widths_uncached(cell, available_width, measurer)
    } else {
        intrinsic_content_widths(cell, available_width, measurer, memo)
    };
    // See the advanced path: an empty cell's intrinsic width is zero (#695).
    let clamped = crate::table::clamp_cell_max_width(
        cell,
        available_width,
        minimum.max(0.0),
        maximum.max(0.0),
    );
    (clamped.0, clamped.1, None)
}

/// Intrinsic widths of a plain single-text cell, bit-identical to the generic
/// collect for that shape, plus the word-width hint for final layout.
///
/// Gates mirror both sides exactly: the generic additive path (Normal/Nowrap,
/// no transform, additive measurer, text already in collapsed form so the
/// collapsed text is the raw text) and `try_plain_text_child` (single static
/// non-float text child, ASCII without `-`, LTR/normal-bidi container).
/// Any doubt returns `None` and the generic walk runs unchanged.
fn plain_cell_intrinsic(
    cell: &LayoutBox,
    measurer: &dyn TextMeasurer,
) -> Option<(f32, f32, PlainHint)> {
    if !matches!(
        cell.box_type,
        BoxType::TableCell(_) | BoxType::AnonymousTableCell
    ) || cell.children.len() != 1
    {
        return None;
    }
    let child = &cell.children[0];
    if child.is_float {
        return None;
    }
    let BoxType::TextNode(text) = &child.box_type else {
        return None;
    };
    let child_style = child.style.as_ref()?;
    let cell_style = cell.style.as_ref()?;
    if child_style.position != megi_css::Position::Static
        || !matches!(
            child_style.white_space,
            megi_css::WhiteSpace::Normal | megi_css::WhiteSpace::Nowrap
        )
        || child_style.text_transform != megi_css::TextTransform::None
        || cell_style.direction != megi_css::Direction::Ltr
        || cell_style.unicode_bidi != megi_css::UnicodeBidi::Normal
    {
        return None;
    }
    if !text.is_ascii() || text.as_bytes().contains(&b'-') || needs_whitespace_collapse(text) {
        return None;
    }
    if !measurer.measure_is_additive() || !text.bytes().any(|byte| byte != b' ') {
        return None;
    }
    let (min_content, max_content, trimmed) = additive_text_widths(measurer, text, child_style);
    if !trimmed.is_finite() || !max_content.is_finite() {
        return None;
    }
    // The generic collect's edges for this cell, grouped exactly as
    // `measure_subtree` groups them (margins, then border+padding), from the
    // dimensions `resolve_horizontal_edges` just resolved off the same style.
    let dimensions = &cell.dimensions;
    let margins = dimensions.margin.left + dimensions.margin.right;
    let decoration = dimensions.border.left
        + dimensions.border.right
        + dimensions.padding.left
        + dimensions.padding.right;
    let edges = margins + decoration;
    // Mirror the generic accumulation for a single inline child exactly:
    // inner bounds start at zero and max/sum the child's, then the outer
    // bounds max against zero after edges are added.
    let inner_min = 0.0f32.max(min_content);
    let inner_max = 0.0f32 + max_content;
    let minimum = 0.0f32.max(inner_min + edges);
    let maximum = 0.0f32.max(inner_max + edges);
    Some((
        minimum,
        maximum,
        PlainHint {
            text_len: text.len(),
            width: trimmed,
            untrimmed_width: max_content,
        },
    ))
}
