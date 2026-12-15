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

#[test]
fn logical_assignments_short_circuit_and_evaluate_target_once() {
    let mut vm = Vm::new();
    let values = vm
        .eval(
            "let a = 0; a ||= 5; \
             let b = 1; b ||= 7; \
             let c = 0; c &&= 9; \
             let d = 2; d &&= 4; \
             let e = null; e ??= 6; \
             let f = 0; f ??= 8; \
             [a, b, c, d, e, f].join(',')",
        )
        .expect("logical assignments");
    assert_eq!(values.format(&vm.heap), "5,1,0,4,6,0");

    let side_effects = vm
        .eval(
            "let log = []; \
             let o = { _v: 0, get x() { log.push('get'); return this._v; }, \
                       set x(v) { log.push('set'); this._v = v; } }; \
             o.x ||= 5; \
             let p = { get x() { log.push('get2'); return 1; }, \
                       set x(v) { log.push('set2'); } }; \
             p.x ??= 9; \
             log.join(',') + ':' + o._v",
        )
        .expect("logical assignment side effects");
    assert_eq!(side_effects.format(&vm.heap), "get,set,get2:5");
}
