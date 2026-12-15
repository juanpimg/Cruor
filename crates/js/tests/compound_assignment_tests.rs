//! Compound assignment operators from ECMA-262 §12.15.4, including shifts,
//! unsigned shift and exponentiation.

use megi_js::vm::{Value, Vm};

#[test]
fn shift_compound_assignments() {
    let mut vm = Vm::new();
    assert_eq!(
        vm.eval("let n = 8; n >>= 1; n;")
            .expect("right shift assignment"),
        Value::Int(4)
    );
    assert_eq!(
        vm.eval("let n = 1; n <<= 3; n;")
            .expect("left shift assignment"),
        Value::Int(8)
    );
    assert_eq!(
        vm.eval("let n = -1; n >>>= 28; n;")
            .expect("unsigned right shift assignment"),
        Value::Int(15)
    );
}

#[test]
fn exponentiation_compound_assignment() {
    let mut vm = Vm::new();
    assert_eq!(
        vm.eval("let n = 2; n **= 3; n;")
            .expect("exponentiation assignment"),
        Value::Int(8)
    );
}
