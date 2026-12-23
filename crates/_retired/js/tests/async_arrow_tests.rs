//! Async arrow functions in the native VM.
//!
//! Runs with `cargo test -p megi-js --no-default-features --features native-vm`.

#![cfg(all(not(feature = "js"), feature = "native-vm"))]

use megi_js::{Budget, JsRuntime};

fn runtime() -> JsRuntime {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime.set_budget(Budget::SMALL);
    runtime
}

#[test]
fn async_arrow_functions_run_natively() {
    let mut runtime = runtime();
    runtime
        .eval(
            "let parenthesized = 'no'; \
             const f = async (x) => { const v = await Promise.resolve(x); parenthesized = v + 1; }; \
             f(41); \
             let single = 'no'; \
             const g = async x => { single = (await Promise.resolve(x)) * 2; }; \
             g(21);",
            "async-arrow.js",
        )
        .unwrap();
    runtime.run_microtasks().unwrap();
    let value = runtime
        .eval("parenthesized + ':' + single", "async-arrow.js")
        .unwrap();
    assert_eq!(value, "42:42");
}
