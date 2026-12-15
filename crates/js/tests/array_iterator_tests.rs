use megi_js::JsRuntime;

#[test]
fn array_symbol_iterator_returns_a_native_iterator() {
    let mut runtime = JsRuntime::new().expect("runtime");
    let value = runtime
        .eval(
            "const arr = [1, 2, 3]; \
             const out = []; \
             for (const v of arr[Symbol.iterator]()) out.push(v); \
             out.join(',') + '|' + [...arr].join(',') + '|' + typeof [][Symbol.iterator]",
            "array-iterator.js",
        )
        .expect("array iterator");
    assert_eq!(value, "1,2,3|1,2,3|function");
}
