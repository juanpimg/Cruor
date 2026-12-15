//! `navigator.serviceWorker.getRegistrations()` in the native DOM runtime
//! (WHATWG Service Workers §3.4).

use megi_js::vm::DomRuntime;

#[test]
fn service_worker_get_registrations_resolves_with_an_empty_list() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut rt = DomRuntime::new(doc, "https://example.test/");
    rt.eval(
        "var seen = 'pending'; navigator.serviceWorker.getRegistrations().then(function(list) { seen = 'ok:' + list.length; });",
    )
    .expect("call getRegistrations");
    rt.run_microtasks();
    assert_eq!(rt.eval("seen").expect("settled"), "ok:0");
}
