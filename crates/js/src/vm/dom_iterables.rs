//! Indexed iterators for array-like DOM interfaces (WebIDL 3.7.9).
//!
//! An interface with an indexed getter gets %Symbol.iterator% =
//! %Array.prototype.values%. Our DOM collections are not Arrays, so a small
//! iterator object walks `0..length` through [`Vm::indexed_value`], which
//! honours the style/dataset routing and `item(index)` getters.

use super::Vm;
use super::dom_host_state::prop_by_name;
use super::value::{ObjId, Value};

fn set(vm: &mut Vm, obj: ObjId, name: &str, value: Value) {
    let key = vm.heap.intern(name);
    vm.heap.set_prop(obj, key, value);
}

fn done(vm: &mut Vm) -> Value {
    let result = vm.heap.alloc_object(None);
    set(vm, result, "value", Value::Undefined);
    set(vm, result, "done", Value::Bool(true));
    Value::Obj(result)
}

/// Handles ids 1233 (create the iterator for `this`) and 1234 (`next`).
pub(super) fn indexed_iterator(id: u16, this_val: Value, vm: &mut Vm) -> Value {
    if id == 1233 {
        let Value::Obj(target) = this_val else {
            return Value::Undefined;
        };
        let iter = vm.heap.alloc_object(None);
        set(vm, iter, "__iterTarget", Value::Obj(target));
        set(vm, iter, "__iterIndex", Value::Int(0));
        set(vm, iter, "next", Value::NativeFunc(1234));
        return Value::Obj(iter);
    }
    let Value::Obj(iter) = this_val else {
        return Value::Undefined;
    };
    let target = prop_by_name(iter, "__iterTarget", &vm.heap).unwrap_or(Value::Undefined);
    let index = prop_by_name(iter, "__iterIndex", &vm.heap).map_or(0, |v| v.to_i32(&vm.heap));
    let Value::Obj(target) = target else {
        return done(vm);
    };
    let length = match vm.get_prop_value(Value::Obj(target), "length") {
        Ok(value) => value.to_i32(&vm.heap),
        Err(_) => return done(vm),
    };
    if index >= length {
        return done(vm);
    }
    set(vm, iter, "__iterIndex", Value::Int(index + 1));
    let value = vm.indexed_value(target, Value::Int(index));
    let result = vm.heap.alloc_object(None);
    set(vm, result, "value", value);
    set(vm, result, "done", Value::Bool(false));
    Value::Obj(result)
}
