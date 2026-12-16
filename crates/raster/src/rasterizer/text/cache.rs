//! Per-pass text cache, glyph masks and text drawing.

#[allow(unused_imports)]
use super::*;

impl GlyphMaskEntry {
    pub(crate) fn new(mask: GlyphMask) -> Self {
        let mut x0 = mask.width;
        let mut y0 = mask.height;
        let mut x1 = 0u32;
        let mut y1 = 0u32;
        for row in 0..mask.height {
            let start = row as usize * mask.width as usize;
            for column in 0..mask.width {
                if mask.data[start + column as usize] != 0 {
                    x0 = x0.min(column);
                    x1 = x1.max(column + 1);
                    y0 = y0.min(row);
                    y1 = y1.max(row + 1);
                }
            }
        }
        Self {
            mask,
            x0,
            y0,
            x1,
            y1,
        }
    }

    pub(crate) fn is_blank(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
}

/// One step of the dual-stream fingerprint used for the shaped-run and face
/// caches: two independent 64-bit mixes over the same value stream.
fn fingerprint_mix(first: &mut u64, second: &mut u64, value: u64) {
    *first = (*first ^ value)
        .rotate_left(27)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    *second = (*second ^ value.wrapping_add(0x1656_67b1_9e37_79f9))
        .rotate_left(31)
        .wrapping_mul(0x94d0_49bb_1331_11eb);
}

fn fingerprint_text(first: &mut u64, second: &mut u64, value: &str) {
    let bytes = value.as_bytes();
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        fingerprint_mix(first, second, u64::from_le_bytes(*chunk));
    }
    if !remainder.is_empty() {
        let mut tail = [0u8; 8];
        tail[..remainder.len()].copy_from_slice(remainder);
        fingerprint_mix(
            first,
            second,
            u64::from_le_bytes(tail) ^ ((remainder.len() as u64) << 56),
        );
    }
    fingerprint_mix(first, second, 0xff);
}

/// Fingerprint of one shaped run's inputs (see [`ShapeKey`]).
fn shape_fingerprint(
    text: &str,
    family: &str,
    weight: u16,
    italic: bool,
    size_bits: u32,
) -> ShapeKey {
    let mut first = 0xcbf2_9ce4_8422_2325u64;
    let mut second = 0x8422_2325_cbf2_9ce4u64;
    fingerprint_text(&mut first, &mut second, text);
    fingerprint_text(&mut first, &mut second, family);
    fingerprint_mix(
        &mut first,
        &mut second,
        u64::from(weight) | (u64::from(italic) << 32) | (u64::from(size_bits) << 33),
    );
    (first as u128) << 64 | second as u128
}

/// Fingerprint of one shaped face reference (database face key + postscript
/// name); the two fields are length-separated by the mix terminators.
fn face_fingerprint(info: &megi_fonts::FontRefInfo) -> u128 {
    let mut first = 0xcbf2_9ce4_8422_2325u64;
    let mut second = 0x8422_2325_cbf2_9ce4u64;
    fingerprint_text(
        &mut first,
        &mut second,
        info.face_key.as_deref().unwrap_or(""),
    );
    fingerprint_text(&mut first, &mut second, &info.post_script_name);
    (first as u128) << 64 | second as u128
}

impl TextCache {
    /// Resolves (and caches) the face of a shaped-run font reference.
    pub(crate) fn face_index(
        &mut self,
        database: &FontDatabase,
        info: &megi_fonts::FontRefInfo,
    ) -> Option<u32> {
        // `post_script_name` alone is not unique: the Latin, Latin-ext and
        // Cyrillic subsets of one web font all report the same name while
        // ordering their glyphs differently, so caching by name handed a run
        // shaped from one subset the masks of another (CSS Fonts 4 §4.5). The
        // database face key disambiguates them.
        let key = face_fingerprint(info);
        if let Some(&index) = self.face_ids.get(&key) {
            return (index != u32::MAX).then_some(index);
        }
        // Bound both maps (issue #656). Face indices are pre-resolved per run
        // and reused for every glyph, so the face list must never be cleared
        // mid-pass; instead new faces are refused once the cap is reached and
        // the failure is cached so the font database is not re-queried.
        if self.face_ids.len() >= MAX_FACES {
            return None;
        }
        if self.faces.len() >= MAX_FACES {
            self.face_ids.insert(key, u32::MAX);
            return None;
        }
        let resolved = match database.font_by_ref_or_system(info) {
            Ok(font) => {
                let index = self.faces.len() as u32;
                self.faces.push(font);
                let mask_id = lock_mask_cache(self.masks).intern_face(&self.faces[index as usize]);
                self.face_mask_ids.push(mask_id);
                index
            }
            Err(_) => u32::MAX,
        };
        self.face_ids.insert(key, resolved);
        (resolved != u32::MAX).then_some(resolved)
    }

