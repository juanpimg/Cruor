#[allow(unused_imports)]
use super::*;

/// Stores a reduced `sample x sample` block into the reduced component plane.
pub(crate) fn store_block_scaled(
    component: &mut FrameComponent,
    block_col: usize,
    block_row: usize,
    block: &[u8; BLOCK_LEN],
    sample: usize,
) {
    let sample = sample.clamp(1, 8);
    let base_x = block_col * sample;
    let base_y = block_row * sample;
    for y in 0..sample {
        let row = base_y + y;
        if row >= component.plane_height {
            break;
        }
        for x in 0..sample {
            let column = base_x + x;
            if column >= component.plane_width {
                break;
            }
            let value = block[y * sample + x];
            component.plane[row * component.plane_width + column] = value;
        }
    }
}

pub(crate) fn store_block(
    component: &mut FrameComponent,
    block_col: usize,
    block_row: usize,
    block: &[u8; BLOCK_LEN],
) {
    let base_x = block_col * 8;
    let base_y = block_row * 8;
    for y in 0..8 {
        let row = base_y + y;
        if row >= component.plane_height {
            break;
        }
        let row_start = row * component.plane_width + base_x;
        let row_slice = &mut component.plane[row_start..row_start + 8];
        row_slice.copy_from_slice(&block[y * 8..y * 8 + 8]);
    }
}

/// Position of a full-resolution sample inside one subsampled component sample.
fn sub_position(coordinate: usize, sample: usize, max: usize) -> (usize, usize) {
    if sample == 0 || max == 0 {
        return (0, 0);
    }
    let scaled = coordinate.saturating_mul(sample);
    (scaled / max, scaled % max)
}

/// Upsamples a component plane at luma coordinate `(x, y)`.
///
/// ITU-T T.81 4:2:0/4:2:2 streams carry fewer chroma samples; libjpeg's "fancy"
/// upsampling weights neighbouring samples 3:1, removing the visible 16x16
/// staircases of nearest-neighbour replication (#2366). 4:4:4 is unchanged.
fn fancy_sample(plane: &FrameComponent, x: u32, y: u32, max_h: usize, max_v: usize) -> u8 {
    let (column, fractional_x) = sub_position(x as usize, plane.h as usize, max_h);
    let (row, fractional_y) = sub_position(y as usize, plane.v as usize, max_v);
    let at = |col: usize, line: usize| -> f32 {
        let col = col.min(plane.plane_width.saturating_sub(1));
        let line = line.min(plane.plane_height.saturating_sub(1));
        f32::from(plane.plane[line * plane.plane_width + col])
    };
    let horizontal = |line: usize| -> f32 {
        let left = at(column, line);
        if fractional_x == 0 {
            left
        } else {
            let right = at(column + 1, line);
            let weight = if max_h == 2 {
                0.25
            } else {
                fractional_x as f32 / max_h.max(1) as f32
            };
            left * (1.0 - weight) + right * weight
        }
    };
    if fractional_y == 0 {
        return horizontal(row).round().clamp(0.0, 255.0) as u8;
    }
    let top = horizontal(row);
    let bottom = horizontal(row + 1);
    let weight = if max_v == 2 {
        0.25
    } else {
        fractional_y as f32 / max_v.max(1) as f32
    };
    (top * (1.0 - weight) + bottom * weight)
        .round()
        .clamp(0.0, 255.0) as u8
}

#[inline(always)]
fn ycbcr_to_rgba(y: u8, cb: u8, cr: u8) -> [u8; 4] {
    let yy = (i32::from(y) << 16) + 32_768;
    let cc_b = i32::from(cb) - 128;
    let cc_r = i32::from(cr) - 128;
    let r = ((yy + 91_881 * cc_r) >> 16).clamp(0, 255) as u8;
    let g = ((yy - 22_553 * cc_b - 46_802 * cc_r) >> 16).clamp(0, 255) as u8;
    let b = ((yy + 116_130 * cc_b) >> 16).clamp(0, 255) as u8;
    [r, g, b, 255]
}

fn render_gray_444(y_plane: &FrameComponent, width: u32, height: u32, data: &mut [u8]) {
    let w = width as usize;
    for y in 0..height as usize {
        let src_row = y.min(y_plane.plane_height.saturating_sub(1)) * y_plane.plane_width;
        let dst_row = y * w * 4;
        for (x, &yy) in y_plane.plane[src_row..src_row + w].iter().enumerate() {
            let off = dst_row + x * 4;
            data[off..off + 4].copy_from_slice(&[yy, yy, yy, 255]);
        }
    }
}

