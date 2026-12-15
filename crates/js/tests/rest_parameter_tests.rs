//! ES2015 rest parameters (ECMA-262 §14.1) bind remaining arguments to an array.

use megi_js::vm::{Value, Vm};

#[test]
fn function_rest_parameter_collects_trailing_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f(a, ...rest) { return a + ':' + rest.join(','); } f(1, 2, 3, 4);")
        .expect("rest parameter in function declaration");
    assert_eq!(result.format(&vm.heap), "1:2,3,4");
}

#[test]
fn arrow_rest_parameter_collects_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const g = (...xs) => xs.length; g(1, 2, 3);")
        .expect("rest parameter in arrow function");
    assert_eq!(result, Value::Int(3));
}

#[test]
fn rest_parameter_is_visible_to_closures() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f(...xs) { return (() => xs.join('-')); } f(1, 2, 3)();")
        .expect("rest parameter captured by closure");
    assert_eq!(result.format(&vm.heap), "1-2-3");
}

#[test]
fn rest_parameter_after_default_receives_only_remaining_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function f(a = 5, ...rest) { return a + ':' + rest.length; } f(undefined, 1, 2);")
        .expect("rest parameter after default parameter");
    assert_eq!(result.format(&vm.heap), "5:2");
}

#[test]
fn for_in_const_shadow_restores_rest_parameter() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function r(e, ...n) { var t = {}; for (const n in e) t[n] = e[n]; return n.length + ':' + Object.keys(t).join(','); } r({a: 1, b: 2}, 10, 20);")
        .expect("rest parameter must survive a shadowing for-in const loop");
    assert_eq!(result.format(&vm.heap), "2:a,b");
}

#[test]
fn for_in_const_shadow_restores_rest_parameter_with_callback() {
    let mut vm = Vm::new();
    let result = vm
        .eval("function r(e, ...n) { var t = {}; for (const n in e) t[n] = e[n]; return n.forEach(function (e) { for (const n in e) t[n] = e[n]; }), n.length; } r({a: 1, b: 2}, 10, 20);")
        .expect("rest parameter must survive shadowing loops with a nested callback");
    assert_eq!(result, Value::Int(2));
}

#[test]
fn default_parameters_accept_strings_globals_and_earlier_parameters() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "var registry = 'custom'; function f(a = 'copy', b = registry, c = a + '!') { return [a, b, c].join(':'); } f();",
        )
        .expect("non-numeric default parameter expressions");
    assert_eq!(result.format(&vm.heap), "copy:custom:copy!");
}
