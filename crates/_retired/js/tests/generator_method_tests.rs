use megi_js::vm::{Value, Vm};

#[test]
fn object_generator_method_is_callable() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const o = { *gen() { return 7; } }; o.gen();")
        .expect("object generator method");
    assert_eq!(result, Value::Int(7));
}

#[test]
fn object_computed_generator_method_uses_computed_key() {
    let mut vm = Vm::new();
    let result = vm
        .eval("let k = 'ping'; const o = { *[k]() { return 9; } }; o.ping();")
        .expect("computed object generator method");
    assert_eq!(result, Value::Int(9));
}

#[test]
fn object_generator_method_accepts_parameters_and_yield() {
    let mut vm = Vm::new();
    let result = vm
        .eval("const o = { *gen(a, ...rest) { yield a; return rest.length; } }; o.gen(1, 2, 3);")
        .expect("generator method with parameters and yield");
    assert_eq!(result, Value::Int(2));
}
