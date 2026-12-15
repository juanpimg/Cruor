use megi_js::vm::DomRuntime;

#[test]
fn add_event_listener_accepts_an_inherited_handle_event_method() {
    let doc =
        megi_html::parse_document("<html><body><button id='b'></button></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "let hits = []; \
             const proto = { handleEvent: function (ev) { hits.push(ev.type + ':' + (this === obj)); } }; \
             const obj = Object.create(proto); \
             const btn = document.getElementById('b'); \
             btn.addEventListener('x', obj); \
             btn.dispatchEvent(new Event('x')); \
             hits.join(',');",
        )
        .expect("inherited handleEvent listener");
    assert_eq!(out, "x:true");
}

#[test]
fn listener_conversion_accepts_objects_without_handle_event() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    let out = rt
        .eval(
            "const options = { get capture() { return true; } }; \
             window.addEventListener('test', options, options); \
             window.removeEventListener('test', options, options); \
             'ok';",
        )
        .expect("object listener conversion");
    assert_eq!(out, "ok");
}
