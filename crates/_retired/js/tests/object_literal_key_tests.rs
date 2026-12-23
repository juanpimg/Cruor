//! Numeric property names in object literals (ECMA-262 §12.2.1).

use megi_js::vm::{Value, Vm};

#[test]
fn numeric_property_keys_are_canonical_strings() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let o = {16: 'shift', 224: 'meta'}; o['16'] + o[224];")
        .expect("numeric object literal keys");
    assert_eq!(
        result,
        Value::Str(vm.heap.intern("shiftmeta")),
        "numeric keys should be converted to decimal strings"
    );
}

#[test]
fn fractional_property_keys_round_trip_through_member_access() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let o = {1.5: 'half'}; o[1.5] + o['1.5'];")
        .expect("fractional object literal key");
    assert_eq!(result, Value::Str(vm.heap.intern("halfhalf")));
}
