//! Document tree accessors in the native DOM runtime (WHATWG DOM §4.2.6,
//! WHATWG HTML §3.1.7).

use megi_js::vm::DomRuntime;

#[test]
fn document_first_element_child_and_get_elements_by_name_work() {
    let doc = megi_html::parse_document(
        "<html><body><input name='q'><input name='Q'><svg><linearGradient name='q'></linearGradient></svg></body></html>",
        false,
    );
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "[\
             document.firstElementChild === document.documentElement,\
             document.firstElementChild.tagName,\
             document.getElementsByName('q').length,\
             document.getElementsByName('Q').length,\
             document.getElementsByName('q')[0].getAttribute('name')\
             ].join('|')",
        )
        .expect("document tree accessors");
    assert_eq!(out, "true|HTML|1|1|q");
}
