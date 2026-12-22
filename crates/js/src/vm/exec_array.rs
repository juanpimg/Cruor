//! `Array.prototype` subset for the native VM (M-JS3).
//!
//! Arrays are dense `Vec<Value>` arenas (`Heap::alloc_array`). The methods here
//! read and mutate that backing storage directly; none of them needs to call a
//! JavaScript callback, so they can run entirely inside `call_native` without a
//! nested VM frame. Methods that need callbacks (`map`, `filter`, `forEach`,
//! `reduce`) are deliberately out of scope until the VM supports reentrant calls.

use super::heap::Heap;
use super::value::Value;

/// Native function ids installed as own properties of `Array.prototype`
/// (ECMA-262 §23.1.3). `Format`/`isArray` are not included because they are
/// either inherited from `Object.prototype` or static on the constructor.
pub(super) const ARRAY_PROTOTYPE_METHODS: &[(&str, u16)] = &[
    ("push", 10),
    ("pop", 28),
    ("shift", 29),
    ("join", 30),
    ("indexOf", 31),
    ("includes", 32),
    ("slice", 33),
    ("reverse", 34),
    ("concat", 35),
    ("toString", 36),
    ("map", 48),
    ("filter", 49),
    ("forEach", 50),
    ("reduce", 51),
    ("reduceRight", 123),
    ("every", 77),
    ("some", 78),
    ("find", 79),
    ("findIndex", 80),
    ("flat", 119),
    ("fill", 120),
    ("unshift", 121),
    ("lastIndexOf", 122),
    ("sort", 107),
    // NodeList compatibility: NodeList results are arrays here, and WebIDL
    // NodeList exposes item(index) (HTML 2.7.2).
    ("item", 1231),
];

/// Native function id for an array method name. `exec_get_prop` uses this
/// before the inline cache so direct array receivers still resolve methods
/// that are installed on `Array.prototype` for inherited receivers.
pub(super) fn array_method(name: &str) -> Option<u16> {
    // `Object.prototype.hasOwnProperty`, reachable when the receiver is an
    // array. Id 37 is `JSON.parse`'s native id: `array_builtin` only acts on it
    // for array receivers, and `JSON.parse` is never invoked with an array as
    // `this`.
    if name == "hasOwnProperty" {
        return Some(37);
    }
    if name == "__megiIterator" {
        // %Symbol.iterator% for every array receiver, including the ones
        // allocated by the host (querySelectorAll, children, ...) whose
        // prototype is not the realm's Array.prototype.
        return Some(1233);
    }
    ARRAY_PROTOTYPE_METHODS
        .iter()
        .find(|(method, _)| *method == name)
        .map(|(_, id)| *id)
}

/// `ToString` for an array element: ES `Array.prototype.join` turns `null` and
/// `undefined` into empty strings, unlike the generic `Value::format`.
fn join_part_units(value: Value, heap: &Heap) -> Vec<u16> {
    match value {
        Value::Undefined | Value::Null => Vec::new(),
        other => other.format_units(heap),
    }
}

fn resolve_index(value: i32, len: usize) -> usize {
    if value < 0 {
        (len as i64 + i64::from(value)).max(0) as usize
    } else {
        (value as usize).min(len)
    }
}

