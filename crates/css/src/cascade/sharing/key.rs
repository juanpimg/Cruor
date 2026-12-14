//! Subject and ancestor-context hashing for style sharing.
//!
//! Sharing compares two elements on a 128-bit subject hash (namespace, local
//! name, attributes, interaction state) and, across parents, on an ancestor
//! chain hash. A subject hash collision only causes extra exact comparisons,
//! never an incorrect reuse: it is followed by an attribute-by-attribute
//! equality check. The context hash is used only for selectors that read
//! ancestor attributes/tags.

use super::*;
use crate::selector::{CompoundSelector, PseudoClass};

/// Hashes the subject inputs that style sharing compares: namespace, local name,
/// every attribute and the interaction state.
pub(super) fn subject_key(doc: &Document, node: NodeId, state: u8) -> u128 {
    let Some(element) = doc.node(node).as_element() else {
        return 0;
    };
    let mut first = 0xcbf2_9ce4_8422_2325;
    let mut second = 0x9e37_79b9_7f4a_7c15;
    text(
        &mut first,
        &mut second,
        element.namespace.uri().unwrap_or(""),
    );
    text(&mut first, &mut second, &element.local_name);
    mix(
        &mut first,
        &mut second,
        u64::from(element.template_contents.is_some()),
    );
    mix(&mut first, &mut second, u64::from(state));
    mix(&mut first, &mut second, element.attributes.len() as u64);
    for attribute in &element.attributes {
        text(
            &mut first,
            &mut second,
            attribute.namespace.uri().unwrap_or(""),
        );
        text(&mut first, &mut second, &attribute.local_name);
        text_units(&mut first, &mut second, &attribute.value);
    }
    let high = first ^ (second >> 32);
    (u128::from(high) << 64) | u128::from(second ^ (first >> 32))
}

#[inline]
fn mix(first: &mut u64, second: &mut u64, value: u64) {
    *first = (*first ^ value)
        .rotate_left(27)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    *second = (*second ^ value.wrapping_add(0x1656_67b1_9e37_79f9))
        .rotate_left(31)
        .wrapping_mul(0x94d0_49bb_1331_11eb);
}