    /// Returns the cached shaped run, shaping it on first use.
    pub(crate) fn shape(
        &mut self,
        database: &FontDatabase,
        text: &str,
        font_family: &str,
        font_weight: u16,
        font_italic: bool,
        font_size: f32,
    ) -> Option<Arc<ShapedRun>> {
        let key = shape_fingerprint(
            text,
            font_family,
            font_weight,
            font_italic,
            font_size.to_bits(),
        );
        if let Some(run) = self.shaped.get(&key) {
            self.stats.shaped_run_hits += 1;
            return Some(Arc::clone(run));
        }

        if self.families.len() >= MAX_FAMILY_LISTS {
            // Family lists are cheap to re-parse; drop the cache instead of
            // letting distinct family strings grow without bound (#656).
            self.families.clear();
        }
        // Borrow the parsed family list in place: the previous entry-API
        // shape allocated the key string on every call and cloned the whole
        // family list on every miss.
        let families = if let Some(existing) = self.families.get_mut(font_family) {
            existing
        } else {
            let mut parsed = megi_fonts::db::parse_font_families(font_family);
            // CSS Fonts §5.2: an unavailable explicit family falls back to the
            // UA default face instead of the 8x8 bitmap stub (#1976). Blink's
            // default is "Times New Roman"; an authored generic still wins.
            megi_fonts::db::ensure_chrome_default_fallback(&mut parsed);
            megi_fonts::db::ensure_generic_fallback(&mut parsed);
            self.families.insert(font_family.to_string(), parsed);
            self.families
                .get_mut(font_family)
                .expect("family list just inserted")
        };
        let family_refs: Vec<&str> = families.iter().map(String::as_str).collect();
        let style = if font_italic {
            FontsFontStyle::Italic
        } else {
            FontsFontStyle::Normal
        };
        let run = database
            .shape(&family_refs, font_weight, style, font_size, text)
            .ok()?;
        let run = Arc::new(run);
        self.stats.shaped_runs += 1;
        if self.shaped.len() >= MAX_SHAPED_RUNS {
            // Returned runs are `Arc`s, so clearing only drops the cache hits
            // for already-rendered text (issue #656).
            self.shaped.clear();
        }
        self.shaped.insert(key, Arc::clone(&run));
        Some(run)
    }

    /// Mask-cache key for one glyph, or `None` when the face bypasses the
    /// shared cache (the face interner is full).
    fn mask_key(
        &self,
        face_index: u32,
        glyph_id: u16,
        size_bits: u32,
        x_bucket: u8,
    ) -> Option<MaskKey> {
        self.face_mask_ids
            .get(face_index as usize)
            .copied()
            .flatten()
            .map(|face| MaskKey {
                face,
                glyph_id,
                size_bits,
                x_bucket,
            })
    }

    /// Returns the cached glyph mask, rasterizing it on first use.
    ///
    /// The mask lives in the process-wide [`MaskCache`], so a mask rasterized
    /// by an earlier pass (e.g. the previous animation frame) is reused; the
    /// byte budget bounds memory and evicts least-recently-used masks instead
    /// of clearing the whole map (issue #656). This returns the unshifted
    /// (bucket 0) mask; [`Self::subpixel_mask`] rasterizes the fractionally
    /// shifted variants for fractional origins.
    pub(crate) fn mask(
        &mut self,
        face_index: u32,
        glyph_id: u16,
        size_bits: u32,
        font_size: f32,
    ) -> Option<Arc<GlyphMaskEntry>> {
        let key = self.mask_key(face_index, glyph_id, size_bits, 0);
        if let Some(key) = &key {
            let cached = lock_mask_cache(self.masks).get(key);
            if let Some(entry) = cached {
                self.stats.glyph_mask_hits += 1;
                return Some(entry);
            }
        }
        let font = self.faces.get(face_index as usize)?;
        let mask = font.rasterize_glyph(font_size, u32::from(glyph_id)).ok()?;
        let entry = Arc::new(GlyphMaskEntry::new(mask));
        if entry.is_blank() {
            self.stats.blank_glyph_masks += 1;
        } else {
            self.stats.glyph_masks_rasterized += 1;
        }
        if let Some(key) = key {
            lock_mask_cache(self.masks).insert(key, Arc::clone(&entry));
        }
        Some(entry)
    }

