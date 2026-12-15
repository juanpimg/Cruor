//! Regex-vs-division disambiguation after control-flow parentheses
//! (ECMA-262 §12.9 statement context and §12.9.5 RegularExpressionLiteral).

use megi_js::vm::{Value, Vm};

#[test]
fn regex_literal_can_start_the_body_of_an_if_statement() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let n = 0; if (true) /x/.test('x') && n++; n;")
        .expect("regex literal body after if condition");
    assert_eq!(result, Value::Int(1));
}

#[test]
fn division_after_parenthesized_expression_still_works() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a = 6; (a + 2) / 2;")
        .expect("division after parenthesized expression");
    assert_eq!(result, Value::Int(4));
}