fn render_ycbcr_444(
    y_plane: &FrameComponent,
    cb: &FrameComponent,
    cr: &FrameComponent,
    width: u32,
    height: u32,
    data: &mut [u8],
) {
    let w = width as usize;
    for y in 0..height as usize {
        let yr = y.min(y_plane.plane_height.saturating_sub(1)) * y_plane.plane_width;
        let cbr = y.min(cb.plane_height.saturating_sub(1)) * cb.plane_width;
        let crr = y.min(cr.plane_height.saturating_sub(1)) * cr.plane_width;
        let y_row = &y_plane.plane[yr..yr + w];
        let cb_row = &cb.plane[cbr..cbr + w];
        let cr_row = &cr.plane[crr..crr + w];
        let dst_row = &mut data[y * w * 4..(y + 1) * w * 4];
        for (dst, ((&yy, &cbb), &crr)) in dst_row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(y_row.iter().zip(cb_row.iter()).zip(cr_row.iter()))
        {
            *dst = ycbcr_to_rgba(yy, cbb, crr);
        }
    }
}

fn render_ycbcr_420(
    y_plane: &FrameComponent,
    cb: &FrameComponent,
    cr: &FrameComponent,
    width: u32,
    height: u32,
    data: &mut [u8],
) {
    let w = width as usize;
    let cb_w_last = cb.plane_width.saturating_sub(1);
    let cr_w_last = cr.plane_width.saturating_sub(1);
    let cb_h_last = cb.plane_height.saturating_sub(1);
    let cr_h_last = cr.plane_height.saturating_sub(1);
    for y in 0..height as usize {
        let yr = y.min(y_plane.plane_height.saturating_sub(1)) * y_plane.plane_width;
        let y_row = &y_plane.plane[yr..yr + w];
        let cy0 = (y >> 1).min(cb_h_last);
        let cy1 = (cy0 + 1).min(cb_h_last);
        let ry0 = (y >> 1).min(cr_h_last);
        let ry1 = (ry0 + 1).min(cr_h_last);
        let cb0 = &cb.plane[cy0 * cb.plane_width..];
        let cb1 = &cb.plane[cy1 * cb.plane_width..];
        let cr0 = &cr.plane[ry0 * cr.plane_width..];
        let cr1 = &cr.plane[ry1 * cr.plane_width..];
        let dst_row = &mut data[y * w * 4..(y + 1) * w * 4];
        let odd_y = (y & 1) != 0;
        let mut x = 0usize;
        while x < w {
            let cx = x >> 1;
            let cbx = cx.min(cb_w_last);
            let crx = cx.min(cr_w_last);
            let cbx1 = (cx + 1).min(cb_w_last);
            let crx1 = (cx + 1).min(cr_w_last);
            let (cb_e, cb_o, cr_e, cr_o) = if !odd_y {
                let b0 = cb0[cbx];
                let b1 = cb0[cbx1];
                let r0 = cr0[crx];
                let r1 = cr0[crx1];
                (
                    b0,
                    ((3 * u16::from(b0) + u16::from(b1) + 2) >> 2) as u8,
                    r0,
                    ((3 * u16::from(r0) + u16::from(r1) + 2) >> 2) as u8,
                )
            } else {
                let b00 = u16::from(cb0[cbx]);
                let b01 = u16::from(cb0[cbx1]);
                let b10 = u16::from(cb1[cbx]);
                let b11 = u16::from(cb1[cbx1]);
                let r00 = u16::from(cr0[crx]);
                let r01 = u16::from(cr0[crx1]);
                let r10 = u16::from(cr1[crx]);
                let r11 = u16::from(cr1[crx1]);
                (
                    ((3 * b00 + b10 + 2) >> 2) as u8,
                    ((9 * b00 + 3 * b01 + 3 * b10 + b11 + 8) >> 4) as u8,
                    ((3 * r00 + r10 + 2) >> 2) as u8,
                    ((9 * r00 + 3 * r01 + 3 * r10 + r11 + 8) >> 4) as u8,
                )
            };
            dst_row[x * 4..x * 4 + 4].copy_from_slice(&ycbcr_to_rgba(y_row[x], cb_e, cr_e));
            if x + 1 < w {
                dst_row[(x + 1) * 4..(x + 1) * 4 + 4].copy_from_slice(&ycbcr_to_rgba(
                    y_row[x + 1],
                    cb_o,
                    cr_o,
                ));
            }
            x += 2;
        }
    }
}

