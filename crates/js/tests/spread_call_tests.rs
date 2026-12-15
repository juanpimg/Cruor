//! ES2015 spread arguments in calls (ECMA-262 §13.3.6.1 ArgumentListEvaluation).

use megi_js::vm::{Value, Vm};

#[test]
fn spread_call_expands_array_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function sum(a, b, c) { return a + b + c; } sum(...[1, 2, 3]);")
        .expect("spread call expands an array argument list");
    assert_eq!(result, Value::Int(6));
}

#[test]
fn spread_call_mixes_fixed_and_spread_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f(a, b, c, d) { return a + ':' + b + ':' + c + ':' + d; } f(1, ...[2, 3], 4);")
        .expect("spread call mixes fixed and spread arguments");
    assert_eq!(result.format(&vm.heap), "1:2:3:4");
}

#[test]
fn spread_call_preserves_member_receiver() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const o = { x: 7, f(a, b) { return this.x + a + b; } }; o.f(...[1, 2]);")
        .expect("spread call keeps the member base as this");
    assert_eq!(result, Value::Int(10));
}

#[test]
fn spread_call_works_with_native_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("Math.max(...[1, 5, 3]);")
        .expect("spread call expands into a native function");
    assert_eq!(result, Value::Int(5));
}

#[test]
fn super_call_accepts_spread_arguments() {
    let mut vm = megi_js::vm::Vm::new();
    let result = vm
        .eval(
            "class Base { constructor(...xs) { this.args = xs; } } \
             class Child extends Base { constructor(...xs) { super(...xs); } } \
             let c = new Child(1, 2, 3); c.args.join(',');",
        )
        .expect("spread in super() call");
    assert_eq!(result, megi_js::vm::Value::Str(vm.heap.intern("1,2,3")));
}
