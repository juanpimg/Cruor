//! Async concise methods in object literals (ECMA-262 §14.3.8).

use megi_js::JsRuntime;

#[test]
fn async_object_methods_parse_and_run() {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime
        .eval(
            "let calls = 0; \
             const obj = { base: 10, async add(x) { \
               const v = await Promise.resolve(x); \
               calls = v + this.base; \
               return calls; \
             } }; \
             let seen = 0; \
             obj.add(5).then(v => { seen = v; });",
            "async-object-method.js",
        )
        .expect("async object method must parse");
    runtime.run_microtasks().unwrap();
    let value = runtime
        .eval("seen + ':' + calls", "async-object-method.js")
        .unwrap();
    assert_eq!(value, "15:15");
}