    /// Returns the mask for the glyph origin's horizontal subpixel bucket,
    /// rasterizing the outline at the true fractional offset on first use.
    ///
    /// `bucket` is the nearest horizontal subpixel bucket of the glyph origin
    /// ([`subpixel_origin`]); bucket 0 returns `base` unchanged. Bucketed
    /// masks are rasterized at the fractional offset (see
    /// `Font::rasterize_glyph_frac`) rather than derived by linearly
    /// resampling the integer mask, which smeared stems across two pixels;
    /// the resampled derivation remains as a fallback if the face cannot
    /// rasterize the shifted outline.
    pub(crate) fn subpixel_mask(
        &mut self,
        face_index: u32,
        glyph_id: u16,
        size_bits: u32,
        font_size: f32,
        bucket: u8,
        base: &Arc<GlyphMaskEntry>,
    ) -> Arc<GlyphMaskEntry> {
        if bucket == 0 {
            return Arc::clone(base);
        }
        let key = self.mask_key(face_index, glyph_id, size_bits, bucket);
        if let Some(key) = &key
            && let Some(entry) = lock_mask_cache(self.masks).get(key)
        {
            self.stats.glyph_mask_hits += 1;
            return entry;
        }
        let frac = f32::from(bucket) / f32::from(SUBPIXEL_X_BUCKETS);
        let shifted = self
            .faces
            .get(face_index as usize)
            .and_then(|font| {
                font.rasterize_glyph_frac(font_size, u32::from(glyph_id), frac)
                    .ok()
            })
            .map(|mask| Arc::new(GlyphMaskEntry::new(mask)))
            .unwrap_or_else(|| Arc::new(GlyphMaskEntry::new(shift_mask_x(&base.mask, bucket))));
        if let Some(key) = key {
            lock_mask_cache(self.masks).insert(key, Arc::clone(&shifted));
        }
        shifted
    }
}

/// Resamples `mask` horizontally by `bucket / SUBPIXEL_X_BUCKETS` of a pixel to
/// the right, interpolating linearly between neighbouring coverage columns.
///
/// Bucket 0 is the identity. A shifted mask is one column wider than `mask`
/// (the last column spills into it). The vertical placement fields are kept;
/// `left` and `advance` still describe the unshifted mask and are copied
/// unchanged because callers position the result at the bucketed pixel origin.
pub(crate) fn shift_mask_x(mask: &GlyphMask, bucket: u8) -> GlyphMask {
    debug_assert!(
        bucket < SUBPIXEL_X_BUCKETS,
        "subpixel bucket {bucket} out of range"
    );
    let weight = u32::from(bucket.min(SUBPIXEL_X_BUCKETS - 1));
    if weight == 0 || mask.width == 0 || mask.height == 0 {
        return mask.clone();
    }
    let scale = u32::from(SUBPIXEL_X_BUCKETS);
    let inverse = scale - weight;
    let width = mask.width + 1;
    let mut data = vec![0u8; width as usize * mask.height as usize];
    for (source, destination) in mask
        .data
        .chunks_exact(mask.width as usize)
        .zip(data.chunks_exact_mut(width as usize))
    {
        let mut previous = 0u32;
        for (x, &coverage) in source.iter().enumerate() {
            let coverage = u32::from(coverage);
            // Rounded weighted average: (1 - t) * source[x] + t * source[x - 1].
            destination[x] = ((coverage * inverse + previous * weight + scale / 2) / scale) as u8;
            previous = coverage;
        }
        destination[source.len()] = ((previous * weight + scale / 2) / scale) as u8;
    }
    GlyphMask {
        width,
        data,
        ..mask.clone()
    }
}

/// Per-character alpha lookup table for a text color: `lut[coverage]` is the
/// effective source alpha of a mask texel with that coverage.
pub(crate) fn alpha_lut(color_alpha: u8) -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (coverage, slot) in lut.iter_mut().enumerate() {
        *slot = ((u32::from(color_alpha) * coverage as u32 + 127) / 255) as u8;
    }
    lut
}

/// Upper bound for a rasterized glyph size, mirroring the painter's ceiling (#672).
pub(crate) const MAX_RASTERIZED_FONT_SIZE: f32 = 1024.0;

