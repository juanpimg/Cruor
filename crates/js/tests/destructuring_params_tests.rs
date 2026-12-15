//! ES2015 destructuring parameters (ECMA-262 §14.1).

use megi_js::vm::{Value, Vm};

#[test]
fn arrow_parameter_array_destructuring() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const f = ([a, b]) => a + b; f([2, 3]);")
        .expect("arrow parameter array destructuring");
    assert_eq!(result, Value::Int(5));
}

#[test]
fn function_parameter_object_destructuring() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f({x, y: z}) { return x + z; } f({x: 4, y: 6});")
        .expect("parameter object destructuring with rename");
    assert_eq!(result, Value::Int(10));
}

#[test]
fn parameter_destructuring_default_applies_to_undefined() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f([a = 7]) { return a; } f([undefined]);")
        .expect("default inside parameter pattern");
    assert_eq!(result, Value::Int(7));
}

#[test]
fn parameter_destructuring_rest_collects_trailing_elements() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f([head, ...tail]) { return head + ':' + tail.join(','); } f([1, 2, 3]);")
        .expect("rest inside parameter array pattern");
    assert_eq!(result.format(&vm.heap), "1:2,3");
}

#[test]
fn destructured_parameter_is_captured_by_closure() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f([a]) { return () => a; } f([9])();")
        .expect("destructured parameter captured by closure");
    assert_eq!(result, Value::Int(9));
}
