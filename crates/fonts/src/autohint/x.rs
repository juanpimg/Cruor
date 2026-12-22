//! X-axis stem snapping for the opt-in hinting rasterizer.
//!
//! The horizontal counterpart of [`snap_y`](super::snap_y): vertical line
//! edges are paired into stems and every outline point is warped with a
//! monotone piecewise-linear map so stem widths become whole pixels. This
//! keeps vertical strokes from smearing across two columns. Lives in its own
//! file to keep `autohint.rs` under the per-file size cap.

use ab_glyph::{Outline, OutlineCurve, Point, Rect};

use super::{MAX_STEM_PX, MIN_SNAPPED_PX, MIN_STEM_PX, insert_monotone};

/// Snaps vertical stem edges of `outline` toward integer pixel columns.
///
/// `scale` and `position` are the values `OutlinedGlyph::draw` uses;
/// `px_bounds` is the unshifted pixel bounding box. Returns `true` when the
/// outline changed.
pub(crate) fn snap_x(
    outline: &mut Outline,
    scale: ab_glyph::PxScaleFactor,
    position: Point,
    px_bounds: Rect,
) -> bool {
    let h_factor = scale.horizontal;
    if !h_factor.is_finite() || h_factor == 0.0 {
        return false;
    }
    let offset = position - px_bounds.min;
    let to_px = |x: f32| x * h_factor + offset.x;
    let from_px = |x: f32| (x - offset.x) / h_factor;

    // Vertical line edges in pixel space: (column, y direction of the segment).
    let mut edges: Vec<(f32, f32)> = Vec::new();
    for curve in &outline.curves {
        if let OutlineCurve::Line(p0, p1) = curve {
            let (x0, x1) = (to_px(p0.x), to_px(p1.x));
            if (x0 - x1).abs() <= 0.02 {
                edges.push(((x0 + x1) * 0.5, if p1.y >= p0.y { 1.0 } else { -1.0 }));
            }
        }
    }
    if edges.is_empty() {
        return false;
    }
    edges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut used = vec![false; edges.len()];
    let mut monotone: Vec<(f32, f32)> = Vec::new();
    for i in 0..edges.len() {
        if used[i] {
            continue;
        }
        let mut best: Option<usize> = None;
        for j in (i + 1)..edges.len() {
            if used[j] {
                continue;
            }
            let width = edges[j].0 - edges[i].0;
            if width < MIN_STEM_PX {
                continue;
            }
            if width > MAX_STEM_PX {
                break;
            }
            let opposite = edges[j].1 != edges[i].1;
            match best {
                Some(_) if !opposite => {}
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
        let width = edges[j].0 - edges[i].0;
        if width < MIN_SNAPPED_PX {
            continue;
        }
        used[i] = true;
        used[j] = true;
        let snapped = width.round().clamp(1.0, 3.0);
        let left = edges[i].0.round();
        insert_monotone(&mut monotone, (edges[i].0, left));
        insert_monotone(&mut monotone, (edges[j].0, left + snapped));
    }
    if monotone.is_empty() {
        return false;
    }
    let warp = |value: f32| -> f32 {
        let first = monotone[0];
        let last = monotone[monotone.len() - 1];
        if value <= first.0 {
            return value + (first.1 - first.0);
        }
        if value >= last.0 {
            return value + (last.1 - last.0);
        }
        for window in monotone.windows(2) {
            let ((o0, n0), (o1, n1)) = (window[0], window[1]);
            if value >= o0 && value <= o1 {
                let t = (value - o0) / (o1 - o0);
                return n0 + t * (n1 - n0);
            }
        }
        value
    };
    let mut changed = false;
    let mut warp_point = |point: &mut Point| {
        let hinted = from_px(warp(to_px(point.x)));
        if hinted != point.x {
            point.x = hinted;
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