/// One bit of the context projection for an attribute name (ASCII-folded, like
/// attribute-name matching).
fn attribute_hash_bit(name: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ 4u64.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for byte in name.bytes() {
        hash ^= u64::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    1u64 << (hash & 63)
}

/// Hashes `value` in 8-byte chunks (a deterministic Fx-style fingerprint; the
/// hash is only a bucket selector — exact field equality still gates sharing).
fn text(first: &mut u64, second: &mut u64, value: &str) {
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
fn text_units(first: &mut u64, second: &mut u64, units: &[u16]) {
    let mut chunks = units.chunks_exact(4);
    for chunk in &mut chunks {
        let packed = u64::from(chunk[0])
            | (u64::from(chunk[1]) << 16)
            | (u64::from(chunk[2]) << 32)
            | (u64::from(chunk[3]) << 48);
        mix(first, second, packed);
    }
    let remainder = chunks.remainder();
    if !remainder.is_empty() {
        let mut packed = 0u64;
        for (index, &unit) in remainder.iter().enumerate() {
            packed |= u64::from(unit) << (index * 16);
        }
        mix(first, second, packed ^ ((remainder.len() as u64) << 56));
    }
    mix(first, second, 0xff);
}

/// Selector features read on *ancestor* compounds, used to project the ancestor
/// context so unreferenced ids/classes/attributes do not block sharing.
#[derive(Default)]
pub(crate) struct ContextProjection {
    /// One bit per selector-referenced class; collisions only widen the key.
    classes: u64,
    /// One bit per selector-referenced id.
    ids: u64,
    /// One bit per selector-referenced attribute name.
    attributes: u64,
    /// Attributes whose selector compares the value (not just presence).
    attribute_values: u64,
}

impl ContextProjection {
    pub(crate) fn from_collection(collection: &StyleCollection) -> Self {
        let mut projection = Self::default();
        for rule in collection
            .rules
            .iter()
            .chain(collection.backdrop_rules.iter())
            .chain(collection.container_rules.iter().map(|rule| &rule.rule))
        {
            projection.collect_selectors(&rule.selectors, false);
        }
        projection
    }

    fn collect_selectors(&mut self, selectors: &SelectorList, include_subject: bool) {
        for selector in &selectors.selectors {
            self.collect_complex(selector, include_subject);
        }
    }

    fn collect_complex(&mut self, selector: &ComplexSelector, include_subject: bool) {
        let last = selector.compounds.len().saturating_sub(1);
        for (index, (compound, _)) in selector.compounds.iter().enumerate() {
            if include_subject || index != last {
                self.collect_compound(compound);
            } else {
                // The subject's own attributes are covered by subject equality,
                // but pseudo-classes such as `:lang()` also read ancestors.
                for pseudo in &compound.pseudo_classes {
                    self.collect_pseudo(pseudo);
                }
            }
        }
    }

    fn collect_compound(&mut self, compound: &CompoundSelector) {
        if let Some(id) = &compound.id {
            self.ids |= id_hash_bit(id);
        }
        for class in &compound.classes {
            self.classes |= class_hash_bit(class);
        }
        for attribute in &compound.attributes {
            let needs_value = attribute.operator.is_some();
            self.add_attribute(&attribute.name, needs_value);
        }
        for pseudo in &compound.pseudo_classes {
            self.collect_pseudo(pseudo);
        }
    }

    fn collect_pseudo(&mut self, pseudo: &PseudoClass) {
        match pseudo {
            PseudoClass::Lang(_) => self.add_attribute("lang", true),
            PseudoClass::Link | PseudoClass::Visited => {
                self.add_attribute("href", false);
                self.add_attribute("xlink:href", false);
                if matches!(pseudo, PseudoClass::Visited) {
                    self.add_attribute("data-megi-visited", false);
                }
            }
            PseudoClass::Focus => self.add_attribute("data-megi-focused", false),
            PseudoClass::FocusVisible => self.add_attribute("data-megi-focus-visible", false),
            PseudoClass::Hover => self.add_attribute("data-megi-hover", false),
            PseudoClass::Active => self.add_attribute("data-megi-active", false),
            PseudoClass::Checked => {
                self.add_attribute("checked", false);
                self.add_attribute("data-megi-checked", false);
            }
            PseudoClass::Disabled | PseudoClass::Enabled => {
                self.add_attribute("disabled", false);
                self.add_attribute("data-megi-disabled", false);
            }
            PseudoClass::ReadOnly | PseudoClass::ReadWrite => {
                self.add_attribute("readonly", false);
                self.add_attribute("contenteditable", false);
            }
            PseudoClass::Required => self.add_attribute("required", false),
            PseudoClass::PlaceholderShown => {
                self.add_attribute("placeholder", true);
                self.add_attribute("value", true);
                self.add_attribute("data-value", true);
            }
            PseudoClass::Modal => {
                self.add_attribute("open", false);
                self.add_attribute("data-megi-modal", false);
            }
            PseudoClass::Is(list) | PseudoClass::Where(list) | PseudoClass::Not(list) => {
                self.collect_selectors(list, true);
            }
            _ => {}
        }
    }

    fn add_attribute(&mut self, name: &str, needs_value: bool) {
        let bit = attribute_hash_bit(name);
        self.attributes |= bit;
        if needs_value {
            self.attribute_values |= bit;
        }
    }

    /// Hashes only the ancestor inputs this projection says selectors can read.
    fn ancestor_key(doc: &Document, node: NodeId, state: u8, projection: &Self) -> u128 {
        let Some(element) = doc.node(node).as_element() else {
            return 0;
        };
        let mut first = 0xcbf2_9ce4_8422_2325;
        let mut second = 0x9e37_79b9_7f4a_7c15;
        text(
            &mut first,
            &mut second,
            element.namespace.uri().unwrap_or(""),
        );
        text(&mut first, &mut second, &element.local_name);
        mix(
            &mut first,
            &mut second,
            u64::from(element.template_contents.is_some()),
        );
        mix(&mut first, &mut second, u64::from(state));
        if projection.classes != 0
            && let Some(classes) = element.get_attribute_units("class")
        {
            let mut cursor = 0usize;
            while let Some(class) = crate::cascade::index::next_class_token(classes, &mut cursor) {
                let bit = crate::cascade::class_units_hash_bit(class);
                if projection.classes & bit != 0 {
                    text_units(&mut first, &mut second, class);
                }
            }
        }
        if projection.ids != 0
            && let Some(id) = element.get_attribute_units("id")
            && projection.ids & crate::cascade::id_units_hash_bit(id) != 0
        {
            text_units(&mut first, &mut second, id);
        }
        for attribute in &element.attributes {
            let folded;
            let name = if attribute
                .local_name
                .bytes()
                .any(|byte| byte.is_ascii_uppercase())
            {
                folded = attribute.local_name.to_ascii_lowercase();
                folded.as_str()
            } else {
                attribute.local_name.as_str()
            };
            if name.starts_with("data-megi-") {
                text(&mut first, &mut second, name);
            } else if projection.attributes != 0 {
                let bit = attribute_hash_bit(name);
                if projection.attributes & bit != 0 {
                    text(&mut first, &mut second, name);
                    if projection.attribute_values & bit != 0 {
                        text_units(&mut first, &mut second, &attribute.value);
                    }
                }
            }
        }
        let high = first ^ (second >> 32);
        (u128::from(high) << 64) | u128::from(second ^ (first >> 32))
    }
}

/// Interaction-state bits the selector engine can read without an attribute.
pub(super) fn state_mask(doc: &Document, node: NodeId) -> u8 {
    let element = doc.node(node).as_element();
    let has =
        |name: &str| element.is_some_and(|element| element.get_attribute_units(name).is_some());
    let state = crate::state::current();
    let focused = match state.focused {
        Some(focused) => focused == node,
        None => has("data-megi-focused"),
    };
    let focus_visible = match state.focus_visible {
        Some(visible) => visible == node,
        None => match state.focused {
            Some(focused) => focused == node,
            None => has("data-megi-focus-visible") || focused,
        },
    };
    let hovered = match state.hovered {
        Some(hovered) => hovered == node,
        None => has("data-megi-hover"),
    };
    let active = match state.active {
        Some(active) => active == node,
        None => has("data-megi-active"),
    };
    u8::from(focused)
        | (u8::from(focus_visible) << 1)
        | (u8::from(hovered) << 2)
        | (u8::from(active) << 3)
}

/// Hashes the ancestor chain of `node` (excluding the node itself): namespace,
/// local name, attributes and interaction state of every ancestor.
///
/// `cache` stores the key of every ancestor already reached by this pass, so a
/// child only extends its parent's key instead of rehashing the whole chain.
/// Equal keys mean that every selector which only reads ancestor tags,
/// attributes, interaction state and the descendant/child relation between
/// them must match both nodes identically. Selectors with sibling combinators,
/// positional/structural pseudo-classes or `:has()`/`:empty` are excluded by
/// the caller and revalidated normally.
pub(super) fn context_key(
    doc: &Document,
    node: NodeId,
    projection: &ContextProjection,
    cache: &mut HashMap<NodeId, u128, FastBuildHasher>,
) -> u128 {
    // `cache` stores, per ancestor, the chain hash *up to and including* that
    // ancestor — the context seen by its children. It must never answer for
    // `node` itself: a node cached while measuring a child would return the
    // child's context (which includes the node), not the node's own ancestors.
    // Walk to the nearest cached parent, collecting missing links bottom-up,
    // then hash them top-down so every prefix is cached.
    let mut chain = Vec::new();
    let mut current = node;
    let mut key = 0x243f_6a88_85a3_08d3_1319_8a2e_0370_7344;
    while let Some(parent) = doc.node(current).parent {
        if let Some(&cached) = cache.get(&parent) {
            key = cached;
            break;
        }
        chain.push(parent);
        current = parent;
    }
    for &ancestor in chain.iter().rev() {
        if doc.node(ancestor).as_element().is_some() {
            let state = state_mask(doc, ancestor);
            key = mix_context(
                key,
                ContextProjection::ancestor_key(doc, ancestor, state, projection),
            );
        } else {
            key = mix_context(key, 0xd1b5_4a32_d192_ed03_1172_c7a8_9c2d_6d9f);
        }
        cache.insert(ancestor, key);
    }
    key
}

/// Exact sibling/type position of `node`: `(index, from_end, type_index,
/// type_from_end)`, each 1-based and packed into 32 bits. Equal keys make every
/// positional pseudo-class on the subject match identically. Cached by the
/// caller so it is only computed when a subject-positional selector is compared.
pub(super) fn position_key(doc: &Document, node: NodeId) -> Option<u128> {
    let (index, from_end, type_index, type_from_end) =
        crate::selector::cached_sibling_indices(doc, node)?;
    let field = |value: usize| value.min(u32::MAX as usize) as u128;
    Some(
        field(index)
            | (field(from_end) << 32)
            | (field(type_index) << 64)
            | (field(type_from_end) << 96),
    )
}

/// Hashes the exact sibling/type positions of every ancestor of `node`.
///
/// Combined with [`context_key`] (tags/attributes/state), equal keys prove that
/// ancestor-positional selectors match both elements identically. Positions are
/// cached per node, so each ancestor is measured once per pass.
pub(super) fn ancestor_position_key(
    doc: &Document,
    node: NodeId,
    cache: &mut HashMap<NodeId, u128, FastBuildHasher>,
    positions: &mut HashMap<NodeId, Option<u128>, FastBuildHasher>,
) -> u128 {
    if let Some(&key) = cache.get(&node) {
        return key;
    }
    let mut chain = Vec::new();
    let mut current = node;
    let mut key = 0x4528_21e6_38d0_1377_1b64_9f7b_5d5a_4c8a;
    while let Some(parent) = doc.node(current).parent {
        if let Some(&cached) = cache.get(&parent) {
            key = cached;
            break;
        }
        chain.push(parent);
        current = parent;
    }
    for &ancestor in chain.iter().rev() {
        let position = positions
            .entry(ancestor)
            .or_insert_with(|| position_key(doc, ancestor))
            .unwrap_or(0);
        key = mix_context(key, position);
        cache.insert(ancestor, key);
    }
    key
}

/// Joins an ancestor chain key with one ancestor's subject key.
fn mix_context(key: u128, subject: u128) -> u128 {
    let mut low = key as u64 ^ (subject as u64).rotate_left(17);
    low = low.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    let mut high = (key >> 64) as u64 ^ ((subject >> 64) as u64).rotate_left(41).wrapping_add(low);
    high = high.wrapping_mul(0x94d0_49bb_1331_11eb).rotate_left(23);
    (u128::from(high) << 64) | u128::from(low ^ high)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cascade::Origin;

    #[test]
    fn subject_language_selectors_project_ancestor_lang() {
        let mut collection = StyleCollection::default();
        collection.add_css("span:lang(en) { color: red; }", Origin::Author);
        let projection = ContextProjection::from_collection(&collection);
        let bit = attribute_hash_bit("lang");
        assert_ne!(projection.attributes & bit, 0);
        assert_ne!(projection.attribute_values & bit, 0);
    }

    #[test]
    fn attribute_presence_does_not_project_values() {
        let mut collection = StyleCollection::default();
        collection.add_css("a[href] span { color: red; }", Origin::Author);
        let projection = ContextProjection::from_collection(&collection);
        let bit = attribute_hash_bit("href");
        assert_ne!(projection.attributes & bit, 0);
        assert_eq!(projection.attribute_values & bit, 0);
    }
}

#[cfg(test)]
mod context_cache_tests {
    use super::*;
    use megi_core::Namespace;

    #[test]
    fn context_key_is_stable_after_children_populate_prefixes() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let body = doc.create_element(Namespace::Html, "body", vec![]);
        let div = doc.create_element(Namespace::Html, "div", vec![]);
        let span = doc.create_element(Namespace::Html, "span", vec![]);
        doc.append_child(doc.root(), html);
        doc.append_child(html, body);
        doc.append_child(body, div);
        doc.append_child(div, span);
        let projection = ContextProjection::default();

        let mut first = HashMap::with_hasher(FastBuildHasher);
        let direct = context_key(&doc, div, &projection, &mut first);

        // Resolving a child caches the ancestor prefixes (including `div`).
        let mut second = HashMap::with_hasher(FastBuildHasher);
        let _ = context_key(&doc, span, &projection, &mut second);
        let after_child = context_key(&doc, div, &projection, &mut second);

        assert_eq!(
            direct, after_child,
            "a node's context key must not change when a child is measured"
        );
    }
}
