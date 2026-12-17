//! Experimental Y autohint: snaps horizontal stem edges of a glyph outline
//! toward the pixel grid before rasterization (opt-in, `MEGI_AUTOHINT_Y`).
//!
//! Chrome on Linux rasterizes through FreeType with hinting: horizontal stems
//! land on pixel boundaries. `ab_glyph` does no hinting, so Megi's antialiased
//! rows blur stems the browser renders crisp. This module implements the
//! classic light-autohint step in safe Rust without bytecode interpretation:
//! detect nearly-horizontal line edges in pixel space, pair them into stems,
//! and warp every outline point with a monotone piecewise-linear map that
//! moves each stem's edges to integer rows (keeping the stem's rounded
//! height). It is a bounded approximation, validated against Chrome captures.

use ab_glyph::{Outline, OutlineCurve, Point, Rect};

mod x;

pub(crate) use x::snap_x;

/// Maximum stem height considered for snapping, in pixels.
pub(super) const MAX_STEM_PX: f32 = 4.0;
/// Minimum stem height considered for snapping, in pixels.
pub(super) const MIN_STEM_PX: f32 = 0.4;
/// Stems thinner than this are left alone (hairlines would disappear).
pub(super) const MIN_SNAPPED_PX: f32 = 0.75;

/// Inserts `(old, new)` into a sorted monotone map if it preserves both orders.
pub(super) fn insert_monotone(map: &mut Vec<(f32, f32)>, (old, new): (f32, f32)) {
    let position = map.partition_point(|&(o, _)| o < old);
    if position > 0 {
        let (prev_old, prev_new) = map[position - 1];
        if old <= prev_old + 0.05 || new <= prev_new + 0.05 {
            return;
        }
    }
    if let Some(&(next_old, next_new)) = map.get(position)
        && (old >= next_old - 0.05 || new >= next_new - 0.05)
    {
        return;
    }
    map.insert(position, (old, new));
}

/// One nearly-horizontal edge of the outline in pixel space.
struct Edge {
    y: f32,
    /// `x` direction of the segment (used to pair opposite sides of a stem).
    dir: f32,
}

