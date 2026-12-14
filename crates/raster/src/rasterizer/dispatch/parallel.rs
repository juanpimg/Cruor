//! Multi-threaded horizontal band rasterization (M8).
//!
//! Splits safe display lists into horizontal viewport bands rendered concurrently
//! with per-band `TextCache` and assembled in top-to-bottom row order, yielding
//! byte-identical RGBA buffers to [`rasterize_display_list`]. Each band paints a
//! few rows past its kept range ([`BAND_OVERLAP`]) so kept rows are interior to
//! the band pixmap: fill/image coverage computed exactly at a pixmap edge can
//! differ by a row of antialiasing from the sequential full-frame result (measured
//! on rust/nodejs_about at band boundaries). Display lists containing cross-band
//! spatial effects (blur shadows, backdrop-filter, rounded or luminance masks)
//! fall back cleanly to sequential item order while running multi-channel box
//! blurs concurrently.

use super::*;

/// Upper bound on worker threads spawned for one rasterization pass.
pub const DEFAULT_MAX_PARALLEL_WORKERS: usize = 8;

/// Minimum viewport height (pixels) for multi-band rasterization.
const MIN_PARALLEL_HEIGHT: u32 = 64;

/// Minimum rows allocated per worker band so spawn overhead never dominates.
const MIN_BAND_ROWS: u32 = 32;

/// Minimum display-list length before splitting across bands.
const MIN_PARALLEL_ITEMS: usize = 32;

/// Rows painted past each kept band edge (and cropped at assembly) so kept
/// rows never sit on a band pixmap edge, where coverage can differ from the
/// sequential full-frame rasterization. Two rows cover 1 px antialiasing
/// ramps plus bilinear image taps; blur-class effects are excluded by
/// [`is_band_safe`] and still fall back to the sequential path.
const BAND_OVERLAP: u32 = 2;

/// Returns the default worker count clamped to `1..=DEFAULT_MAX_PARALLEL_WORKERS`.
pub fn default_parallel_threads() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .clamp(1, DEFAULT_MAX_PARALLEL_WORKERS)
}

/// Returns `true` when every primitive in `items` can be evaluated independently
/// inside horizontal bands clipped to `[y0, y1)` with exact row equivalence.
pub(crate) fn is_band_safe(items: &[DisplayItem]) -> bool {
    for item in items {
        match item {
            DisplayItem::BackdropFilter { .. }
            | DisplayItem::PushRoundedGroup { .. }
            | DisplayItem::PopRoundedGroup
            | DisplayItem::PushTextMaskGroup { .. }
            | DisplayItem::PopTextMaskGroup
            | DisplayItem::PushMaskGroup { .. }
            | DisplayItem::PopMaskGroup => return false,
            DisplayItem::BoxShadow { shadow, .. } if shadow.blur > 0.0 => return false,
            DisplayItem::TextShadow { blur, .. } if *blur > 0.0 => return false,
            DisplayItem::EffectGroup { filters, items, .. } => {
                if !filters.iter().all(is_color_filter) || !is_band_safe(items) {
                    return false;
                }
            }
            DisplayItem::OpacityGroup { items, .. } if !is_band_safe(items) => return false,
            _ => {}
        }
    }
    true
}

/// Executes `dl` into a [`Pixmap`] across up to `threads` worker threads using
/// the default [`RenderConfig`] and bundled font database.
pub fn rasterize_display_list_parallel(
    dl: &DisplayList,
    width: u32,
    height: u32,
    threads: usize,
) -> Pixmap {
    rasterize_display_list_with_font_database_parallel(
        dl,
        width,
        height,
        RenderConfig::default(),
        bundled_font_database(),
        threads,
    )
    .0
}

