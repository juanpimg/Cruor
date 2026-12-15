use megi_js::vm::{Value, Vm};

#[test]
fn computed_member_call_binds_receiver_as_this() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let obj = { value: 41, get: function () { return this.value + 1; } }; \
             let key = 'get'; obj[key]();",
        )
        .expect("computed method call receiver");
    assert_eq!(result, Value::Int(42));
}

#[test]
fn computed_member_call_works_with_data_view_methods() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let b = new ArrayBuffer(4); let d = new DataView(b); \
             let set = 'setUint16'; let get = 'getUint16'; \
             d[set](0, 0x1234); d[get](0).toString(16);",
        )
        .expect("computed DataView method call");
    assert_eq!(result, Value::Str(vm.heap.intern("1234")));
}

#[test]
fn nested_computed_member_calls_keep_each_receiver() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "let obj = { n: 7, read: function () { return this['value'](); }, \
             value: function () { return this.n; } }; obj['read']();",
        )
        .expect("nested computed method calls");
    assert_eq!(result, Value::Int(7));
}
