//! Subject and interaction-state keys for style sharing.
//!
//! Split from `key.rs` (AGENTS.md §4 per-file size cap): hashing the subject
//! attributes and interaction-state attribute mask are independent of the
//! ancestor-context projection kept in `key.rs`.

use super::*;

/// Hashes the subject inputs that style sharing compares: namespace, local name,
/// every attribute and the interaction state. The hash is only a bucket selector
/// (`can_share` still verifies exact namespace/name/attribute equality), so a fast
/// 64-bit single-stream mix is sufficient.
pub(super) fn subject_key(doc: &Document, node: NodeId, state: u8) -> u64 {
    let Some(element) = doc.node(node).as_element() else {
        return 0;
    };
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    subject_mix(&mut hash, element.namespace as u64);
    // Element names are interned in the document pool: hashing the id is
    // equivalent to hashing the name (ids are unique per name within one
    // document) and avoids touching the string bytes.
    subject_mix(&mut hash, u64::from(element.local_name.0));
    subject_mix(&mut hash, u64::from(element.template_contents.is_some()));
    subject_mix(&mut hash, u64::from(state));
    subject_mix(&mut hash, element.attributes.len() as u64);
    for attribute in &element.attributes {
        subject_mix(&mut hash, attribute.namespace as u64);
        subject_mix(&mut hash, u64::from(attribute.local_name.0));
        subject_units(&mut hash, &attribute.value);
    }
    hash
}

#[inline]
fn subject_mix(hash: &mut u64, word: u64) {
    *hash = (*hash ^ word)
        .rotate_left(27)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
}

fn subject_text(hash: &mut u64, value: &str) {
    let bytes = value.as_bytes();
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        subject_mix(hash, u64::from_le_bytes(*chunk));
    }
    if !remainder.is_empty() {
        let mut tail = [0u8; 8];
        tail[..remainder.len()].copy_from_slice(remainder);
        subject_mix(
            hash,
            u64::from_le_bytes(tail) ^ ((remainder.len() as u64) << 56),
        );
    }
    subject_mix(hash, 0xff);
}

fn subject_units(hash: &mut u64, units: &[u16]) {
    let (chunks, remainder) = units.as_chunks::<4>();
    for chunk in chunks {
        let packed = u64::from(chunk[0])
            | (u64::from(chunk[1]) << 16)
            | (u64::from(chunk[2]) << 32)
            | (u64::from(chunk[3]) << 48);
        subject_mix(hash, packed);
    }
    if !remainder.is_empty() {
        let mut packed = 0u64;
        for (index, &unit) in remainder.iter().enumerate() {
            packed |= u64::from(unit) << (index * 16);
        }
        subject_mix(hash, packed ^ ((remainder.len() as u64) << 56));
    }
    subject_mix(hash, 0xff);
}

#[inline]
pub(super) fn mix(first: &mut u64, second: &mut u64, value: u64) {
    *first = (*first ^ value)
        .rotate_left(27)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    *second = (*second ^ value.wrapping_add(0x1656_67b1_9e37_79f9))
        .rotate_left(31)
        .wrapping_mul(0x94d0_49bb_1331_11eb);
}

/// Hashes `value` in 8-byte chunks (a deterministic Fx-style fingerprint; the
/// hash is only a bucket selector — exact field equality still gates sharing).
pub(super) fn text(first: &mut u64, second: &mut u64, value: &str) {
    let bytes = value.as_bytes();
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        mix(first, second, u64::from_le_bytes(*chunk));
    }
    if !remainder.is_empty() {
        let mut tail = [0u8; 8];
        tail[..remainder.len()].copy_from_slice(remainder);
        mix(
            first,
            second,
            u64::from_le_bytes(tail) ^ ((remainder.len() as u64) << 56),
        );
    }
    mix(first, second, 0xff);
}

/// Hashes raw UTF-16 attribute units in four-unit chunks. Attribute equality is
/// verified exactly by `can_share`, so collisions only cost an extra comparison.
pub(super) fn text_units(first: &mut u64, second: &mut u64, units: &[u16]) {
    let (chunks, remainder) = units.as_chunks::<4>();
    for chunk in chunks {
        let packed = u64::from(chunk[0])
            | (u64::from(chunk[1]) << 16)
            | (u64::from(chunk[2]) << 32)
            | (u64::from(chunk[3]) << 48);
        mix(first, second, packed);
    }
    if !remainder.is_empty() {
        let mut packed = 0u64;
        for (index, &unit) in remainder.iter().enumerate() {
            packed |= u64::from(unit) << (index * 16);
        }
        mix(first, second, packed ^ ((remainder.len() as u64) << 56));
    }
    mix(first, second, 0xff);
}

/// Interaction-state bits the selector engine can read without an attribute.
pub(super) fn state_mask(doc: &Document, node: NodeId) -> u8 {
    let element = doc.node(node).as_element();
    let state = crate::state::current();
    let mut bits = 0u8;
    let needs = state.focused.is_none()
        || state.focus_visible.is_none()
        || state.hovered.is_none()
        || state.active.is_none();
    if let Some(element) = element
        && needs
    {
        let html = element.namespace == megi_core::Namespace::Html;
        for attribute in &element.attributes {
            if attribute.prefix.is_some() {
                continue;
            }
            let name = doc.name_str(attribute.local_name);
            if !name
                .as_bytes()
                .first()
                .is_some_and(|b| b.eq_ignore_ascii_case(&b'd'))
            {
                continue;
            }
            let matched = |expected: &str| {
                if html {
                    name.eq_ignore_ascii_case(expected)
                } else {
                    name == expected
                }
            };
            if state.focused.is_none() && matched("data-megi-focused") {
                bits |= 1;
            }
            if state.focus_visible.is_none()
                && state.focused.is_none()
                && matched("data-megi-focus-visible")
            {
                bits |= 2;
            }
            if state.hovered.is_none() && matched("data-megi-hover") {
                bits |= 4;
            }
            if state.active.is_none() && matched("data-megi-active") {
                bits |= 8;
            }
        }
    }
    let focused = state.focused.map_or(bits & 1 != 0, |f| f == node);
    let focus_visible = state.focus_visible.map_or_else(
        || {
            state
                .focused
                .map_or(bits & 2 != 0 || focused, |f| f == node)
        },
        |v| v == node,
    );
    let hovered = state.hovered.map_or(bits & 4 != 0, |h| h == node);
    let active = state.active.map_or(bits & 8 != 0, |a| a == node);
    u8::from(focused)
        | (u8::from(focus_visible) << 1)
        | (u8::from(hovered) << 2)
        | (u8::from(active) << 3)
}