/// Converts component planes to RGB(A) with fancy chroma upsampling.
pub(crate) fn render_components(
    width: u32,
    height: u32,
    components: &[FrameComponent],
    max_h: usize,
    max_v: usize,
    adobe_transform: Option<u8>,
) -> Result<RgbaImage, ImageError> {
    let mut data = vec![0u8; (width as usize) * (height as usize) * 4];
    let count = components.len();
    let (y_plane, cb_plane, cr_plane) = match count {
        1 => (&components[0], None, None),
        3 => (&components[0], Some(&components[1]), Some(&components[2])),
        4 => {
            return Err(ImageError::UnsupportedFeature {
                feature: "CMYK/YCCK JPEG (4 components) is not supported",
            });
        }
        _ => {
            return Err(ImageError::InvalidData {
                reason: "unsupported JPEG component count",
            });
        }
    };
    let srgb_direct = adobe_transform == Some(0) && count == 3;
    let w = width as usize;
    match (cb_plane, cr_plane) {
        (None, None) if y_plane.plane_width >= w && y_plane.plane_height > 0 => {
            render_gray_444(y_plane, width, height, &mut data);
            return RgbaImage::new(width, height, data);
        }
        (Some(cb), Some(cr))
            if !srgb_direct
                && y_plane.h as usize == max_h
                && y_plane.v as usize == max_v
                && cb.h as usize == max_h
                && cb.v as usize == max_v
                && cr.h as usize == max_h
                && cr.v as usize == max_v
                && y_plane.plane_width >= w
                && cb.plane_width >= w
                && cr.plane_width >= w
                && y_plane.plane_height > 0
                && cb.plane_height > 0
                && cr.plane_height > 0 =>
        {
            render_ycbcr_444(y_plane, cb, cr, width, height, &mut data);
            return RgbaImage::new(width, height, data);
        }
        (Some(cb), Some(cr))
            if !srgb_direct
                && max_h == 2
                && max_v == 2
                && y_plane.h == 2
                && y_plane.v == 2
                && cb.h == 1
                && cb.v == 1
                && cr.h == 1
                && cr.v == 1
                && y_plane.plane_width >= w
                && y_plane.plane_height > 0
                && cb.plane_width > 0
                && cb.plane_height > 0
                && cr.plane_width > 0
                && cr.plane_height > 0 =>
        {
            render_ycbcr_420(y_plane, cb, cr, width, height, &mut data);
            return RgbaImage::new(width, height, data);
        }
        _ => {}
    }
    let sample = |plane: &FrameComponent, x: u32, y: u32| -> u8 {
        let sx = (x as usize * plane.h as usize / max_h).min(plane.plane_width.saturating_sub(1));
        let sy = (y as usize * plane.v as usize / max_v).min(plane.plane_height.saturating_sub(1));
        plane.plane[sy * plane.plane_width + sx]
    };
    for y in 0..height {
        for x in 0..width {
            let r;
            let g;
            let b;
            if let (Some(cb), Some(cr)) = (cb_plane, cr_plane) {
                let yy = f32::from(sample(y_plane, x, y));
                let cc_b = f32::from(fancy_sample(cb, x, y, max_h, max_v)) - 128.0;
                let cc_r = f32::from(fancy_sample(cr, x, y, max_h, max_v)) - 128.0;
                if srgb_direct {
                    r = sample(y_plane, x, y);
                    g = fancy_sample(cb, x, y, max_h, max_v);
                    b = fancy_sample(cr, x, y, max_h, max_v);
                } else {
                    r = (yy + 1.402 * cc_r).round().clamp(0.0, 255.0) as u8;
                    g = (yy - 0.344_136 * cc_b - 0.714_136 * cc_r)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    b = (yy + 1.772 * cc_b).round().clamp(0.0, 255.0) as u8;
                }
            } else {
                let yy = sample(y_plane, x, y);
                r = yy;
                g = yy;
                b = yy;
            }
            let offset = (y as usize * width as usize + x as usize) * 4;
            data[offset] = r;
            data[offset + 1] = g;
            data[offset + 2] = b;
            data[offset + 3] = 255;
        }
    }
    RgbaImage::new(width, height, data)
}

// ---------------------------------------------------------------------------
// Progressive JPEG (SOF2) coefficient accumulation and rendering
// ---------------------------------------------------------------------------

/// Allocates the per-component coefficient buffers used by progressive scans.
pub(crate) fn ensure_progressive_storage(frame: &mut JpegFrame) {
    for component in &mut frame.components {
        if component.coeffs.is_none() {
            let blocks = component.blocks_x.saturating_mul(component.blocks_y);
            component.coeffs = Some(vec![[0i32; BLOCK_LEN]; blocks]);
        }
    }
}
