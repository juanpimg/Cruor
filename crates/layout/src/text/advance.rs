//! Open-addressing advance table for the font measurer memoisation.

use super::*;
use std::hash::Hasher;

/// One cached text advance in the open-addressing table below. The slot is
/// keyed by a 64-bit hash of (text, family, size, weight, italic); the stored
/// text and fields verify hash hits exactly, so collisions cannot alias.
#[derive(Clone)]
pub(super) struct AdvanceSlot {
    hash: u64,
    text: String,
    family_id: u64,
    font_size: u32,
    weight: u16,
    italic: bool,
    width: f32,
}

impl MeasurerCache {
    pub(super) fn clear_advances(&mut self) {
        for slot in &mut self.advance_slots {
            *slot = None;
        }
        self.advance_count = 0;
        self.advance_bytes = 0;
    }

    pub(super) fn advance_get(
        &self,
        text: &str,
        family_id: u64,
        font_size: u32,
        weight: u16,
        italic: bool,
    ) -> Option<f32> {
        if self.advance_slots.is_empty() {
            return None;
        }
        let hash = advance_hash(text, family_id, font_size, weight, italic);
        let mask = self.advance_slots.len() - 1;
        let mut index = (hash as usize) & mask;
        loop {
            match &self.advance_slots[index] {
                None => return None,
                Some(slot) => {
                    if slot.hash == hash
                        && slot.family_id == family_id
                        && slot.font_size == font_size
                        && slot.weight == weight
                        && slot.italic == italic
                        && slot.text == text
                    {
                        return Some(slot.width);
                    }
                    index = (index + 1) & mask;
                }
            }
        }
    }

    pub(super) fn advance_insert(
        &mut self,
        text: String,
        family_id: u64,
        font_size: u32,
        weight: u16,
        italic: bool,
        width: f32,
    ) {
        if self.advance_bytes + text.len() > MAX_ADVANCE_CACHE_BYTES {
            self.clear_advances();
        }
        if self.advance_slots.is_empty() {
            self.advance_slots.resize(1024, None);
        } else if (self.advance_count + 1) * 10 > self.advance_slots.len() * 7 {
            let mut grown: Vec<Option<AdvanceSlot>> = vec![None; self.advance_slots.len() * 2];
            let mask = grown.len() - 1;
            for slot in self.advance_slots.drain(..).flatten() {
                let mut index = (slot.hash as usize) & mask;
                while grown[index].is_some() {
                    index = (index + 1) & mask;
                }
                grown[index] = Some(slot);
            }
            self.advance_slots = grown;
        }
        let hash = advance_hash(&text, family_id, font_size, weight, italic);
        let text_len = text.len();
        let mask = self.advance_slots.len() - 1;
        let mut index = (hash as usize) & mask;
        loop {
            match &mut self.advance_slots[index] {
                None => {
                    self.advance_slots[index] = Some(AdvanceSlot {
                        hash,
                        text,
                        family_id,
                        font_size,
                        weight,
                        italic,
                        width,
                    });
                    self.advance_count += 1;
                    self.advance_bytes += text_len;
                    return;
                }
                Some(slot)
                    if slot.hash == hash
                        && slot.family_id == family_id
                        && slot.font_size == font_size
                        && slot.weight == weight
                        && slot.italic == italic
                        && slot.text == text =>
                {
                    slot.width = width;
                    return;
                }
                _ => index = (index + 1) & mask,
            }
        }
    }
}

/// Full-table hash for one advance key (FxHash over the text bytes and the
/// signature fields, finished with a splitmix-style avalanche so the low
/// bits used as the slot index are well distributed for short texts).
fn advance_hash(text: &str, family_id: u64, font_size: u32, weight: u16, italic: bool) -> u64 {
    let mut hasher = crate::text_cache::FxHasher::default();
    hasher.write(text.as_bytes());
    hasher.write_u64(family_id);
    hasher.write_u32(font_size);
    hasher.write_u16(weight);
    hasher.write_u8(u8::from(italic));
    let mut hash = hasher.finish();
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 32;
    hash
}
