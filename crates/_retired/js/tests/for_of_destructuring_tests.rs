//! Destructuring declarations in for-of headers (ECMA-262 §14.7.5).

use megi_js::vm::{Value, Vm};

#[test]
fn for_of_array_pattern_binds_elements() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let sum = 0; for (let [x, y] of [[1, 2], [3, 4]]) { sum += x * y; } sum;")
        .expect("array pattern in for-of");
    assert_eq!(result, Value::Int(14));
}

#[test]
fn for_of_object_pattern_binds_properties() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let sum = 0; for (const {a, b: c} of [{a: 1, b: 2}, {a: 3, b: 4}]) { sum += a * c; } sum;",
        )
        .expect("object pattern in for-of");
    assert_eq!(result, Value::Int(14));
}

#[test]
fn for_of_array_pattern_with_rest() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let out = 0; for (let [x, ...rest] of [[1, 2, 3]]) { out = x + rest.length; } out;")
        .expect("rest element in for-of pattern");
    assert_eq!(result, Value::Int(3));
}

#[test]
fn for_of_destructured_bindings_capture_per_iteration() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let fns = []; for (let [x] of [[1], [2]]) { fns.push(() => x); } \
             fns[0]() + fns[1]();",
        )
        .expect("per-iteration destructuring closure capture");
    assert_eq!(result, Value::Int(3));
}
