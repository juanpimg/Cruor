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
