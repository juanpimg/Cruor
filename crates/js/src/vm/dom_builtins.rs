//! ECMAScript builtins the native VM needs for the WPT component fixtures.
//!
//! These are dispatched from `native_func_prop` (the property lives on a
//! built-in constructor) and implemented here as host natives so no engine
//! builtin table has to grow.

use super::Vm;
use super::heap::Heap;
use super::value::{ObjId, Value};

/// Native id for `Array.from` (ECMA-262 §23.1.2.1).
pub(super) const ID_ARRAY_FROM: u16 = 991;

/// Completes the `Array` namespace installed by the VM: `Array.from` and the
/// fact that `Array.prototype` is itself an Array exotic object
/// (ECMA-262 §23.1.3), so `Array.prototype.slice.call(...)` resolves.
pub(super) fn install_array_extras(heap: &mut Heap, global_obj: ObjId) {
    let array_key = heap.intern("Array");
    let Some((Value::Obj(array_obj), _)) = heap.get_prop(global_obj, array_key) else {
        return;
    };
    let from_key = heap.intern("from");
    heap.set_prop(array_obj, from_key, Value::NativeFunc(ID_ARRAY_FROM));
    let prototype_key = heap.intern("prototype");
    if let Some((Value::Obj(proto), _)) = heap.get_prop(array_obj, prototype_key)
        && let Some(object) = heap.object_mut(proto)
        && object.array_elements.is_none()
    {
        object.array_elements = Some(Vec::new());
    }
}

/// Dispatches the ids owned by this module.
pub(super) fn handle_builtin(id: u16, args: &[Value], vm: &mut Vm) -> Value {
    match id {
        ID_ARRAY_FROM => array_from(args, vm),
        _ => Value::Undefined,
    }
}

/// `Array.from(items[, mapfn])` for arrays, array-likes and strings.
fn array_from(args: &[Value], vm: &mut Vm) -> Value {
    let source = args.first().copied().unwrap_or(Value::Undefined);
    let mut items: Vec<Value> = Vec::new();
    match source {
        Value::Obj(obj) => {
            if let Some(elements) = vm.heap.array_elements(obj) {
                items.extend_from_slice(elements);
            } else if let Some(iter_items) = drive_iterator(vm, source) {
                items = iter_items;
            } else {
                let len = length_of(obj, vm);
                for index in 0..len {
                    items.push(vm.heap.get_index(obj, Value::Int(index as i32)));
                }
            }
        }
        Value::Str(sid) => {
            let text = vm.heap.get_str(sid);
            for ch in text.chars() {
                let mut buffer = [0_u8; 4];
                let piece = ch.encode_utf8(&mut buffer).to_owned();
                let id = vm.heap.intern(&piece);
                items.push(Value::Str(id));
            }
        }
        _ => {}
    }
    if let Some(Value::Func(func)) = args.get(1).copied() {
        for (index, item) in items.iter_mut().enumerate() {
            *item = vm.call_callback_with_this(
                func,
                Value::Undefined,
                vec![*item, Value::Int(index as i32)],
            );
        }
    }
    Value::Obj(vm.heap.alloc_array(items))
}

/// Drives the `@@iterator` protocol (ECMA-262 §23.1.3.2): calls the
/// `__megiIterator` method and drains `next()` (bounded). Returns `None`
/// when the source exposes no callable iterator method.
fn drive_iterator(vm: &mut Vm, source: Value) -> Option<Vec<Value>> {
    // Use the VM's own GetIterator/IteratorNext (the path spread takes) so
    // Array.from and [...x] agree on every iterable.
    if let Ok(record) = vm.get_iterator(source) {
        let mut items = Vec::new();
        for _ in 0..1_000_000 {
            let Ok((value, done)) = vm.iterator_next(record) else {
                return Some(items);
            };
            if done {
                break;
            }
            items.push(value);
        }
        return Some(items);
    }
    let Value::Obj(obj) = source else {
        return None;
    };
    let iterator = match vm.heap.find_prop_name(obj, "__megiIterator") {
        Some(Value::Func(func)) => vm.call_callback_with_this(func, source, Vec::new()),
        Some(Value::NativeFunc(id)) => vm.call_native(id, source, 0, 0),
        // Already an iterator: drive its own next() (ECMA-262 GetIterator
        // returns the object itself when @@iterator is absent but next is).
        _ => source,
    };
    if vm.last_error.is_some() {
        return Some(Vec::new());
    }
    let Value::Obj(iter_obj) = iterator else {
        return Some(Vec::new());
    };
    let next_key = vm.heap.intern("next");
    let next = vm.heap.get_prop(iter_obj, next_key).map(|(v, _)| v)?;
    if !matches!(next, Value::Func(_) | Value::NativeFunc(_)) {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    for _ in 0..1_000_000 {
        let step = match next {
            Value::Func(func) => vm.call_callback_with_this(func, iterator, Vec::new()),
            Value::NativeFunc(id) => vm.call_native(id, iterator, 0, 0),
            _ => break,
        };
        if vm.last_error.is_some() {
            break;
        }
        let Value::Obj(step_obj) = step else {
            break;
        };
        let done_key = vm.heap.intern("done");
        let done = vm
            .heap
            .get_prop(step_obj, done_key)
            .is_some_and(|(v, _)| v.to_bool(&vm.heap));
        if done {
            break;
        }
        let value_key = vm.heap.intern("value");
        let value = vm
            .heap
            .get_prop(step_obj, value_key)
            .map_or(Value::Undefined, |(v, _)| v);
        items.push(value);
    }
    Some(items)
}

fn length_of(obj: ObjId, vm: &mut Vm) -> usize {
    let key = vm.heap.intern("length");
    vm.heap.get_prop(obj, key).map_or(0, |(value, _)| {
        let len = value.to_f64(&vm.heap);
        if len.is_finite() && len > 0.0 {
            len.min(1_000_000.0) as usize
        } else {
            0
        }
    })
}
