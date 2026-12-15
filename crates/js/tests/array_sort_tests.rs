//! `Array.prototype.sort` return value, comparator, default order and stability.
//!
//! Runs with `cargo test -p megi-js --no-default-features --features native-vm`.

#![cfg(all(not(feature = "js"), feature = "native-vm"))]

use megi_js::JsRuntime;

#[test]
fn array_sort_returns_the_array_and_sorts_stably() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let out = runtime
        .eval(
            "let a = [3, 1, 2]; \
             let sorted = a.sort((x, y) => x - y); \
             let lex = [10, 2, 1].sort().join(','); \
             let stable = [{ k: 1, v: 'a' }, { k: 2, v: 'b' }, { k: 1, v: 'c' }]; \
             stable.sort((x, y) => x.k - y.k).map(x => x.v).join(','); \
             sorted.join(',') + '|' + (sorted === a) + '|' + lex + '|' + stable.map(x => x.v).join(',');",
            "array-sort.js",
        )
        .unwrap();
    assert_eq!(out, "1,2,3|true|1,10,2|a,c,b");
}