/// Snaps horizontal stem edges of `outline` (font units) toward integer pixel
/// rows. `scale` and `position` are the same values `OutlinedGlyph::draw`
/// uses; `px_bounds` is the unshifted pixel bounding box.
///
/// Returns `true` when the outline changed.
pub(crate) fn snap_y(
    outline: &mut Outline,
    scale: ab_glyph::PxScaleFactor,
    position: Point,
    px_bounds: Rect,
    blue_heights: &[Option<f32>],
) -> bool {
    let v_factor = -scale.vertical;
    if !v_factor.is_finite() || v_factor == 0.0 {
        return false;
    }
    let offset = position - px_bounds.min;
    let to_px = |y: f32| y * v_factor + offset.y;
    let from_px = |y: f32| (y - offset.y) / v_factor;

    // Collect nearly-horizontal line edges (in pixel space).
    let mut edges: Vec<Edge> = Vec::new();
    for curve in &outline.curves {
        if let OutlineCurve::Line(p0, p1) = curve {
            let (y0, y1) = (to_px(p0.y), to_px(p1.y));
            if (y0 - y1).abs() <= 0.02 {
                let dir = if p1.x >= p0.x { 1.0 } else { -1.0 };
                edges.push(Edge {
                    y: (y0 + y1) * 0.5,
                    dir,
                });
            }
        }
    }
    edges.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));

    // Pair consecutive edges into stems: nearest edge below within the stem
    // range, preferring the opposite x direction (the two sides of a stem).
    let mut used = vec![false; edges.len()];
    let mut constraints: Vec<(f32, f32)> = Vec::new();
    for i in 0..edges.len() {
        if used[i] {
            continue;
        }
        let mut best: Option<usize> = None;
        for j in (i + 1)..edges.len() {
            if used[j] {
                continue;
            }
            let height = edges[j].y - edges[i].y;
            if height < MIN_STEM_PX {
                continue;
            }
            if height > MAX_STEM_PX {
                break;
            }
            let opposite = edges[j].dir != edges[i].dir;
            match best {
                Some(current) if !opposite => {
                    let _ = current;
                }
                _ => {
                    best = Some(j);
                    if opposite {
                        break;
                    }
                }
            }
        }
        let Some(j) = best else {
            continue;
        };
        let height = edges[j].y - edges[i].y;
        if height < MIN_SNAPPED_PX {
            continue;
        }
        used[i] = true;
        used[j] = true;
        let snapped_height = height.round().clamp(1.0, 3.0);
        let top = edges[i].y.round();
        constraints.push((edges[i].y, top));
        constraints.push((edges[j].y, top + snapped_height));
    }
    // Blue zones first: the font's x-height and cap-height rows align to the
    // pixel grid consistently across every glyph (FreeType's light autohint
    // does the same with its blue zones). Stem constraints are then inserted
    // only where they keep the map monotone.
    let mut monotone: Vec<(f32, f32)> = Vec::with_capacity(constraints.len() + 2);
    for height in blue_heights.iter().flatten() {
        let old = to_px(*height);
        let new = old.round();
        if (old - new).abs() > 0.02 {
            insert_monotone(&mut monotone, (old, new));
        }
    }
    constraints.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for constraint in constraints {
        insert_monotone(&mut monotone, constraint);
    }
    if monotone.is_empty() {
        return false;
    }
    let warp = |y: f32| -> f32 {
        let first = monotone[0];
        let last = monotone[monotone.len() - 1];
        if y <= first.0 {
            return y + (first.1 - first.0);
        }
        if y >= last.0 {
            return y + (last.1 - last.0);
        }
        for window in monotone.windows(2) {
            let ((o0, n0), (o1, n1)) = (window[0], window[1]);
            if y >= o0 && y <= o1 {
                let t = (y - o0) / (o1 - o0);
                return n0 + t * (n1 - n0);
            }
        }
        y
    };
    let mut changed = false;
    let mut warp_point = |point: &mut Point| {
        let hinted = from_px(warp(to_px(point.y)));
        if hinted != point.y {
            point.y = hinted;
            changed = true;
        }
    };
    for curve in &mut outline.curves {
        match curve {
            OutlineCurve::Line(p0, p1) => {
                warp_point(p0);
                warp_point(p1);
            }
            OutlineCurve::Quad(p0, p1, p2) => {
                warp_point(p0);
                warp_point(p1);
                warp_point(p2);
            }
            OutlineCurve::Cubic(p0, p1, p2, p3) => {
                warp_point(p0);
                warp_point(p1);
                warp_point(p2);
                warp_point(p3);
            }
        }
    }
    if changed {
        // Bounds must contain every hinted point or the rasterizer clips ink.
        let mut min = Point {
            x: f32::MAX,
            y: f32::MAX,
        };
        let mut max = Point {
            x: f32::MIN,
            y: f32::MIN,
        };
        let mut visit = |point: Point| {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
        };
        for curve in &outline.curves {
            match curve {
                OutlineCurve::Line(p0, p1) => {
                    visit(*p0);
                    visit(*p1);
                }
                OutlineCurve::Quad(p0, p1, p2) => {
                    visit(*p0);
                    visit(*p1);
                    visit(*p2);
                }
                OutlineCurve::Cubic(p0, p1, p2, p3) => {
                    visit(*p0);
                    visit(*p1);
                    visit(*p2);
                    visit(*p3);
                }
            }
        }
        if min.x <= max.x {
            outline.bounds = Rect { min, max };
        }
    }
    changed
}

