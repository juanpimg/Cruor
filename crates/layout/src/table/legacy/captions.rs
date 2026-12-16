//! Table caption layout (CSS 2.1 §17.4): captions sit above or below the grid.

use super::*;

/// Lays out the captions of a table box starting at `y`, returning the height used.
pub(super) fn layout_captions(
    table: &mut LayoutBox,
    x: f32,
    y: f32,
    width: f32,
    measurer: &dyn TextMeasurer,
    pos: PositioningContext<'_>,
) -> f32 {
    let mut total = 0.0;
    let mut current_y = y;
    for child in &mut table.children {
        if !matches!(child.box_type, BoxType::TableCaption(_)) {
            continue;
        }
        resolve_vertical_edges(child, width);
        resolve_horizontal_edges(child, width);
        // #1708: shrink-to-fit caption centered over the table (CSS 2.1 §17.4).
        crate::block::calculate_shrink_to_fit_width(child, width, width, measurer, pos.memo);
        let edges_h = child.dimensions.padding.left
            + child.dimensions.padding.right
            + child.dimensions.border.left
            + child.dimensions.border.right;
        let caption_outer = child.dimensions.content.width + edges_h;
        child.dimensions.content.x = x
            + (width - caption_outer).max(0.0) / 2.0
            + child.dimensions.border.left
            + child.dimensions.padding.left;
        child.dimensions.content.y =
            current_y + child.dimensions.border.top + child.dimensions.padding.top;
        layout_box_contents(child, None, false, measurer, pos);
        let height = child.dimensions.padding.top
            + child.dimensions.padding.bottom
            + child.dimensions.border.top
            + child.dimensions.border.bottom
            + child.dimensions.content.height;
        current_y += height;
        total += height;
    }
    total
}
