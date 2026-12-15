//! ECMA-262 §20.1.3.6 `Object.prototype.toString` tag selection.

use super::exec::Vm;
use super::value::Value;

/// Computes `[object Type]` for `this_val`, matching the builtin tags used by
/// common feature-detection code (`Object.prototype.toString.call(value)`).
pub(super) fn object_to_string(vm: &mut Vm, this_val: Value) -> Value {
    let tag = match this_val {
        Value::Undefined => "Undefined",
        Value::Null => "Null",
        Value::Bool(_) => "Boolean",
        Value::Int(_) | Value::Num(_) => "Number",
        Value::Str(_) => "String",
        Value::Func(_) | Value::NativeFunc(_) => "Function",
        Value::Accessor(_) => "Undefined",
        Value::Obj(oid) => {
            if vm.heap.array_elements(oid).is_some() {
                "Array"
            } else if vm.heap.find_prop_name(oid, "__megiBigInt").is_some()
                || vm.heap.find_prop_name(oid, "__bigintWrapper").is_some()
            {
                "BigInt"
            } else {
                "Object"
            }
        }
    };
    let text = format!("[object {tag}]");
    Value::Str(vm.heap.intern(&text))
}
