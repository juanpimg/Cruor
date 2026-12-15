use megi_js::vm::{Value, Vm};

#[test]
fn class_can_extend_native_error_constructors() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "class MyError extends TypeError { \
                 constructor(message) { super(message); this.name = 'MyError'; } \
             } \
             const error = new MyError('boom'); \
             error.name + ':' + error.message + ':' + (error instanceof MyError) + ':' + (error instanceof TypeError);",
        )
        .expect("class extends TypeError");
    assert_eq!(result, Value::Str(vm.heap.intern("MyError:boom:true:true")));
}

#[test]
fn default_derived_constructor_forwards_arguments_to_native_error() {
    let mut vm = Vm::new();
    let result = vm
        .eval("class MyRangeError extends RangeError {}; new MyRangeError('bad').message;")
        .expect("class extends RangeError");
    assert_eq!(result, Value::Str(vm.heap.intern("bad")));
}

#[test]
fn native_error_super_accepts_spread_arguments() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "class WrappedError extends Error { \
                 constructor(...args) { super(...args); this.tag = 'wrapped'; } \
             } \
             const error = new WrappedError('message'); \
             error.tag + ':' + error.message + ':' + (error instanceof WrappedError);",
        )
        .expect("spread super in native error subclass");
    assert_eq!(result, Value::Str(vm.heap.intern("wrapped:message:true")));
}

#[test]
fn class_extends_native_error_with_formatter_apply_in_constructor() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "const errors = {}; \
             function define(code, formatter, base) { \
                 errors[code] = class extends base { \
                     constructor() { \
                         super(); \
                         Object.defineProperty(this, 'message', { \
                             value: formatter.apply(this, arguments), \
                             writable: true, \
                             configurable: true, \
                         }); \
                     } \
                 }; \
             } \
             define('ERR_TEST', function(kind) { return 'bad ' + kind; }, RangeError); \
             const error = new errors.ERR_TEST('oops'); \
             error.message;",
        )
        .expect("class extending RangeError with apply formatter");
    assert_eq!(result, Value::Str(vm.heap.intern("bad oops")));
}

#[test]
fn private_class_methods_and_fields_use_hash_properties() {
    // ES2022 §15.7: private names are scoped to the class body; the VM
    // lowers them to hash-prefixed property keys.
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "class Box { \
                 #value; \
                 constructor(v) { this.#value = v; } \
                 #double() { return this.#value * 2; } \
                 value() { return this.#double(); } \
             } \
             new Box(21).value();",
        )
        .expect("private class members");
    assert_eq!(result, Value::Int(42));
}
