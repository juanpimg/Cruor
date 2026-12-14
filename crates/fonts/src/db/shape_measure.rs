//! Unshaped text measurement (split from `shape` for the per-file size cap).

use super::shape::{ParsedFaces, ParsedGlyphs};
use super::shape_metrics::{cached_notdef_metric, fallback_advance};
use super::*;

impl FontDatabase {
    /// Fallback-aware, unshaped text width in px at `size_px`.
    ///
    /// Sums real `hmtx` advances, choosing for each character the first face in
    /// the fallback chain that has a glyph. Kerning/ligatures are **not** applied;
    /// use [`FontDatabase::shape`] for shaped width.
    pub fn measure_text(
        &self,
        families: &[&str],
        weight: u16,
        style: FontStyle,
        size_px: f32,
        text: &str,
    ) -> Result<f32, FontError> {
        Font::validate_size(size_px)?;
        // Reuse the cached chain whenever possible: its first face is the primary,
        // so resolving the family list again per word is redundant. Keep the `Arc`:
        // cloning the `Vec<Font>` copied every face's name strings on each miss.
        let chain = if let Some(chain) = self.last_chain_match(families, weight, style) {
            chain
        } else {
            let chain = match self.cached_fallback_chain(families, weight, style) {
                Some(chain) => chain,
                None => {
                    let primary = self.font(families, weight, style, Stretch::Normal)?;
                    Arc::new(self.fallback_chain(families, weight, style, primary))
                }
            };
            *self
                .last_chain
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(LastFallbackChain {
                families: families.iter().map(|family| (*family).to_owned()).collect(),
                weight,
                style,
                chain: Arc::clone(&chain),
            });
            chain
        };
        // Fast path: every character already resolved in the glyph cache
        // (the warmed-up steady state for repeated words/layout passes).
        // Mirrors the slow path's resolution order exactly — control chars
        // take the primary face's .notdef advance, otherwise the first
        // covering chain face with a cached glyph wins, a cached absent
        // verdict moves to the next face — and bails to the slow path on
        // the first cache miss or chain exhaustion (parse/fallback work).
        // Skips the per-call HashMap/HashSet/Vec allocations and repeated
        // lock rounds of the general path; the width sum keeps the same
        // per-character order and arithmetic.
        {
            let mut cache = self
                .glyph_cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut notdef: Option<(u16, u16)> = None;
            let mut width = 0.0f32;
            let mut all_cached = true;
            for ch in text.chars() {
                if ch.is_control() {
                    let metric = match notdef {
                        Some(metric) => metric,
                        None => {
                            let metric = cached_notdef_metric(&mut cache, &chain[0]);
                            notdef = Some(metric);
                            metric
                        }
                    };
                    width += metric.0 as f32 * (size_px / f32::from(metric.1.max(1)));
                    continue;
                }
                let mut resolved = None;
                for font in chain.iter() {
                    if !font.covers_codepoint(ch) {
                        continue;
                    }
                    match cache.get(&font.glyph_cache_key(ch)) {
                        Some(Some((_, advance))) => {
                            resolved = Some((*advance, font.units_per_em));
                            break;
                        }
                        Some(None) => continue,
                        None => break,
                    }
                }
                match resolved {
                    Some((advance, units_per_em)) => {
                        width += advance as f32 * (size_px / f32::from(units_per_em.max(1)));
                    }
                    None => {
                        all_cached = false;
                        break;
                    }
                }
            }
            if all_cached {
                return Ok(width);
            }
        }
        // Cache glyph id and advance per face and character: parsing the sfnt bytes
        // dominated repeated measurement of unique table-cell words (#1899).
        //
        // The cache lock is only held for peek/insert rounds: face parses
        // and fallback face scans (the expensive parts) run unlocked so
        // parallel measurers don't serialize on them. Resolution order and
        // cached values are exactly as the single-lock version: per char,
        // the first chain face covering it with a glyph wins; a cached
        // absent verdict moves to the next face; exhausted chains fall
        // back to a database-wide face search, then to .notdef.
        let mut resolved: HashMap<char, (u16, u16)> = HashMap::new();
        let mut seen: std::collections::HashSet<char> = std::collections::HashSet::new();
        // (char, next chain font index to try) still awaiting a verdict.
        let mut pending: Vec<(char, usize)> = Vec::new();
        let notdef = {
            let mut cache = self
                .glyph_cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let notdef = cached_notdef_metric(&mut cache, &chain[0]);
            for ch in text.chars() {
                if !seen.insert(ch) {
                    continue;
                }
                if ch.is_control() {
                    // Line breaks and other control characters have no visible glyph:
                    // scanning every system font for one cost seconds on real sites (#1899).
                    // Ordinary spaces keep their real advance from the face chain.
                    resolved.insert(ch, notdef);
                } else {
                    pending.push((ch, 0));
                }
            }
            notdef
        };
        // Fallback faces found for characters outside the chain. Kept only so a face
        // repeated across characters is deduplicated exactly as before; its metrics
        // are the ones the first occurrence resolved.
        let mut extras: Vec<Font> = Vec::new();
        while !pending.is_empty() {
            // Round under the lock: resolve from cache, queue parses for
            // uncached (face, char) pairs, collect exhausted chars.
            let mut to_parse: Vec<(usize, char)> = Vec::new();
            let mut fallback_chars: Vec<char> = Vec::new();
            let mut still_pending: Vec<(char, usize)> = Vec::new();
            {
                let cache = self
                    .glyph_cache
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                for &(ch, start_idx) in &pending {
                    let mut state = 0u8; // 0 = exhausted, 1 = queued parse, 2 = resolved
                    for (fi, font) in chain.iter().enumerate().skip(start_idx) {
                        if !font.covers_codepoint(ch) {
                            continue;
                        }
                        match cache.get(&font.glyph_cache_key(ch)) {
                            Some(Some((_, advance))) => {
                                resolved.insert(ch, (*advance, font.units_per_em));
                                state = 2;
                                break;
                            }
                            Some(None) => continue,
                            None => {
                                to_parse.push((fi, ch));
                                still_pending.push((ch, fi + 1));
                                state = 1;
                                break;
                            }
                        }
                    }
                    if state == 1 {
                        // queued above
                    } else if state == 0 {
                        fallback_chars.push(ch);
                    }
                }
            }
            if to_parse.is_empty() {
                // No parses queued: remaining work is only fallback chars.
                pending = still_pending;
                if pending.is_empty() {
                    for ch in fallback_chars {
                        let hit =
                            self.find_fallback_face_for_char(ch, chain.as_slice(), weight, style);
                        match hit {
                            Some((font, gid)) => {
                                let advance = fallback_advance(self, &font, ch, gid);
                                let units_per_em =
                                    match extras.iter().position(|existing| *existing == font) {
                                        Some(position) => extras[position].units_per_em,
                                        None => {
                                            let units_per_em = font.units_per_em;
                                            extras.push(font);
                                            units_per_em
                                        }
                                    };
                                resolved.insert(ch, (advance, units_per_em));
                            }
                            None => {
                                resolved.insert(ch, notdef);
                            }
                        }
                    }
                    break;
                }
                continue;
            }
            // Parse queued faces unlocked (one parse per distinct face).
            let mut faces: ParsedFaces<'_> = std::collections::HashMap::new();
            let mut parsed: ParsedGlyphs = Vec::with_capacity(to_parse.len());
            for &(fi, ch) in &to_parse {
                let face = faces.entry(fi).or_insert_with(|| chain[fi].ttf_face().ok());
                let metric = face.as_ref().and_then(|face| {
                    let gid = face.glyph_index(ch)?;
                    Some((gid.0, face.glyph_hor_advance(gid).unwrap_or(0)))
                });
                parsed.push(((fi, ch), metric));
            }
            // Insert into the cache and resolve what the parses settled.
            {
                let mut cache = self
                    .glyph_cache
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                for &((fi, ch), metric) in &parsed {
                    cache.entry(chain[fi].glyph_cache_key(ch)).or_insert(metric);
                    if let Some((_, advance)) = metric {
                        resolved.insert(ch, (advance, chain[fi].units_per_em));
                    }
                }
            }
            // Chars whose parse came back absent continue with the next
            // chain font (their cursor already sits past the parsed face);
            // chars the parse settled are done. Fallback chars from this
            // round join the next round's exhausted set via still_pending
            // cursors that reach the chain end.
            pending = still_pending
                .into_iter()
                .filter(|&(ch, _)| !resolved.contains_key(&ch))
                .collect();
            // Chars that exhausted the chain without queueing a parse in
            // this round are handled by the to_parse.is_empty() path next
            // iteration only if still_pending carried them; exhausted ones
            // went to fallback_chars above and are requeued here when no
            // parses were queued. When parses were queued, exhausted chars
            // wait one round (still_pending excludes them), so re-add them.
            pending.extend(fallback_chars.into_iter().map(|ch| (ch, chain.len())));
        }
        let mut width = 0.0f32;
        for ch in text.chars() {
            let (advance, units_per_em) = resolved[&ch];
            width += advance as f32 * (size_px / f32::from(units_per_em.max(1)));
        }
        Ok(width)
    }
}
