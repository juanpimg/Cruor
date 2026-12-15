//! Arrow functions capture `this` lexically (ECMA-262 §15.3).

use megi_js::vm::{Value, Vm};

#[test]
fn arrow_captures_lexical_this_immediately() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function Counter() { this.value = 41; this.read = (() => this.value)(); } new Counter().read;")
        .expect("arrow invoked inside its constructor");
    assert_eq!(result, Value::Int(41));
}

#[test]
fn arrow_captures_lexical_this_when_detached() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "function Counter() { this.value = 42; this.read = () => this.value; } \
             var c = new Counter(); var read = c.read; read.call({ value: 0 });",
        )
        .expect("detached arrow ignores call receiver");
    assert_eq!(result, Value::Int(42));
}

#[test]
fn nested_arrows_inherit_lexical_this() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "function outer() { this.x = 9; return () => () => this.x; } \
             outer.call({ x: 9 })()();",
        )
        .expect("nested arrow captures outer this");
    assert_eq!(result, Value::Int(9));
}
