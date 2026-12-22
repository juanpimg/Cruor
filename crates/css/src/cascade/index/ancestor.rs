//! Ancestor Bloom filters for the selector index.

use super::*;

/// One bit of the ancestor Bloom filter for a namespaced key.
///
/// `kind` separates ids, classes, tags and attribute names so `#a` and `.a` land on
/// different bits. The hash deliberately folds ASCII case even though class and id
/// matching are case-sensitive (#682): both sides of the comparison fold the same way, so
/// the mask can only produce a false positive, never prune a selector that would have
/// matched. That superset property is what makes the filter safe.
fn key_hash_bit(kind: u8, name: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ u64::from(kind).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for byte in name.bytes() {
        hash ^= u64::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    1u64 << (hash & 63)
}

/// Same Bloom bit as [`key_hash_bit`] over the lossy UTF-8 encoding of UTF-16 units.
fn key_hash_units_bit(kind: u8, units: &[u16]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ u64::from(kind).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if units.iter().all(|&unit| unit < 0x80) {
        for &unit in units {
            let byte = (unit as u8).to_ascii_lowercase();
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        return 1u64 << (hash & 63);
    }
    for decoded in char::decode_utf16(units.iter().copied()) {
        let ch = decoded.unwrap_or(char::REPLACEMENT_CHARACTER);
        let mut buffer = [0u8; 4];
        for byte in ch.encode_utf8(&mut buffer).bytes() {
            hash ^= u64::from(byte.to_ascii_lowercase());
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
    }
    1u64 << (hash & 63)
}

/// One bit of the ancestor Bloom filter for a borrowed UTF-16 class token.
pub(crate) fn class_units_hash_bit(units: &[u16]) -> u64 {
    key_hash_units_bit(1, units)
}

/// One bit of the ancestor Bloom filter for a borrowed UTF-16 id value.
pub(crate) fn id_units_hash_bit(units: &[u16]) -> u64 {
    key_hash_units_bit(2, units)
}

/// One bit of the ancestor Bloom filter for `class`.
pub(crate) fn class_hash_bit(class: &str) -> u64 {
    key_hash_bit(1, class)
}

/// One bit of the ancestor Bloom filter for `#id`.
pub(crate) fn id_hash_bit(id: &str) -> u64 {
    key_hash_bit(2, id)
}

/// One bit of the ancestor Bloom filter for a tag name.
pub(crate) fn tag_hash_bit(tag: &str) -> u64 {
    key_hash_bit(3, tag)
}

/// Keys that `selector` requires on ancestors of the target element.
///
/// Only compounds followed by a descendant or child combinator are guaranteed to be on the
/// ancestor chain; compounds followed by a sibling combinator are not, so their keys are
/// left out (the mask must never reject a selector that could match). `*` requires nothing.
pub(crate) fn ancestor_required_mask(selector: &ComplexSelector) -> u64 {
    let mut mask = 0u64;
    for (compound, combinator) in &selector.compounds {
        if !matches!(combinator, Some(Combinator::Descendant | Combinator::Child)) {
            continue;
        }
        if let Some(id) = &compound.id {
            mask |= id_hash_bit(id);
        }
        for class in &compound.classes {
            mask |= class_hash_bit(class);
        }
        if let Some(tag) = &compound.tag_name
            && tag != "*"
        {
            mask |= tag_hash_bit(tag);
        }
    }
    mask
}

/// Own Bloom keys of one element (id, classes and tag name).
fn element_keys(doc: &Document, element: &megi_core::ElementData) -> u64 {
    let mut mask = 0u64;
    if let Some(id) = element.get_attribute_units(doc, "id") {
        mask |= id_units_hash_bit(id);
    }
    if let Some(classes) = element.get_attribute_units(doc, "class") {
        let mut cursor = 0usize;
        while let Some(class) = super::next_class_token(classes, &mut cursor) {
            mask |= class_units_hash_bit(class);
        }
    }
    mask | tag_hash_bit(doc.name_str(element.local_name))
}

/// [`ancestor_element_mask`] with a per-pass prefix cache.
///
/// The mask of a node is its parent's own keys OR-ed onto the parent's ancestor
/// mask, so siblings and rows of identical cells reuse the parent's entry instead
/// of re-walking and re-hashing the whole chain for every element.
pub(crate) fn ancestor_element_mask_cached(
    doc: &Document,
    node_id: NodeId,
    cache: &mut HashMap<NodeId, u64, crate::cascade::FastBuildHasher>,
) -> u64 {
    let mut chain = Vec::new();
    let mut current = node_id;
    let mut mask = 0u64;
    while let Some(parent) = doc.node(current).parent {
        if let Some(&cached) = cache.get(&parent) {
            mask = cached;
            break;
        }
        chain.push(parent);
        current = parent;
    }
    for &ancestor in chain.iter().rev() {
        if let Some(element) = doc.node(ancestor).as_element() {
            mask |= element_keys(doc, element);
        }
        cache.insert(ancestor, mask);
    }
    mask
}

/// Bloom mask of every id, class and tag name on the ancestor chain of `node_id`.
#[allow(dead_code)]
pub(crate) fn ancestor_element_mask(doc: &Document, node_id: NodeId) -> u64 {
    let mut mask = 0u64;
    let mut current = doc.node(node_id).parent;
    while let Some(ancestor) = current {
        if let Some(element) = doc.node(ancestor).as_element() {
            if let Some(id) = element.get_attribute(doc, "id") {
                mask |= id_hash_bit(&id);
            }
            if let Some(classes) = element.get_attribute(doc, "class") {
                for class in classes.split_ascii_whitespace() {
                    mask |= class_hash_bit(class);
                }
            }
            mask |= tag_hash_bit(doc.name_str(element.local_name));
        }
        current = doc.node(ancestor).parent;
    }
    mask
}

#[cfg(test)]
mod ancestor_mask_tests {
    use super::*;
    use crate::selector::parse_selectors;
    use megi_core::{Attribute, Namespace};

    /// `html > body > div#outer.card > section > p.target`, plus a sibling
    /// `aside#aside` under body that is NOT an ancestor of the target.
    fn document() -> (Document, NodeId) {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let body = doc.create_element(Namespace::Html, "body", vec![]);
        let outer_id = Attribute::new(doc.name_pool_mut(), "id", "outer");
        let outer_class = Attribute::new(doc.name_pool_mut(), "class", "card");
        let outer = doc.create_element(Namespace::Html, "div", vec![outer_id, outer_class]);
        let section = doc.create_element(Namespace::Html, "section", vec![]);
        let target_class = Attribute::new(doc.name_pool_mut(), "class", "target");
        let target = doc.create_element(Namespace::Html, "p", vec![target_class]);
        let aside_id = Attribute::new(doc.name_pool_mut(), "id", "aside");
        let aside = doc.create_element(Namespace::Html, "aside", vec![aside_id]);
        doc.append_child(doc.root(), html);
        doc.append_child(html, body);
        doc.append_child(body, outer);
        doc.append_child(body, aside);
        doc.append_child(outer, section);
        doc.append_child(section, target);
        (doc, target)
    }

    fn first_selector(selector: &str) -> ComplexSelector {
        parse_selectors(selector)
            .selectors
            .first()
            .cloned()
            .expect("selector parses")
    }

    /// The candidate survives the Bloom prune when the document has the ancestor key.
    fn survives(selector: &str, doc: &Document, target: NodeId) -> bool {
        let required = ancestor_required_mask(&first_selector(selector));
        let present = ancestor_element_mask(doc, target);
        required & !present == 0
    }

    #[test]
    fn id_class_and_tag_ancestors_all_count() {
        let (doc, target) = document();
        assert!(survives("#outer p", &doc, target), "id ancestor");
        assert!(survives(".card p", &doc, target), "class ancestor");
        assert!(survives("section p", &doc, target), "tag ancestor");
        assert!(
            survives("body > div > section > p", &doc, target),
            "child chain"
        );
    }

    #[test]
    fn an_absent_ancestor_key_prunes() {
        let (doc, target) = document();
        assert!(
            !survives("#aside p", &doc, target),
            "sibling is not an ancestor"
        );
        assert!(!survives(".missing p", &doc, target));
        assert!(!survives("table p", &doc, target));
    }

    #[test]
    fn sibling_combinators_require_nothing_of_the_ancestors() {
        let selector = first_selector("h1 + p");
        assert_eq!(ancestor_required_mask(&selector), 0);
        let selector = first_selector("p ~ div");
        assert_eq!(ancestor_required_mask(&selector), 0);
    }

    #[test]
    fn universal_and_subject_only_selectors_require_nothing() {
        for selector in ["*", "p", ".target", "#nope"] {
            // The subject compound is the element itself, never an ancestor.
            assert_eq!(
                ancestor_required_mask(&first_selector(selector)),
                0,
                "{selector}"
            );
        }
    }

    #[test]
    fn the_mask_is_a_superset_even_when_case_differs() {
        let mut doc = Document::new();
        let html = doc.create_element(Namespace::Html, "html", vec![]);
        let upper = doc.create_element(Namespace::Html, "DIV", vec![]);
        let target = doc.create_element(Namespace::Html, "p", vec![]);
        doc.append_child(doc.root(), html);
        doc.append_child(html, upper);
        doc.append_child(upper, target);
        // `DIV p` folds case on both sides: the uppercase element is still found.
        assert!(survives("DIV p", &doc, target));
        // A mismatch on the id side is still caught.
        assert!(!survives("#other p", &doc, target));
    }
}
