//! Per-face glyph-metric memoization helpers (split from `shape` for the
//! per-file size cap): parse a face at most once per (font, char) key.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use super::{Font, FontDatabase, FontStyle, style_cache_key};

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
            .read()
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
                .read()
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
            .write()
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
            .read()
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
                    .write()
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
