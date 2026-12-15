//! Destructuring assignment expressions (ECMA-262 §13.15.5).

use megi_js::vm::{Value, Vm};

#[test]
fn object_destructuring_assignment_updates_bindings() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a = 1, b = 2; ({a, b} = {a: 10, b: 20}); a + b;")
        .expect("object destructuring assignment");
    assert_eq!(result, Value::Int(30));
}

#[test]
fn object_destructuring_assignment_supports_member_targets() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let o = {x: 0, y: 0}; ({x: o.x, y: o.y} = {x: 3, y: 4}); o.x + o.y;")
        .expect("member targets in object pattern");
    assert_eq!(result, Value::Int(7));
}

#[test]
fn array_destructuring_assignment_supports_nesting() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a = 0, b = 0, c = 0; ([a, [b, c]] = [1, [2, 3]]); a + b + c;")
        .expect("nested array destructuring assignment");
    assert_eq!(result, Value::Int(6));
}

#[test]
fn destructuring_assignment_defaults_only_for_undefined() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a = 0, b = 0; ({a = 1, b = 2} = {a: 5, b: undefined}); a + ':' + b;")
        .expect("defaults in destructuring assignment");
    assert_eq!(result, Value::Str(vm.heap.intern("5:2")));
}

#[test]
fn destructuring_assignment_returns_the_rhs_value() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a; let r = ({a} = {a: 9}); r.a === 9 && a === 9;")
        .expect("destructuring assignment result");
    assert_eq!(result, Value::Bool(true));
}

#[test]
fn array_destructuring_assignment_rest_slices() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let a = 0, rest; [a, ...rest] = [1, 2, 3]; a + ':' + rest.join(',');")
        .expect("rest in array destructuring assignment");
    assert_eq!(result, Value::Str(vm.heap.intern("1:2,3")));
}

#[test]
fn object_rest_in_binding_declaration_excludes_named_properties() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let {a, ...rest} = {a: 1, b: 2, c: 3}; \
             a + ':' + rest.b + ':' + rest.c + ':' + (rest.a === undefined)",
        )
        .expect("object rest binding declaration");
    assert_eq!(result, Value::Str(vm.heap.intern("1:2:3:true")));
}

#[test]
fn object_binding_declarations_support_defaults_and_nested_patterns() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let {a: x = 5, b = 2, nested: {c = 3} = {}} = {a: undefined}; \
             x + ':' + b + ':' + c",
        )
        .expect("binding defaults and nesting");
    assert_eq!(result, Value::Str(vm.heap.intern("5:2:3")));
}
