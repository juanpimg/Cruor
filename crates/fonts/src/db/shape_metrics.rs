//! Per-face glyph-metric memoization helpers (split from `shape` for the
//! per-file size cap): parse a face at most once per (font, char) key.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use super::{Font, FontDatabase, FontStyle, style_cache_key};
use fontdb::ID as FaceId;

/// Fast rotate-xor-multiply hasher for glyph cache keys (performance only:
/// map equality still verifies collisions, so bucket placement is invisible).
#[derive(Default)]
pub(crate) struct GlyphKeyHasher(u64);

impl GlyphKeyHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for GlyphKeyHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, remainder) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_le_bytes(*chunk));
        }
        if !remainder.is_empty() {
            let mut tail = [0u8; 8];
            tail[..remainder.len()].copy_from_slice(remainder);
            self.add(u64::from_le_bytes(tail));
        }
    }

    #[inline]
    fn write_u8(&mut self, value: u8) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_u32(&mut self, value: u32) {
        self.add(u64::from(value));
    }

    #[inline]
    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }
}

/// `(font bytes pointer, face index, char)` → `(glyph id, advance units)`.
///
/// `None` records that the face has no glyph for the character, so later
/// measurements skip it without parsing the face again.
pub(crate) type GlyphMetricCache =
    HashMap<(usize, u32, char), Option<(u16, u16)>, BuildHasherDefault<GlyphKeyHasher>>;

/// Cache key for a database-wide fallback lookup: the chain hash disambiguates
/// the common case, and the stored chain identity list verifies it exactly.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FallbackMetricKey {
    chain_hash: u64,
    weight: u16,
    style: u8,
    ch: char,
}

pub(crate) struct FallbackMetricEntry {
    chain: Vec<(usize, usize)>,
    metric: (u16, u16),
}

pub(crate) type FallbackMetricCache =
    HashMap<FallbackMetricKey, FallbackMetricEntry, BuildHasherDefault<GlyphKeyHasher>>;

/// Lazily resolved raw `cmap` table location for a face, keyed by
/// `(data pointer, face index)` and retaining the data `Arc` so an address
/// cannot be reused while the entry lives.
pub(crate) type FaceCmapCache = HashMap<(usize, u32), (Arc<Vec<u8>>, Option<(usize, usize)>)>;

fn ranges_cover(ranges: &[(u32, u32)], cp: u32, empty_is_all: bool) -> bool {
    if ranges.is_empty() {
        return empty_is_all;
    }
    let index = ranges.partition_point(|&(start, _)| start <= cp);
    index > 0 && cp <= ranges[index - 1].1
}

fn cmap_range(data: &[u8], index: u32) -> Option<(usize, usize)> {
    let raw = ttf_parser::RawFace::parse(data, index).ok()?;
    let bytes = raw.table(ttf_parser::Tag(u32::from_be_bytes(*b"cmap")))?;
    let start = (bytes.as_ptr() as usize).checked_sub(data.as_ptr() as usize)?;
    Some((start, bytes.len()))
}

fn raw_cmap_glyph(data: &[u8], range: Option<(usize, usize)>, ch: char) -> Option<u16> {
    let (start, len) = range?;
    let bytes = data.get(start..start.checked_add(len)?)?;
    let table = ttf_parser::cmap::Table::parse(bytes)?;
    for subtable in table.subtables {
        if subtable.is_unicode()
            && let Some(glyph) = subtable.glyph_index(ch as u32)
        {
            return Some(glyph.0);
        }
    }
    None
}

fn chain_metric_hash(chain: &[Font]) -> u64 {
    let mut hasher = GlyphKeyHasher::default();
    for font in chain {
        let (data, ranges) = font.chain_identity();
        hasher.write_usize(data);
        hasher.write_usize(ranges);
    }
    hasher.finish()
}

/// Returns the last fallback chain when the family list, weight and style match.
///
/// The comparison is allocation-free; the general fallback cache key lowercases
/// and allocates every family name, which dominated unique-word measurement.
impl FontDatabase {
    pub(super) fn last_chain_match(
        &self,
        families: &[&str],
        weight: u16,
        style: FontStyle,
    ) -> Option<Arc<Vec<Font>>> {
        let last = self
            .last_chain
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let entry = last.as_ref()?;
        if entry.weight != weight || entry.style != style || entry.families.len() != families.len()
        {
            return None;
        }
        entry
            .families
            .iter()
            .zip(families)
            .all(|(stored, incoming)| stored.eq_ignore_ascii_case(incoming))
            .then(|| Arc::clone(&entry.chain))
    }

    fn cached_face_cmap(&self, data: Arc<Vec<u8>>, index: u32) -> Option<(usize, usize)> {
        let key = (Arc::as_ptr(&data) as usize, index);
        {
            let cache = self
                .face_coverage
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some((held, range)) = cache.get(&key)
                && Arc::ptr_eq(held, &data)
            {
                return *range;
            }
        }
        let range = cmap_range(&data, index);
        let mut cache = self
            .face_coverage
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.insert(key, (data, range));
        range
    }

    fn face_cmap_glyph(&self, data: Arc<Vec<u8>>, index: u32, ch: char) -> Option<u16> {
        let range = self.cached_face_cmap(Arc::clone(&data), index);
        raw_cmap_glyph(&data, range, ch)
    }

