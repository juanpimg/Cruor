//! `Array.prototype` method resolution for inherited array objects.
//!
//! Runs with `cargo test -p megi-js --no-default-features --features native-vm`.

#![cfg(all(not(feature = "js"), feature = "native-vm"))]

use megi_js::JsRuntime;

fn runtime() -> JsRuntime {
    JsRuntime::new().expect("runtime")
}

#[test]
fn objects_inheriting_from_arrays_resolve_array_methods() {
    let mut runtime = runtime();
    assert_eq!(
        runtime
            .eval(
                "let base = [1, 2, 3]; \
                 let derived = Object.create(base); \
                 derived.slice(1).concat(4).join(',')",
                "array-inheritance.js",
            )
            .unwrap(),
        "2,3,4"
    );
    assert_eq!(
        runtime
            .eval(
                "let base = [1, 2]; \
                 Object.create(base).map(x => x * 2).join(',')",
                "array-inheritance.js",
            )
            .unwrap(),
        "2,4"
    );
}
