use megi_js::runtime::JsRuntime;

#[test]
fn probe_doc_observe() {
    let mut rt = JsRuntime::new().expect("rt");
    for (label, src) in [
        ("before", "String(typeof document.__megi_node)"),
        (
            "observe",
            "var o = new MutationObserver(function(){}); o.observe(document, {childList:true, subtree:true}); 'ok'",
        ),
        ("after", "String(typeof document.__megi_node)"),
        (
            "observe-type",
            "String(typeof (new MutationObserver(function(){})).observe)",
        ),
    ] {
        println!("{label}: {:?}", rt.eval(src, "p.js"));
    }
}
