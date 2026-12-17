//! #2317: DOM attribute getters must see namespaced attributes by qualified name.

use megi_core::{Attribute, ElementData, NameId, Namespace};

#[test]
fn namespaced_attribute_is_visible_by_qualified_name() {
    let mut document = megi_core::Document::new();
    let mut element = ElementData::new(Namespace::Svg, NameId(0));
    let attribute = Attribute::with_namespace(
        document.name_pool_mut(),
        Namespace::XLink,
        Some("xlink".to_owned()),
        "href",
        "#icon",
    );
    assert!(element.set_attribute(&document, attribute, true));

    // WHATWG DOM §4.9.2: getAttribute/hasAttribute/removeAttribute match the
    // qualified name (`xlink:href`), regardless of the attribute's namespace.
    assert_eq!(
        element.get_attribute(&document, "xlink:href"),
        Some("#icon".to_owned())
    );
    assert!(element.has_attribute(&document, "xlink:href"));
    assert_eq!(
        element.remove_attribute(&document, "xlink:href"),
        Some("#icon".to_owned())
    );
    assert_eq!(element.get_attribute(&document, "xlink:href"), None);
    assert!(!element.has_attribute(&document, "xlink:href"));
}

#[test]
fn namespaced_attribute_does_not_match_its_local_name() {
    let mut document = megi_core::Document::new();
    let mut element = ElementData::new(Namespace::Svg, NameId(0));
    let attribute = Attribute::with_namespace(
        document.name_pool_mut(),
        Namespace::XLink,
        Some("xlink".to_owned()),
        "href",
        "#icon",
    );
    assert!(element.set_attribute(&document, attribute, true));
    // The qualified name is `xlink:href`; `href` alone must not match it.
    assert_eq!(element.get_attribute(&document, "href"), None);
    assert!(!element.has_attribute(&document, "href"));
}

#[test]
fn html_attribute_case_insensitivity_is_preserved() {
    let mut document = megi_core::Document::new();
    let mut element = ElementData::new(Namespace::Html, NameId(0));
    let attribute = Attribute::new(document.name_pool_mut(), "ID", "main");
    assert!(element.set_attribute(&document, attribute, true));
    // HTML elements compare attribute names ASCII case-insensitively (#686).
    assert_eq!(
        element.get_attribute(&document, "id"),
        Some("main".to_owned())
    );
    assert!(element.has_attribute(&document, "Id"));
    assert_eq!(
        element.remove_attribute(&document, "ID"),
        Some("main".to_owned())
    );

    // A namespaced attribute on an HTML element is also matched case-insensitively.
    let attribute = Attribute::with_namespace(
        document.name_pool_mut(),
        Namespace::XLink,
        Some("xlink".to_owned()),
        "HREF",
        "#frag",
    );
    assert!(element.set_attribute(&document, attribute, true));
    assert_eq!(
        element.get_attribute(&document, "xlink:href"),
        Some("#frag".to_owned())
    );
}
