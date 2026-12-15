//! Regression tests for lexical block scope in scripts and module wrappers.

use megi_js::runtime::{Budget, JsRuntime};

#[test]
fn block_scoped_let_does_not_shadow_a_module_function_declaration() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let outcome = runtime
        .eval_module(
            "let e = 1; if (true) { let t = { x: 1 }; } \
             function t() { return e + 1; } \
             export const value = t();",
            "main",
            "mem://main",
            &Budget::default(),
        )
        .expect("block let in a module must not shadow a function declaration");
    assert!(
        outcome
            .exports
            .iter()
            .any(|(name, value)| name == "value" && value == "2"),
        "{:?}",
        outcome.exports
    );
}

#[test]
fn block_let_does_not_clobber_parameters_or_outer_locals() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let first = runtime
        .eval(
            "function f(e, t) { if (true) { let e = 'x'; let t = 'y'; } let i = t; return e + ':' + i; } f('a', 'b')",
            "block-shadow.js",
        )
        .expect("function block let must stay scoped");
    assert_eq!(first, "a:b");
    let second = runtime
        .eval(
            "function g(e, t) { if (true) { let t = e; for (let [e, n] of [[7, 8]]) {} } return e + ':' + t; } g('outer', 'param')",
            "block-shadow-loop.js",
        )
        .expect("loop let inside a block must not clobber parameters");
    assert_eq!(second, "outer:param");
}

#[test]
fn var_bindings_are_hoisted_in_env_mode() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let outcome = runtime
        .eval_module(
            "function probe() { return String(later && 1); } \
             let before; \
             try { before = probe(); } catch (e) { before = e.name; } \
             var later = 5; \
             export const value = before + ':' + probe();",
            "main",
            "mem://main",
            &Budget::default(),
        )
        .expect("var hoisting in a module scope");
    assert!(
        outcome
            .exports
            .iter()
            .any(|(name, value)| name == "value" && value == "undefined:1"),
        "{:?}",
        outcome.exports
    );
}

#[test]
fn var_without_initializer_does_not_reset_an_existing_binding() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            "function f() { var x = 7; function read() { return x; } var x; return read(); } f()",
            "var-redeclare.js",
        )
        .expect("var redeclaration without initializer must preserve the binding");
    assert_eq!(value, "7");
}

#[test]
fn block_and_loop_scopes_shadow_parameters_without_copying_them() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            "function f(t) { let out = []; for (let t of ['a', 'b']) { let e = 7; out.push(t + e); } function read() { return t; } return out.join(',') + ':' + read(); } f('param')",
            "block-param-shadow.js",
        )
        .expect("a block scope must shadow parameters without copying them");
    assert_eq!(value, "a7,b7:param");
    let destructured = runtime
        .eval(
            "function g(e, t) { let out = []; for (let t of ['a']) { let { x: e } = { x: 1 }; out.push(t + e); } function read() { return t; } return out.join(',') + ':' + read(); } g('E', 'PARAM')",
            "block-param-destructure.js",
        )
        .expect("destructuring inside a loop block must not see copied parameters");
    assert_eq!(destructured, "a1:PARAM");
}

#[test]
fn c_style_for_let_does_not_clobber_an_outer_binding() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            "function f(n) { for (let n = 1; n < 3; n++) {} return n; } f('outer')",
            "c-for-let-shadow.js",
        )
        .expect("C-style for let must not clobber an outer binding");
    assert_eq!(value, "outer");
    let set = runtime
        .eval(
            "function f() { let n = new Set(); for (let n = null; n; n = null) {} n.add(1); return n.size(); } f()",
            "c-for-let-set.js",
        )
        .expect("C-style for let must restore the outer Set binding");
    assert_eq!(set, "1");
    let captured = runtime
        .eval(
            "function f(t) { function read() { return t; } for (let t = 1; t < 3; t++) {} return read(); } f('param')",
            "c-for-env-scope.js",
        )
        .expect("C-style for let must be isolated in env mode");
    assert_eq!(captured, "param");
}
