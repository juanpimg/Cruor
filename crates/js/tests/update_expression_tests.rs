//! Prefix update expressions (ECMA-262 §12.4) must not absorb a following
//! relational operator into their operand.

use megi_js::vm::{Value, Vm};

#[test]
fn prefix_increment_stops_before_less_than() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let s = 0, seen = []; while (++s < 3) seen.push(s); seen.join(',') == '1,2';")
        .expect("prefix increment in a relational comparison");
    assert_eq!(result, Value::Bool(true));
}

#[test]
fn prefix_decrement_stops_before_greater_than() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let n = 3, count = 0; while (--n > 0) count += 1; count;")
        .expect("prefix decrement in a relational comparison");
    assert_eq!(result, Value::Int(2));
}
