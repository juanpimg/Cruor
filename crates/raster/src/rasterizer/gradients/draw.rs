//! Gradient tile rasterization.

#[allow(unused_imports)]
use super::*;

impl Pixmap {
    /// Rasterizes one CSS gradient tile with analytic edge antialiasing.
    ///
    /// Colors are interpolated in the gradient's configured CSS `InterpolationSpace`
    /// (`Srgb`, `SrgbLinear`, or `Oklab`), `repeating-*` gradients wrap between their
    /// first and last resolved stop, and the active clip stack is honoured.
    pub fn draw_gradient(&mut self, rect: Rect, gradient: &megi_display::Gradient) {
        if gradient.stops.len() < 2
            || rect.width <= 0.0
            || rect.height <= 0.0
            || !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
        {
            return;
        }
        let area = (rect.width * rect.height) as usize;
        if area > 16_777_216 {
            return;
        }
        let stops = &gradient.stops[..gradient.stops.len().min(MAX_GRADIENT_STOPS)];
        let (linear_axis, radial, conic) = match &gradient.kind {
            megi_display::GradientKind::Linear(linear) => (
                Some(linear_gradient_axis(rect, linear.direction)),
                None,
                None,
            ),
            megi_display::GradientKind::Radial(radial) => {
                (None, Some(radial_gradient_geometry(rect, radial)), None)
            }
            megi_display::GradientKind::Conic(conic) => {
                let center_x = resolve_gradient_position(conic.position.x, rect.x, rect.width);
                let center_y = resolve_gradient_position(conic.position.y, rect.y, rect.height);
                (None, None, Some((center_x, center_y, conic.from_angle)))
            }
        };
        let Some(clip) = self.clip_rect() else {
            return;
        };
        let line_length = match (&linear_axis, &radial, &conic) {
            (Some(axis), _, _) => axis.4,
            (_, Some(Some((_, _, rx, ry))), _) => (rx + ry) / 2.0,
            (_, _, Some(_)) => 1.0,
            _ => return,
        };
        let resolved = resolve_gradient_stops(stops, line_length);
        let hints_slice = &gradient.hints[..gradient.hints.len().min(MAX_GRADIENT_STOPS - 1)];
        let hints = resolve_gradient_hints(hints_slice, line_length);
        let x0 = rect.x.max(clip.x).floor().max(0.0) as u32;
        let y0 = rect.y.max(clip.y).floor().max(0.0) as u32;
        let x1 = ((rect.x + rect.width).min(clip.x + clip.width))
            .ceil()
            .clamp(0.0, self.width as f32) as u32;
        let y1 = ((rect.y + rect.height).min(clip.y + clip.height))
            .ceil()
            .clamp(0.0, self.height as f32) as u32;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let rect_x1 = rect.x + rect.width;
        let rect_y1 = rect.y + rect.height;
        let first_cov_x = overlap_coverage(rect.x.max(x0 as f32), rect_x1.min(x0 as f32 + 1.0));
        let last_cov_x = if x1 - x0 > 1 {
            overlap_coverage(rect.x.max((x1 - 1) as f32), rect_x1.min(x1 as f32))
        } else {
            first_cov_x
        };
        let stride = self.width as usize;
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            let coverage_y = overlap_coverage(rect.y.max(y as f32), rect_y1.min(y as f32 + 1.0));
            if coverage_y == 0 {
                continue;
            }
            let row = y as usize * stride;
            let full_row = coverage_y == 256;
            // Fast path for purely vertical linear gradients (`dx == 0.0`): color
            // is constant across the entire row.
            if let Some((_cx, center_y, dx, dy, line)) = linear_axis
                && dx == 0.0
            {
                let t = ((py - center_y) * dy / line) + 0.5;
                let color = sample_gradient(
                    &resolved,
                    &hints,
                    gradient.repeating,
                    t,
                    gradient.interpolation,
                );
                let has_left = !full_row || first_cov_x != 256;
                let has_right = (x1 - x0 > 1) && (!full_row || last_cov_x != 256);
                let full_begin = x0 + u32::from(first_cov_x != 256);
                let full_end = x1 - u32::from(x1 - x0 > 1 && last_cov_x != 256);
                if full_row && full_begin < full_end {
                    let span = &mut self.pixels[row + full_begin as usize..row + full_end as usize];
                    if color.a == 255 {
                        span.fill(color);
                    } else if color.a > 0 {
                        for dst in span {
                            *dst = blend_over(*dst, color);
                        }
                    }
                    if has_left && first_cov_x > 0 {
                        let cov = (u32::from(first_cov_x) * 256) as f32 / 65536.0;
                        let alpha = (f32::from(color.a) * cov).round() as u8;
                        let slot = &mut self.pixels[row + x0 as usize];
                        *slot = blend_over(*slot, Color::new(color.r, color.g, color.b, alpha));
                    }
                    if has_right && last_cov_x > 0 {
                        let cov = (u32::from(last_cov_x) * 256) as f32 / 65536.0;
                        let alpha = (f32::from(color.a) * cov).round() as u8;
                        let slot = &mut self.pixels[row + (x1 - 1) as usize];
                        *slot = blend_over(*slot, Color::new(color.r, color.g, color.b, alpha));
                    }
                    continue;
                }
            }
            let radial_dy = radial
                .flatten()
                .map(|(cx, cy, rx, ry)| (cx, rx, ((py - cy) / ry).powi(2)));
            let linear_y_term =
                linear_axis.map(|(cx, cy, dx, dy, line)| (cx, dx, (py - cy) * dy, line));
            for x in x0..x1 {
                let coverage_x = if x == x0 {
                    first_cov_x
                } else if x + 1 == x1 {
                    last_cov_x
                } else {
                    256
                };
                if coverage_x == 0 {
                    continue;
                }
                let px = x as f32 + 0.5;
                let t = if let Some((center_x, dx, y_term, line)) = linear_y_term {
                    (((px - center_x) * dx + y_term) / line) + 0.5
                } else if let Some((center_x, rx, dy2)) = radial_dy {
                    (((px - center_x) / rx).powi(2) + dy2).sqrt()
                } else if let Some((center_x, center_y, from_angle)) = conic {
                    // CSS conic angles start at the top and grow clockwise.
                    let angle = (px - center_x).atan2(-(py - center_y)).to_degrees();
                    ((angle - from_angle).rem_euclid(360.0)) / 360.0
                } else {
                    continue;
                };
                let color = sample_gradient(
                    &resolved,
                    &hints,
                    gradient.repeating,
                    t,
                    gradient.interpolation,
                );
                let src = if full_row && coverage_x == 256 {
                    color
                } else {
                    let coverage = (u32::from(coverage_x) * u32::from(coverage_y)) as f32 / 65536.0;
                    if coverage <= 0.0 {
                        continue;
                    }
                    let alpha = (f32::from(color.a) * coverage).round() as u8;
                    Color::new(color.r, color.g, color.b, alpha)
                };
                let slot = &mut self.pixels[row + x as usize];
                *slot = blend_over(*slot, src);
            }
        }
    }
}
