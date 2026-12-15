//! `let` bindings captured by nested closures in environment mode.

use megi_js::JsRuntime;

#[test]
fn nested_function_reads_let_set_from_enclosing_scope() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "var out = (function() { let e, t = new Map(), r = new Set(), a = new Map(), o = new Set(); \
             function S(value) { let local = value; return r.has(local) + ':' + o.size() + ':' + a.size(); } \
             return S('x'); })(); out",
            "env-local-set.js",
        )
        .expect("nested closure reads enclosing let");
    assert_eq!(out, "false:0:0");
}

#[test]
fn inner_block_lexical_does_not_shadow_outer_captured_name_register() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "var out = (function() { let r = new Set(), t = new Set(); \
             function S(value) { let t = value; if (value === 'x') { let t = 1, r = null; } return r.has(t); } \
             return S('x'); })(); out",
            "env-block-shadow.js",
        )
        .expect("block lexical shadowing");
    assert_eq!(out, "false");
}
