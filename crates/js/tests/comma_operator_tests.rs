//! Comma operator (ECMA-262 §12.16) must evaluate left-to-right and yield the last operand.

use megi_js::vm::{Value, Vm};

#[test]
fn parenthesized_comma_evaluates_side_effects() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let x = 0; let y = (x = 1, x + 1); y * 10 + x;")
        .expect("comma expression in initializer");
    assert_eq!(result, Value::Int(21));
}

#[test]
fn return_comma_expression_is_valid() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f() { return 1, 2; } f();")
        .expect("comma expression in return");
    assert_eq!(result, Value::Int(2));
}

#[test]
fn expression_statement_comma_sequences() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let n = 0; n = 1, n + 1; n;")
        .expect("comma expression statement");
    assert_eq!(result, Value::Int(1));
}

#[test]
fn for_header_comma_sequences() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let i = 0, j = 0; for (i = 0, j = 0; i < 3; i++, j++) {} i * 10 + j;")
        .expect("comma sequences in for header");
    assert_eq!(result, Value::Int(33));
}