    /// Cheap raw-cmap glyph lookup on a chain font, avoiding a full
    /// `ttf_parser::Face::parse` when the face has no glyph for `ch`.
    pub(super) fn font_cmap_glyph(&self, font: &Font, ch: char) -> Option<u16> {
        self.face_cmap_glyph(Arc::clone(&font.data), font.index, ch)
    }

    /// Finds the first scored candidate face covering `ch`, preserving the exact
    /// candidate order and `unicode-range` semantics. Cmap lookups avoid parsing
    /// every candidate face while scanning; only the winning face is built.
    pub(super) fn find_covering_candidate(
        &self,
        ch: char,
        candidates: &[(u32, FaceId)],
    ) -> Option<(Font, u16)> {
        for &(_, id) in candidates {
            let ranges = self.unicode_ranges_for_face(id);
            if !ranges_cover(&ranges, ch as u32, true) {
                continue;
            }
            let Ok(data) = self.face_data(id) else {
                continue;
            };
            let index = self.db.face(id).map_or(0, |face| face.index);
            let Some(glyph_id) = self.face_cmap_glyph(data, index, ch) else {
                continue;
            };
            let Ok(font) = self.build_font_with_ranges(id, ranges) else {
                continue;
            };
            if font.covers_codepoint(ch) && font.glyph_id(ch).is_some() {
                return Some((font, glyph_id));
            }
        }
        None
    }

    /// Database-wide fallback advance/em-size for `ch`, memoized per exact
    /// fallback chain, weight, style and codepoint. Without this, every unique
    /// string containing a script outside the chain re-scanned/parsed every face
    /// in the database for the same codepoints.
    pub(super) fn cached_fallback_metric(
        &self,
        ch: char,
        chain: &[Font],
        weight: u16,
        style: FontStyle,
        notdef: (u16, u16),
    ) -> (u16, u16) {
        let key = FallbackMetricKey {
            chain_hash: chain_metric_hash(chain),
            weight,
            style: style_cache_key(style),
            ch,
        };
        {
            let cache = self
                .fallback_glyph_cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(entry) = cache.get(&key)
                && entry.chain.len() == chain.len()
                && entry
                    .chain
                    .iter()
                    .zip(chain)
                    .all(|(&(data, ranges), font)| {
                        let (font_data, font_ranges) = font.chain_identity();
                        data == font_data && ranges == font_ranges
                    })
            {
                return entry.metric;
            }
        }
        let metric = match self.find_fallback_face_for_char(ch, chain, weight, style) {
            Some((font, gid)) => {
                let advance = fallback_advance(self, &font, ch, gid);
                (advance, font.units_per_em)
            }
            None => notdef,
        };
        let chain_ids: Vec<(usize, usize)> = chain.iter().map(Font::chain_identity).collect();
        let mut cache = self
            .fallback_glyph_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.insert(
            key,
            FallbackMetricEntry {
                chain: chain_ids,
                metric,
            },
        );
        metric
    }
}
/// Advance for a fallback-resolved glyph, mirroring the original
/// single-lock computation: trust a cached metric when present, else
/// compute the glyph-index metric, else the search-provided glyph id's
/// advance; a computed metric is inserted into the cache when absent.
/// Runs unlocked except for short peek/insert rounds.
pub(super) fn fallback_advance(db: &FontDatabase, font: &Font, ch: char, gid: u16) -> u16 {
    let key = font.glyph_cache_key(ch);
    let peeked = {
        let cache = db
            .glyph_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.get(&key).copied()
    };
    match peeked {
        Some(Some((_, advance))) => advance,
        Some(None) => font
            .ttf_face()
            .ok()
            .and_then(|face| face.glyph_hor_advance(ttf_parser::GlyphId(gid)))
            .unwrap_or(0),
        None => {
            let computed = font.ttf_face().ok().and_then(|face| {
                let g = face.glyph_index(ch)?;
                Some((g.0, face.glyph_hor_advance(g).unwrap_or(0)))
            });
            {
                let mut cache = db
                    .glyph_cache
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                cache.entry(key).or_insert(computed);
            }
            computed
                .map(|(_, advance)| advance)
                .or_else(|| {
                    font.ttf_face()
                        .ok()
                        .and_then(|face| face.glyph_hor_advance(ttf_parser::GlyphId(gid)))
                })
                .unwrap_or(0)
        }
    }
}

/// Advance and em size of the face's `.notdef` glyph.
///
/// Characters that no face covers advance by the primary face's `.notdef` box
/// (the old measurement path summed glyph id 0 for them), so this must stay
/// available without re-parsing the face on every word.
pub(super) fn cached_notdef_metric(cache: &mut GlyphMetricCache, font: &Font) -> (u16, u16) {
    // `\0` is a control character, so it never reaches the per-character lookup
    // and cannot collide with a real text glyph key.
    let key = font.glyph_cache_key('\0');
    if let Some(entry) = cache.get(&key) {
        return (entry.map_or(0, |(_, advance)| advance), font.units_per_em);
    }
    let advance = font
        .ttf_face()
        .ok()
        .and_then(|face| face.glyph_hor_advance(ttf_parser::GlyphId(0)))
        .unwrap_or(0);
    cache.insert(key, Some((0, advance)));
    (advance, font.units_per_em)
}