/// Rasterizes `outline` into `data` exactly like `OutlinedGlyph::draw` does
/// (same scale, offset and pixel grid), writing rows of `stride` bytes with a
/// `col_offset` leading column.
pub(crate) fn rasterize(
    outline: &Outline,
    scale: ab_glyph::PxScaleFactor,
    position: Point,
    px_bounds: Rect,
    data: &mut [u8],
    stride: usize,
    col_offset: usize,
) {
    use ab_glyph_rasterizer::Rasterizer;
    let h_factor = scale.horizontal;
    let v_factor = -scale.vertical;
    let offset = position - px_bounds.min;
    let (width, height) = (px_bounds.width() as usize, px_bounds.height() as usize);
    let scale_up = |&Point { x, y }: &Point| Point {
        x: x * h_factor,
        y: y * v_factor,
    };
    let rasterizer =
        outline
            .curves
            .iter()
            .fold(Rasterizer::new(width, height), |mut rasterizer, curve| {
                match curve {
                    OutlineCurve::Line(p0, p1) => {
                        rasterizer.draw_line(scale_up(p0) + offset, scale_up(p1) + offset);
                    }
                    OutlineCurve::Quad(p0, p1, p2) => {
                        rasterizer.draw_quad(
                            scale_up(p0) + offset,
                            scale_up(p1) + offset,
                            scale_up(p2) + offset,
                        );
                    }
                    OutlineCurve::Cubic(p0, p1, p2, p3) => {
                        rasterizer.draw_cubic(
                            scale_up(p0) + offset,
                            scale_up(p1) + offset,
                            scale_up(p2) + offset,
                            scale_up(p3) + offset,
                        );
                    }
                }
                rasterizer
            });
    rasterizer.for_each_pixel_2d(|x, y, coverage| {
        let index = y as usize * stride + x as usize + col_offset;
        if let Some(slot) = data.get_mut(index) {
            *slot = (coverage.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_outline(top: f32, bottom: f32) -> Outline {
        // y-up font units; with v_factor = -1 the pixel rows are -y.
        let (t, b) = (top, bottom);
        Outline {
            bounds: Rect {
                min: Point { x: 0.0, y: b },
                max: Point { x: 10.0, y: t },
            },
            curves: vec![
                OutlineCurve::Line(Point { x: 0.0, y: t }, Point { x: 10.0, y: t }),
                OutlineCurve::Line(Point { x: 10.0, y: t }, Point { x: 10.0, y: b }),
                OutlineCurve::Line(Point { x: 10.0, y: b }, Point { x: 0.0, y: b }),
                OutlineCurve::Line(Point { x: 0.0, y: b }, Point { x: 0.0, y: t }),
            ],
        }
    }

    #[test]
    fn snaps_a_fractional_horizontal_stem_to_the_pixel_grid() {
        // Pixel rows: 10.3 (top) and 11.2 (bottom): height 0.9 -> 1.
        let mut outline = rect_outline(-10.3, -11.2);
        let scale = ab_glyph::PxScaleFactor {
            horizontal: 1.0,
            vertical: 1.0,
        };
        let position = Point { x: 0.0, y: 0.0 };
        let bounds = Rect {
            min: Point { x: 0.0, y: 10.0 },
            max: Point { x: 10.0, y: 12.0 },
        };
        assert!(snap_y(&mut outline, scale, position, bounds, &[]));
        let ys: Vec<f32> = outline
            .curves
            .iter()
            .map(|curve| match curve {
                OutlineCurve::Line(p0, _) => p0.y,
                _ => unreachable!(),
            })
            .collect();
        assert!(
            ys.iter().all(|y| y.fract() == 0.0),
            "stem edges must land on integer rows: {ys:?}"
        );
    }

    #[test]
    fn round_letter_mask_changes_when_hinted() {
        use crate::FontDatabase;
        use crate::types::FontStyle;
        use fontdb::Stretch;
        let db = FontDatabase::new_with_bundled_fonts();
        let font = db
            .font(&["sans-serif"], 400, FontStyle::Normal, Stretch::Normal)
            .expect("bundled sans-serif");
        let gid = u32::from(font.glyph_id('o').expect("glyph for 'o'"));
        let plain = font.rasterize_glyph_frac(16.0, gid, 0.0).expect("plain");
        let hinted = font
            .rasterize_glyph_frac_with_hint(16.0, gid, 0.0, true)
            .expect("hinted");
        assert_eq!((plain.width, plain.height), (hinted.width, hinted.height));
        assert!(
            plain.data != hinted.data,
            "the Y autohint must change the mask of a round letter"
        );
    }

    #[test]
    fn leaves_an_already_aligned_stem_untouched() {
        let mut outline = rect_outline(-10.0, -11.0);
        let scale = ab_glyph::PxScaleFactor {
            horizontal: 1.0,
            vertical: 1.0,
        };
        let position = Point { x: 0.0, y: 0.0 };
        let bounds = Rect {
            min: Point { x: 0.0, y: 10.0 },
            max: Point { x: 10.0, y: 11.0 },
        };
        assert!(!snap_y(&mut outline, scale, position, bounds, &[]));
    }
}
