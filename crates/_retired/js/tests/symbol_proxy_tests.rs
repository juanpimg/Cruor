#![cfg(feature = "native-vm")]
//! ECMA-262 §20.4/§28.1: Symbol and Proxy namespaces in the native VM.

use megi_js::JsRuntime;

fn eval(source: &str) -> String {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime.eval(source, "symbol-proxy.js").expect("eval")
}

#[test]
fn symbol_namespace_and_values() {
    assert_eq!(eval("typeof Symbol"), "function");
    assert_eq!(eval("typeof Symbol()"), "symbol");
    assert_eq!(eval("typeof Symbol.iterator"), "symbol");
    assert_eq!(eval("typeof Object(Symbol())"), "object");
}

#[test]
fn proxy_preserves_target_type() {
    assert_eq!(eval("typeof new Proxy({}, {})"), "object");
    assert_eq!(eval("typeof new Proxy(function() {}, {})"), "function");
    assert_eq!(eval("typeof Proxy.revocable({}, {}).proxy"), "object");
}

#[test]
fn symbol_for_and_key_for_share_a_global_registry() {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime
        .eval(
            "const a = Symbol.for('react.transitional.element');\n\
             const b = Symbol.for('react.transitional.element');\n\
             globalThis.__same = a === b;\n\
             globalThis.__key = Symbol.keyFor(a);\n\
             globalThis.__plain = Symbol.keyFor(Symbol('local'));\n",
            "symbol-registry.js",
        )
        .expect("Symbol.for/keyFor");
    assert_eq!(runtime.eval("globalThis.__same", "probe").unwrap(), "true");
    assert_eq!(
        runtime.eval("globalThis.__key", "probe").unwrap(),
        "react.transitional.element"
    );
    assert_eq!(
        runtime.eval("globalThis.__plain", "probe").unwrap(),
        "undefined"
    );
}

#[test]
fn object_enumerates_and_describes_symbol_keys() {
    let mut runtime = JsRuntime::new().expect("runtime");
    runtime
        .eval(
            "const key = Symbol('k');\n\
             const target = { plain: 1 };\n\
             target[key] = 42;\n\
             const symbols = Object.getOwnPropertySymbols(target);\n\
             globalThis.__symbols = symbols.length + ':' + (symbols[0] === key);\n\
             globalThis.__names = Object.getOwnPropertyNames(target).join(',');\n\
             globalThis.__value = Object.getOwnPropertyDescriptor(target, key).value;\n\
             globalThis.__enumerable = Object.prototype.propertyIsEnumerable.call(target, key);\n",
            "symbol-keys.js",
        )
        .expect("symbol-keyed own properties");
    assert_eq!(
        runtime.eval("globalThis.__symbols", "probe").unwrap(),
        "1:true"
    );
    assert_eq!(
        runtime.eval("globalThis.__names", "probe").unwrap(),
        "plain"
    );
    assert_eq!(runtime.eval("globalThis.__value", "probe").unwrap(), "42");
    assert_eq!(
        runtime.eval("globalThis.__enumerable", "probe").unwrap(),
        "true"
    );
}
