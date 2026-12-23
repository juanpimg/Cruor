//! `document.domain` in the native DOM runtime (WHATWG HTML §7.1.1.2).

use megi_js::vm::DomRuntime;

fn runtime_at(url: &str) -> DomRuntime {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    DomRuntime::new(doc, url)
}

#[test]
fn document_domain_returns_the_effective_host() {
    let mut rt = runtime_at("https://gist.github.com:443/a");
    assert_eq!(
        rt.eval("document.domain").expect("domain getter"),
        "gist.github.com"
    );
    let mut opaque = runtime_at("file:///tmp/a.html");
    assert_eq!(opaque.eval("document.domain").expect("opaque domain"), "");
}

#[test]
fn document_domain_setter_allows_a_parent_domain_but_rejects_a_foreign_one() {
    let mut rt = runtime_at("https://gist.github.com/a");
    assert_eq!(
        rt.eval(
            "let status = 'none'; try { document.domain = 'github.com'; } catch (e) { status = e.name; } status + ':' + document.domain"
        )
        .expect("parent domain assignment"),
        "none:github.com"
    );
    assert_eq!(
        rt.eval(
            "let status = 'none'; try { document.domain = 'example.com'; } catch (e) { status = e.name; } status"
        )
        .expect("foreign domain assignment"),
        "SecurityError"
    );
}