/// Executes `dl` into a [`Pixmap`] across up to `threads` worker threads with an
/// explicit [`RenderConfig`] and [`FontDatabase`], returning aggregated text stats.
pub fn rasterize_display_list_with_font_database_parallel(
    dl: &DisplayList,
    width: u32,
    height: u32,
    config: RenderConfig,
    font_database: &FontDatabase,
    threads: usize,
) -> (Pixmap, RasterStats) {
    // One pass for the whole frame: every band shares the process-wide mask
    // cache, so the idle counter must advance once, not once per band.
    begin_mask_cache_pass();
    let workers = threads.clamp(1, DEFAULT_MAX_PARALLEL_WORKERS);
    let max_bands = (height / MIN_BAND_ROWS) as usize;
    let bands = workers.min(max_bands);

    if workers <= 1
        || height < MIN_PARALLEL_HEIGHT
        || width == 0
        || bands < 2
        || dl.items.len() < MIN_PARALLEL_ITEMS
        || pixel_count(width, height).is_none()
        || !is_band_safe(&dl.items)
    {
        return with_parallel_blur(workers, || {
            rasterize_display_list_with_font_database_and_stats(
                dl,
                width,
                height,
                config,
                font_database,
            )
        });
    }

    let bg = if config.transparent {
        Color::TRANSPARENT
    } else {
        config.background
    };
    let rows_per_band = height.div_ceil(bands as u32);
    let mut ranges: Vec<(u32, u32)> = Vec::with_capacity(bands);
    let mut y = 0u32;
    while y < height {
        let y1 = y.saturating_add(rows_per_band).min(height);
        ranges.push((y, y1));
        y = y1;
    }

    let worker_results: Vec<(Vec<Color>, RasterStats)> = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(ranges.len());
        for &(y0, y1) in &ranges {
            // Paint BAND_OVERLAP rows past the kept range on both sides so
            // kept rows are interior to this band's pixmap (see the module
            // doc); the overlap rows are cropped during assembly below.
            let paint_y0 = y0.saturating_sub(BAND_OVERLAP);
            let paint_y1 = y1.saturating_add(BAND_OVERLAP).min(height);
            handles.push(scope.spawn(move || {
                let band_height = paint_y1 - paint_y0;
                let mut band = Pixmap::new_with_background(width, band_height, bg);
                let mut cache = TextCache::default();
                let mut budget = PaintBudget {
                    depth: 0,
                    pixels: 0,
                    flatten: false,
                    flatten_depth: 0,
                };
                paint_items(
                    &mut band,
                    &dl.items,
                    &mut cache,
                    font_database,
                    0.0,
                    -(paint_y0 as f32),
                    NodeTables::new(dl),
                    &mut budget,
                );
                (band.pixels, cache.stats)
            }));
        }
        handles
            .into_iter()
            .map(|h| h.join().expect("raster band worker panicked"))
            .collect()
    });

    let total_pixels = (width as usize).saturating_mul(height as usize);
    let mut pixels = Vec::with_capacity(total_pixels);
    let mut stats = RasterStats::default();
    for ((band_pixels, band_stats), &(y0, y1)) in worker_results.into_iter().zip(&ranges) {
        // Crop the overlap rows painted past this band's kept range.
        let paint_y0 = y0.saturating_sub(BAND_OVERLAP);
        let row_start = ((y0 - paint_y0) * width) as usize;
        let row_end = row_start + ((y1 - y0) * width) as usize;
        pixels.extend_from_slice(&band_pixels[row_start..row_end]);
        stats.text_items += band_stats.text_items;
        stats.shaped_runs += band_stats.shaped_runs;
        stats.shaped_run_hits += band_stats.shaped_run_hits;
        stats.glyph_masks_rasterized += band_stats.glyph_masks_rasterized;
        stats.glyph_mask_hits += band_stats.glyph_mask_hits;
        stats.blank_glyph_masks += band_stats.blank_glyph_masks;
        stats.glyphs_drawn += band_stats.glyphs_drawn;
    }

    let pixmap = Pixmap {
        width,
        height,
        pixels,
        clip_stack: Vec::new(),
        transform_stack: Vec::new(),
    };
    (pixmap, stats)
}
