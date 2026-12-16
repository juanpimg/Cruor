#![cfg(feature = "native-vm")]
//! Canonical CSS property metadata (`megi-css`) and the JS `style` surface
//! built on it: one `(js_name, dashed_name)` table drives both the native
//! accessor ids and the dynamic `style.fooBar` path.
//!
//! PENDING_VERIFY: cargo test -p megi-js --test style_property_tests

use megi_css::properties::{NATIVE_STYLE_PROPERTY_COUNT, STYLE_PROPERTIES, style_property_for};

#[test]
fn canonical_table_maps_js_names_to_dashed_names() {
    // CSSOM §6.5.1: camelCase attributes.
    assert_eq!(
        style_property_for("webkitMaskImage"),
        Some("-webkit-mask-image")
    );
    // CSSOM §6.5: the `cssFloat` legacy exception.
    assert_eq!(style_property_for("cssFloat"), Some("float"));
    assert_eq!(
        style_property_for("borderTopLeftRadius"),
        Some("border-top-left-radius")
    );
    assert_eq!(style_property_for("marginTop"), Some("margin-top"));
}

#[test]
fn dashed_names_pass_through_intact() {
    assert_eq!(
        style_property_for("border-top-left-radius"),
        Some("border-top-left-radius")
    );
    assert_eq!(
        style_property_for("-webkit-mask-image"),
        Some("-webkit-mask-image")
    );
    assert_eq!(style_property_for("margin-top"), Some("margin-top"));
    assert_eq!(style_property_for("float"), Some("float"));
}

#[test]
fn unknown_names_have_no_metadata() {
    assert_eq!(style_property_for("notAProperty"), None);
    assert_eq!(style_property_for("--custom-property"), None);
}

#[test]
fn native_prefix_keeps_the_historical_id_order() {
    // Getter ids are 800 + index and setter ids 1000 + index
    // (crates/js/src/vm/dom_web_apis.rs); the prefix order is the id layout.
    assert_eq!(NATIVE_STYLE_PROPERTY_COUNT, 62);
    assert_eq!(STYLE_PROPERTIES[0].js_name, "marginTop");
    assert_eq!(STYLE_PROPERTIES[28].js_name, "float");
    assert_eq!(STYLE_PROPERTIES[61].js_name, "outline");
}

#[test]
fn js_names_are_unique() {
    let mut names: Vec<&str> = STYLE_PROPERTIES.iter().map(|p| p.js_name).collect();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "duplicate js_name in STYLE_PROPERTIES");
}

#[test]
fn style_object_roundtrips_special_property_names() {
    let mut runtime = megi_js::JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "var el = document.createElement('div'); \
             el.style.cssFloat = 'left'; \
             el.style.webkitMaskImage = 'none'; \
             el.style.borderTopLeftRadius = '4px'; \
             [el.style.cssFloat, el.style.webkitMaskImage, el.style.borderTopLeftRadius, \
              el.getAttribute('style')].join('|');",
            "style-properties.js",
        )
        .expect("style script");
    assert_eq!(
        out,
        "left|none|4px|float: left; -webkit-mask-image: none; border-top-left-radius: 4px;"
    );
}

#[test]
fn dashed_style_names_keep_their_spelling() {
    let mut runtime = megi_js::JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "var el = document.createElement('div'); \
             el.style.setProperty('border-top-left-radius', '4px'); \
             el.style.getPropertyValue('border-top-left-radius');",
            "style-dashed.js",
        )
        .expect("dashed script");
    assert_eq!(out, "4px");
}