pub(super) fn array_builtin(id: u16, this_val: Value, args: &[Value], heap: &mut Heap) -> Value {
    let Value::Obj(oid) = this_val else {
        return Value::Undefined;
    };
    if id == 1231 {
        // NodeList.item (HTML 2.7.2): element or null (negative is null).
        let raw = args.first().map_or(0, |v| v.to_i32(heap));
        if raw < 0 {
            return Value::Null;
        }
        return heap
            .array_like_elements(oid)
            .and_then(|elements| elements.get(raw as usize).copied())
            .unwrap_or(Value::Null);
    }
    if heap.array_like_elements(oid).is_none() && heap.array_elements(oid).is_none() {
        return Value::Undefined;
    }

    match id {
        // Array.prototype.pop
        28 => heap
            .array_elements_mut(oid)
            .and_then(Vec::pop)
            .unwrap_or(Value::Undefined),
        // Array.prototype.shift
        29 => match heap.array_elements_mut(oid) {
            Some(elems) if !elems.is_empty() => elems.remove(0),
            _ => Value::Undefined,
        },
        // Array.prototype.join / toString
        30 | 36 => {
            let separator: Vec<u16> = if id == 30 {
                match args.first().copied() {
                    None | Some(Value::Undefined | Value::Null) => vec![44],
                    Some(Value::Str(sid)) => heap.get_units(sid).to_vec(),
                    Some(other) => other.format_units(heap),
                }
            } else {
                vec![44]
            };
            let parts: Vec<Vec<u16>> = heap
                .array_like_elements(oid)
                .unwrap_or(&[])
                .iter()
                .map(|&v| join_part_units(v, heap))
                .collect();
            let mut joined: Vec<u16> = Vec::new();
            for (i, part) in parts.iter().enumerate() {
                if i > 0 {
                    joined.extend_from_slice(&separator);
                }
                joined.extend_from_slice(part);
            }
            Value::Str(heap.intern_units(&joined))
        }
        // Array.prototype.indexOf
        31 => {
            let needle = args.first().copied().unwrap_or(Value::Undefined);
            heap.array_like_elements(oid)
                .unwrap_or(&[])
                .iter()
                .position(|&v| v.strict_eq(needle))
                .map_or(Value::Int(-1), |i| Value::Int(i as i32))
        }
        // Array.prototype.includes
        32 => {
            let needle = args.first().copied().unwrap_or(Value::Undefined);
            Value::Bool(
                heap.array_like_elements(oid)
                    .unwrap_or(&[])
                    .iter()
                    .any(|&v| v.strict_eq(needle)),
            )
        }
        // Array.prototype.slice: negative indices count from the end.
        33 => {
            let start = args.first().map_or(0, |v| v.to_i32(heap));
            let end = args.get(1).map(|v| v.to_i32(heap));
            let copied = {
                let elems = heap.array_like_elements(oid).unwrap_or(&[]);
                let len = elems.len();
                let start = resolve_index(start, len);
                let end = end.map_or(len, |v| resolve_index(v, len));
                if end > start {
                    elems[start..end].to_vec()
                } else {
                    Vec::new()
                }
            };
            Value::Obj(heap.alloc_array(copied))
        }
        // Array.prototype.reverse, in place.
        34 => {
            if let Some(elements) = heap.array_elements_mut(oid) {
                elements.reverse();
            }
            this_val
        }
        // Array.prototype.concat: spread array arguments, append other values.
        35 => {
            let mut copied = heap.array_like_elements(oid).unwrap_or(&[]).to_vec();
            for &arg in args {
                match arg {
                    Value::Obj(other) => {
                        if let Some(elems) = heap.array_elements(other) {
                            copied.extend_from_slice(elems);
                        } else {
                            copied.push(arg);
                        }
                    }
                    other => copied.push(other),
                }
            }
            Value::Obj(heap.alloc_array(copied))
        }
        // Array.prototype.flat with a single-level depth (the common case).
        119 => {
            let mut out = Vec::new();
            if let Value::Obj(id) = this_val
                && let Some(values) = heap.array_like_elements(id)
            {
                for value in values.iter().copied() {
                    if let Value::Obj(inner) = value
                        && let Some(nested) = heap.array_elements(inner)
                    {
                        out.extend(nested.iter().copied());
                    } else {
                        out.push(value);
                    }
                }
            }
            Value::Obj(heap.alloc_array(out))
        }
        120 => {
            let fill = args.first().copied().unwrap_or(Value::Undefined);
            if let Value::Obj(id) = this_val
                && let Some(values) = heap.object_mut(id)
                && let Some(elements) = values.array_elements.as_mut()
            {
                for value in elements.iter_mut() {
                    *value = fill;
                }
            }
            this_val
        }
        121 => {
            let Value::Obj(id) = this_val else {
                return Value::Undefined;
            };
            let Some(mut values) = heap.array_elements(id).map(<[Value]>::to_vec) else {
                return Value::Undefined;
            };
            for (offset, value) in args.iter().copied().enumerate() {
                values.insert(offset, value);
            }
            let len = values.len() as i32;
            if let Some(obj) = heap.object_mut(id) {
                obj.array_elements = Some(values);
            }
            Value::Int(len)
        }
        122 => {
            let needle = args.first().copied().unwrap_or(Value::Undefined);
            let found = match this_val {
                Value::Obj(id) => heap
                    .array_like_elements(id)
                    .and_then(|values| values.iter().rposition(|v| v.strict_eq(needle))),
                _ => None,
            };
            Value::Int(found.map_or(-1, |i| i as i32))
        }
        // Object.prototype.hasOwnProperty (§20.1.3.2) with an array receiver:
        // dense indices, `length` and named slots are own; the prototype chain
        // is not consulted.
        37 => {
            let key = args.first().copied().unwrap_or(Value::Undefined);
            let key_text = match key {
                Value::Str(sid) => heap.get_str(sid),
                other => other.format(heap),
            };
            let own = if key_text == "length" {
                true
            } else if let Ok(index) = key_text.parse::<u32>() {
                index.to_string() == key_text
                    && heap
                        .array_elements(oid)
                        .is_some_and(|elements| (index as usize) < elements.len())
            } else {
                let key_id = heap.intern(&key_text);
                heap.object(oid)
                    .is_some_and(|object| heap.shape(object.shape).owns(key_id))
            };
            Value::Bool(own)
        }
        _ => Value::Undefined,
    }
}

/// Dispatches callback-taking array methods (ids 48–51). These need a `Vm`
/// reference because they call user functions synchronously via
/// [`crate::vm::Vm::call_callback`].
/// Invokes a JS or native callback with explicit `this` (ECMA-262 array
/// methods accept any callable, e.g. `[true].every(Boolean)`).
pub(super) fn call_any(
    vm: &mut super::exec::Vm,
    callee: Value,
    this_val: Value,
    call_args: Vec<Value>,
) -> Value {
    match callee {
        Value::Func(func) => vm.call_callback_with_this(func, this_val, call_args),
        Value::NativeFunc(id) => {
            let begin = vm.regs.len();
            vm.regs.extend_from_slice(&call_args);
            let result = vm.call_native(id, this_val, begin, call_args.len());
            vm.regs.truncate(begin);
            result
        }
        _ => Value::Undefined,
    }
}

