//! Attribute count/value caps (anti-DoS bounds) and the large `data:` URL allowance.

use crate::*;

#[test]
fn set_attribute_overwrite_respects_value_byte_cap() {
    // Regression test for #1106: the overwrite path used by scripted setters
    // bypassed MAX_ATTRIBUTE_VALUE_BYTES.
    let mut doc = Document::new();
    let mut element = ElementData::new(Namespace::Html, NameId(0));
    let id_attr = Attribute::new(doc.name_pool_mut(), "id", "x");
    assert!(element.set_attribute(&doc, id_attr, false));
    let oversized = Attribute::new(
        doc.name_pool_mut(),
        "id",
        "y".repeat(MAX_ATTRIBUTE_VALUE_BYTES + 1),
    );
    assert!(
        !element.set_attribute(&doc, oversized, true),
        "an oversized overwrite must be rejected"
    );
    assert_eq!(element.get_attribute(&doc, "id"), Some("x".to_owned()));
    // A value within the cap still overwrites normally.
    let allowed = "y".repeat(MAX_ATTRIBUTE_VALUE_BYTES);
    let within_cap = Attribute::new(doc.name_pool_mut(), "id", allowed.clone());
    assert!(!element.set_attribute(&doc, within_cap, true));
    assert_eq!(element.get_attribute(&doc, "id"), Some(allowed.clone()));
}

#[test]
fn create_element_enforces_attribute_limits() {
    // #1733: embedders must not bypass the caps enforced by `set_attribute`.
    let mut doc = Document::new();
    let oversized: Vec<Attribute> = (0..MAX_ATTRIBUTES_PER_ELEMENT + 10)
        .map(|_| Attribute::new(doc.name_pool_mut(), "a", "x"))
        .collect();
    let element = doc.create_element(Namespace::Html, "div", oversized);
    let attrs = &doc.node(element).as_element().unwrap().attributes;
    assert_eq!(attrs.len(), MAX_ATTRIBUTES_PER_ELEMENT);

    let values = vec![Attribute::new(
        doc.name_pool_mut(),
        "long",
        "é".repeat(MAX_ATTRIBUTE_VALUE_BYTES),
    )];
    let element = doc.create_element(Namespace::Html, "span", values);
    let value = &doc.node(element).as_element().unwrap().attributes[0].value;
    assert!(value.len() <= MAX_ATTRIBUTE_VALUE_BYTES);
}

#[test]
fn large_data_url_attribute_values_are_kept() {
    // A 64 KiB cap silently truncated the base64 data: URL of an inline SVG (sqlite.org
    // pikchr diagrams are ~50 KiB of markup, ~67 KiB once base64-encoded).
    let mut doc = Document::new();
    let payload = "A".repeat(128 * 1024);
    let src = Attribute::new(
        doc.name_pool_mut(),
        "src",
        format!("data:image/svg+xml;base64,{payload}"),
    );
    let element = doc.create_element(Namespace::Html, "img", vec![src]);
    let attribute = &doc.node(element).as_element().unwrap().attributes[0];
    assert_eq!(
        attribute.value.len(),
        "data:image/svg+xml;base64,".len() + payload.len()
    );
    assert!(attribute.value_str().ends_with(&payload));
}
