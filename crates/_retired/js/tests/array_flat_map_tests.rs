//! `Array.prototype.flatMap` maps then flattens one level.
//!
//! Runs with `cargo test -p megi-js --no-default-features --features native-vm`.

#![cfg(all(not(feature = "js"), feature = "native-vm"))]

use megi_js::JsRuntime;

#[test]
fn array_flat_map_maps_and_flattens_one_level() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "let a = [1, 2, 3, 4]; \
             let filtered = a.flatMap(x => x % 2 ? [x, x * 10] : []).join(','); \
             let singles = [1, 2].flatMap(x => x * 2).join(','); \
             let ctx = { factor: 3 }; \
             let bound = [1, 2].flatMap(function (x) { return [x * this.factor]; }, ctx).join(','); \
             let oneLevel = [1, 2].flatMap(x => [[x], [x + 10]]).map(x => x.join('-')).join(','); \
             filtered + '|' + singles + '|' + bound + '|' + oneLevel + '|' + typeof a.flatMap;",
            "array-flat-map.js",
        )
        .expect("array flatMap");
    assert_eq!(out, "1,10,3,30|2,4|3,6|1,11,2,12|function");
}
