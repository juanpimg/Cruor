//! Labeled statements and labeled break/continue (ECMA-262 §13.13).

use megi_js::vm::{Value, Vm};

#[test]
fn labeled_break_exits_a_block() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let n = 0; a: { n = 1; break a; n = 2; } n;")
        .expect("labeled block with break");
    assert_eq!(result, Value::Int(1));
}

#[test]
fn labeled_break_exits_nested_loop() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let i = 0; outer: while (true) { i++; if (i == 3) break outer; } i;")
        .expect("labeled loop break");
    assert_eq!(result, Value::Int(3));
}

#[test]
fn labeled_continue_targets_outer_loop() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let total = 0; outer: for (let i = 0; i < 4; i++) { \
             for (let j = 0; j < 4; j++) { if (j == 2) continue outer; total++; } } total;",
        )
        .expect("labeled continue");
    assert_eq!(result, Value::Int(8));
}

#[test]
fn labeled_break_skips_nested_loop_remainder() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let n = 0; a: { for (let i = 0; i < 3; i++) { n++; if (i == 1) break a; } n = 99; } n;",
        )
        .expect("labeled block around loop");
    assert_eq!(result, Value::Int(2));
}