pub(super) fn array_callback_builtin(
    id: u16,
    this_val: Value,
    args: Vec<Value>,
    vm: &mut super::exec::Vm,
) -> Value {
    let Value::Obj(array_id) = this_val else {
        return Value::Undefined;
    };
    let mut elements: Vec<Value> = vm
        .heap
        .array_like_elements(array_id)
        .unwrap_or(&[])
        .to_vec();
    if vm.heap.array_elements(array_id).is_none() {
        // Generic Array.prototype methods (ECMA-262 23.1.3.18): for any
        // other array-like, read LengthOfArrayLike then Get(O, k), so DOM
        // collections with indexed getters work under .call.
        let length = match vm.get_prop_value(Value::Obj(array_id), "length") {
            Ok(value) => value.to_i32(&vm.heap).max(0) as usize,
            Err(_) => 0,
        };
        elements.clear();
        for index in 0..length {
            elements.push(vm.indexed_value(array_id, Value::Int(index as i32)));
        }
    }
    if id == 107 {
        let comparator = args.first().copied();
        super::exec_array_sort::stable_sort_values(vm, &mut elements, comparator);
        if let Some(slots) = vm.heap.array_elements_mut(array_id) {
            *slots = elements;
        }
        return Value::Obj(array_id);
    }
    let callee = args.first().copied().unwrap_or(Value::Undefined);
    if !matches!(callee, Value::Func(_) | Value::NativeFunc(_)) {
        return Value::Undefined;
    }
    // ECMA-262 §22.1.3: map/filter/forEach bind the callback's `this` to
    // the optional thisArg (second argument); absent, it stays undefined.
    let callback_this = args.get(1).copied().unwrap_or(Value::Undefined);
    match id {
        48 => {
            let mut out = Vec::with_capacity(elements.len());
            for (index, value) in elements.into_iter().enumerate() {
                out.push(call_any(
                    vm,
                    callee,
                    callback_this,
                    vec![value, Value::Int(index as i32), this_val],
                ));
            }
            Value::Obj(vm.heap.alloc_array(out))
        }
        49 => {
            let mut out = Vec::new();
            for (index, value) in elements.into_iter().enumerate() {
                let keep = call_any(
                    vm,
                    callee,
                    callback_this,
                    vec![value, Value::Int(index as i32), this_val],
                );
                if keep.to_bool(&vm.heap) {
                    out.push(value);
                }
            }
            Value::Obj(vm.heap.alloc_array(out))
        }
        50 => {
            for (index, value) in elements.into_iter().enumerate() {
                call_any(
                    vm,
                    callee,
                    callback_this,
                    vec![value, Value::Int(index as i32), this_val],
                );
            }
            Value::Undefined
        }
        51 => {
            let mut iter = elements.into_iter().enumerate();
            let mut acc = match args.get(1).copied() {
                Some(initial) => initial,
                None => {
                    let Some((_, first)) = iter.next() else {
                        return Value::Undefined;
                    };
                    first
                }
            };
            for (index, value) in iter {
                acc = call_any(
                    vm,
                    callee,
                    Value::Undefined,
                    vec![acc, value, Value::Int(index as i32), this_val],
                );
            }
            acc
        }
        123 => {
            let mut iter = elements.into_iter().enumerate().rev();
            let mut acc = match args.get(1).copied() {
                Some(initial) => initial,
                None => {
                    let Some((_, first)) = iter.next() else {
                        return Value::Undefined;
                    };
                    first
                }
            };
            for (index, value) in iter {
                acc = call_any(
                    vm,
                    callee,
                    Value::Undefined,
                    vec![acc, value, Value::Int(index as i32), this_val],
                );
            }
            acc
        }
        77 => Value::Bool(elements.iter().enumerate().all(|(index, &value)| {
            call_any(
                vm,
                callee,
                callback_this,
                vec![value, Value::Int(index as i32), this_val],
            )
            .to_bool(&vm.heap)
        })),
        78 => Value::Bool(elements.iter().enumerate().any(|(index, &value)| {
            call_any(
                vm,
                callee,
                callback_this,
                vec![value, Value::Int(index as i32), this_val],
            )
            .to_bool(&vm.heap)
        })),
        79 => {
            for (index, &value) in elements.iter().enumerate() {
                let keep = call_any(
                    vm,
                    callee,
                    callback_this,
                    vec![value, Value::Int(index as i32), this_val],
                );
                if keep.to_bool(&vm.heap) {
                    return value;
                }
            }
            Value::Undefined
        }
        80 => {
            for (index, &value) in elements.iter().enumerate() {
                let keep = call_any(
                    vm,
                    callee,
                    callback_this,
                    vec![value, Value::Int(index as i32), this_val],
                );
                if keep.to_bool(&vm.heap) {
                    return Value::Int(index as i32);
                }
            }
            Value::Int(-1)
        }

        _ => Value::Undefined,
    }
}
