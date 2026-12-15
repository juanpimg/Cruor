//! Builtins exercised by real documentation scripts: String.prototype.toString
//! (ECMA-262 §22.1.3.28) and Object.freeze / Object.isFrozen (§20.1.2.6/§20.1.2.12).

use megi_js::vm::{Value, Vm};

#[test]
fn string_primitive_exposes_to_string_and_value_of() {
    let mut vm = Vm::new();
    let result = vm
        .eval("'abc'.toString() + ':' + 'xyz'.valueOf();")
        .expect("String.prototype.toString/valueOf");
    assert_eq!(result.format(&vm.heap), "abc:xyz");
}

#[test]
fn object_freeze_returns_same_object_and_marks_it_frozen() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const o = { a: 1 }; Object.freeze(o) === o;")
        .expect("Object.freeze returns its argument");
    assert_eq!(result, Value::Bool(true));
}

#[test]
fn object_is_frozen_detects_frozen_and_mutable_objects() {
    let mut vm = Vm::new();
    let result = vm
        .eval("Object.isFrozen(Object.freeze({ a: 1 })) + ':' + Object.isFrozen({ a: 1 });")
        .expect("Object.isFrozen");
    assert_eq!(result.format(&vm.heap), "true:false");
}

#[test]
fn frozen_object_ignores_property_writes() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const o = Object.freeze({ a: 1 }); o.a = 2; o.b = 3; o.a + ':' + o.b;")
        .expect("frozen assignment ignored");
    assert_eq!(result.format(&vm.heap), "1:undefined");
}

#[test]
fn object_prototype_to_string_tags_common_values() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "[\
                Object.prototype.toString.call(null), \
                Object.prototype.toString.call(undefined), \
                Object.prototype.toString.call(true), \
                Object.prototype.toString.call(1), \
                Object.prototype.toString.call('x'), \
                Object.prototype.toString.call([]), \
                Object.prototype.toString.call({}), \
                Object.prototype.toString.call(function () {})\
            ].join('|');",
        )
        .expect("Object.prototype.toString");
    assert_eq!(
        result.format(&vm.heap),
        "[object Null]|[object Undefined]|[object Boolean]|[object Number]|[object String]|[object Array]|[object Object]|[object Function]"
    );
}

#[test]
fn string_from_code_point_encodes_code_points_and_rejects_invalid_values() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let invalid = []; \
             for (const value of [-1, 1.5, 0x110000, Infinity, NaN]) { \
                 try { String.fromCodePoint(value); } catch (e) { invalid.push(e.name); } \
             } \
             String.fromCodePoint(65, 0x1F600) + ':' + String.fromCodePoint(0x1F600).length \
                 + '|' + invalid.join(',');",
        )
        .expect("String.fromCodePoint (ECMA-262 §21.1.2.2)");
    assert_eq!(
        result.format(&vm.heap),
        "A😀:2|RangeError,RangeError,RangeError,RangeError,RangeError"
    );
}

#[test]
fn string_substr_takes_start_and_length() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "'abcdef'.substr(1, 3) + '|' + 'abcdef'.substr(-2) + '|' \
             + 'abcdef'.substr(2, 0) + '|' + 'abcdef'.substr(-10, 2);",
        )
        .expect("String.prototype.substr (ECMA-262 Annex B.2.3.1)");
    assert_eq!(result.format(&vm.heap), "bcd|ef||ab");
}