/// Returns the process-wide bundled [`FontDatabase`] (DejaVu Sans regular and
/// bold), loading and parsing the bundled faces only once.
///
/// The Phase 4 pipeline must not depend on host-installed fonts, so the
/// database is deterministic; caching it also removes the font-file parsing
/// from every rasterization pass in the benchmark loop.
pub fn bundled_font_database() -> &'static FontDatabase {
    static DATABASE: OnceLock<FontDatabase> = OnceLock::new();
    DATABASE.get_or_init(|| match FontDatabase::load_bundled() {
        Ok(database) => database,
        Err(error) => {
            // A broken bundle used to render all text blank with no diagnostic (#1461).
            eprintln!("megi: bundled fonts failed to load: {error}; text may be blank");
            FontDatabase::default()
        }
    })
}

/// Compact built-in 8x8 font bitmaps for common characters (fallback to filled box).
pub(crate) fn get_glyph_bitmap(ch: char) -> [u8; 8] {
    match ch {
        'A' | 'a' => [
            0b00111100, 0b01100110, 0b01100110, 0b01111110, 0b01100110, 0b01100110, 0b01100110,
            0b00000000,
        ],
        'B' | 'b' => [
            0b01111100, 0b01100110, 0b01100110, 0b01111100, 0b01100110, 0b01100110, 0b01111100,
            0b00000000,
        ],
        'C' | 'c' => [
            0b00111100, 0b01100110, 0b01100000, 0b01100000, 0b01100000, 0b01100110, 0b00111100,
            0b00000000,
        ],
        'D' | 'd' => [
            0b01111000, 0b01100100, 0b01100110, 0b01100110, 0b01100110, 0b01100100, 0b01111000,
            0b00000000,
        ],
        'E' | 'e' => [
            0b01111110, 0b01100000, 0b01100000, 0b01111100, 0b01100000, 0b01100000, 0b01111110,
            0b00000000,
        ],
        'H' | 'h' => [
            0b01100110, 0b01100110, 0b01100110, 0b01111110, 0b01100110, 0b01100110, 0b01100110,
            0b00000000,
        ],
        'L' | 'l' => [
            0b01100000, 0b01100000, 0b01100000, 0b01100000, 0b01100000, 0b01100000, 0b01111110,
            0b00000000,
        ],
        'M' | 'm' => [
            0b01100011, 0b01110111, 0b01111111, 0b01101011, 0b01100011, 0b01100011, 0b01100011,
            0b00000000,
        ],
        'O' | 'o' | '0' => [
            0b00111100, 0b01100110, 0b01100110, 0b01100110, 0b01100110, 0b01100110, 0b00111100,
            0b00000000,
        ],
        'T' | 't' => [
            0b01111110, 0b00011000, 0b00011000, 0b00011000, 0b00011000, 0b00011000, 0b00011000,
            0b00000000,
        ],
        '-' => [
            0b00000000, 0b00000000, 0b00000000, 0b01111110, 0b00000000, 0b00000000, 0b00000000,
            0b00000000,
        ],
        '.' => [
            0b00000000, 0b00000000, 0b00000000, 0b00000000, 0b00000000, 0b00110000, 0b00110000,
            0b00000000,
        ],
        // Default solid glyph outline
        _ => [
            0b01111110, 0b01000010, 0b01011010, 0b01011010, 0b01011010, 0b01000010, 0b01111110,
            0b00000000,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(data: Vec<u8>) -> GlyphMask {
        GlyphMask {
            width: data.len() as u32,
            height: 1,
            data,
            ..GlyphMask::default()
        }
    }

    #[test]
    fn bucket_zero_is_the_unshifted_fast_path() {
        let mask = row(vec![10, 200]);
        let shifted = shift_mask_x(&mask, 0);
        assert_eq!(shifted.width, mask.width);
        assert_eq!(shifted.data, mask.data);
    }

    #[test]
    fn a_half_pixel_bucket_splits_coverage_across_neighbouring_columns() {
        let mask = row(vec![255, 0]);
        let shifted = shift_mask_x(&mask, 2);
        assert_eq!(shifted.width, 3, "the spill needs one extra column");
        assert_eq!(shifted.data, vec![128, 128, 0]);
    }

    #[test]
    fn a_quarter_pixel_bucket_keeps_three_quarters_of_the_coverage() {
        let mask = row(vec![255, 0]);
        let shifted = shift_mask_x(&mask, 1);
        assert_eq!(shifted.data, vec![191, 64, 0]);
    }
}
