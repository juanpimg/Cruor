//! Minimal `Set` and `Map` collections for the native VM (M-JS3).
//!
//! The VM parser does not yet support `new`, so `Set(iterable)` is exposed as
//! a callable factory. A Set is an object with an opaque `__items` array and
//! three native methods. Equality uses `Value::strict_eq`, matching the
//! SameValueZero behaviour for the primitive values the VM can represent.

use super::heap::Heap;
use super::value::{ObjId, Value};

/// Reads a property from an object without interning the key again.
fn property(this_val: Value, name: &str, heap: &Heap) -> Option<Value> {
    let Value::Obj(id) = this_val else {
        return None;
    };
    let obj = heap.object(id)?;
    let shape = heap.shape(obj.shape);
    for &(key, slot) in &shape.props {
        if heap.get_str(key) == name {
            return obj.slots.get(slot as usize).copied();
        }
    }
    None
}

fn named_items(this_val: Value, name: &str, heap: &Heap) -> Option<ObjId> {
    match property(this_val, name, heap)? {
        Value::Obj(id) => Some(id),
        _ => None,
    }
}

fn items(this_val: Value, heap: &Heap) -> Option<ObjId> {
    named_items(this_val, "__items", heap)
}

/// Dispatches ids 81 (`Set`), 82 (`has`), 83 (`add`), 84 (`size`),
/// 1191 (`delete`), 1206 (`clear`), 1207 (`keys`/`values`) and 1208 (`entries`).
pub(super) fn set_builtin(id: u16, this_val: Value, args: &[Value], heap: &mut Heap) -> Value {
    match id {
        81 => {
            let mut unique: Vec<Value> = Vec::new();
            if let Some(Value::Obj(source)) = args.first().copied()
                && let Some(values) = heap.array_elements(source)
            {
                for value in values.iter().copied() {
                    if !unique.iter().any(|existing| existing.strict_eq(value)) {
                        unique.push(value);
                    }
                }
            }
            let array = heap.alloc_array(unique);
            let obj = heap.alloc_object(None);
            let items_key = heap.intern("__items");
            let has_key = heap.intern("has");
            let add_key = heap.intern("add");
            let size_key = heap.intern("size");
            let delete_key = heap.intern("delete");
            let clear_key = heap.intern("clear");
            let keys_key = heap.intern("keys");
            let values_key = heap.intern("values");
            let entries_key = heap.intern("entries");
            let iterator_key = heap.intern("__megiIterator");
            heap.set_prop(obj, items_key, Value::Obj(array));
            heap.set_prop(obj, has_key, Value::NativeFunc(82));
            heap.set_prop(obj, add_key, Value::NativeFunc(83));
            heap.set_prop(obj, size_key, Value::NativeFunc(84));
            heap.set_prop(obj, delete_key, Value::NativeFunc(1191));
            heap.set_prop(obj, clear_key, Value::NativeFunc(1206));
            heap.set_prop(obj, keys_key, Value::NativeFunc(1207));
            heap.set_prop(obj, values_key, Value::NativeFunc(1207));
            heap.set_prop(obj, entries_key, Value::NativeFunc(1208));
            heap.set_prop(obj, iterator_key, Value::NativeFunc(1207));
            Value::Obj(obj)
        }
        82 => {
            let Some(value) = args.first().copied() else {
                return Value::Bool(false);
            };
            let found = items(this_val, heap)
                .and_then(|id| heap.array_elements(id))
                .is_some_and(|values| values.iter().any(|existing| existing.strict_eq(value)));
            Value::Bool(found)
        }
        83 => {
            let Some(value) = args.first().copied() else {
                return this_val;
            };
            if let Some(id) = items(this_val, heap) {
                let duplicate = heap
                    .array_elements(id)
                    .is_some_and(|values| values.iter().any(|existing| existing.strict_eq(value)));
                if !duplicate
                    && let Some(obj) = heap.object_mut(id)
                    && let Some(values) = obj.array_elements.as_mut()
                {
                    values.push(value);
                }
            }
            this_val
        }
        84 => {
            let len = items(this_val, heap)
                .and_then(|id| heap.array_elements(id))
                .map_or(0, |values| values.len());
            Value::Int(len as i32)
        }
        1206 => {
            if let Some(id) = items(this_val, heap)
                && let Some(obj) = heap.object_mut(id)
                && let Some(values) = obj.array_elements.as_mut()
            {
                values.clear();
            }
            Value::Undefined
        }
        1207 | 1208 => {
            let mut result = Vec::new();
            let snapshot = items(this_val, heap)
                .and_then(|id| heap.array_elements(id))
                .map(<[Value]>::to_vec)
                .unwrap_or_default();
            for value in snapshot {
                if id == 1208 {
                    result.push(Value::Obj(heap.alloc_array(vec![value, value])));
                } else {
                    result.push(value);
                }
            }
            make_iterator(result, heap)
        }
        _ => Value::Undefined,
    }
}

/// Dispatches ids 85 (`Map`), 86 (`get`), 87 (`set`), 88 (`has`) and 89 (`size`).
pub(super) fn map_builtin(id: u16, this_val: Value, args: &[Value], heap: &mut Heap) -> Value {
    match id {
        85 => {
            let mut pairs: Vec<(Value, Value)> = Vec::new();
            if let Some(Value::Obj(source)) = args.first().copied()
                && let Some(entries) = heap.array_elements(source)
            {
                for entry in entries.iter().copied() {
                    let Value::Obj(pair_id) = entry else { continue };
                    let Some(pair) = heap.array_elements(pair_id) else {
                        continue;
                    };
                    if pair.len() < 2 {
                        continue;
                    }
                    let (key, value) = (pair[0], pair[1]);
                    if let Some(existing) = pairs.iter_mut().find(|(k, _)| k.strict_eq(key)) {
                        existing.1 = value;
                    } else {
                        pairs.push((key, value));
                    }
                }
            }
            let mut array = Vec::with_capacity(pairs.len());
            for (key, value) in pairs {
                array.push(Value::Obj(heap.alloc_array(vec![key, value])));
            }
            let entries_id = heap.alloc_array(array);
            let obj = heap.alloc_object(None);
            let entries_key = heap.intern("__entries");
            let get_key = heap.intern("get");
            let set_key = heap.intern("set");
            let has_key = heap.intern("has");
            let size_key = heap.intern("size");
            let keys_key = heap.intern("keys");
            let values_key = heap.intern("values");
            let entries_iter_key = heap.intern("entries");
            let delete_key = heap.intern("delete");
            let iterator_key = heap.intern("__megiIterator");
            heap.set_prop(obj, entries_key, Value::Obj(entries_id));
            heap.set_prop(obj, get_key, Value::NativeFunc(86));
            heap.set_prop(obj, set_key, Value::NativeFunc(87));
            heap.set_prop(obj, has_key, Value::NativeFunc(88));
            heap.set_prop(obj, size_key, Value::NativeFunc(89));
            heap.set_prop(obj, keys_key, Value::NativeFunc(1195));
            heap.set_prop(obj, values_key, Value::NativeFunc(1196));
            heap.set_prop(obj, entries_iter_key, Value::NativeFunc(1197));
            heap.set_prop(obj, delete_key, Value::NativeFunc(1198));
            heap.set_prop(obj, iterator_key, Value::NativeFunc(1197));
            Value::Obj(obj)
        }
        86 | 88 => {
            let Some(key) = args.first().copied() else {
                return if id == 86 {
                    Value::Undefined
                } else {
                    Value::Bool(false)
                };
            };
            let found = named_items(this_val, "__entries", heap)
                .and_then(|id| heap.array_elements(id))
                .and_then(|entries| {
                    entries.iter().find_map(|entry| match entry {
                        Value::Obj(pair_id) => heap.array_elements(*pair_id).and_then(|pair| {
                            pair.first()
                                .is_some_and(|k| k.strict_eq(key))
                                .then(|| pair.get(1).copied().unwrap_or(Value::Undefined))
                        }),
                        _ => None,
                    })
                });
            match id {
                86 => found.unwrap_or(Value::Undefined),
                _ => Value::Bool(found.is_some()),
            }
        }
        87 => {
            let (Some(key), Some(value)) = (args.first().copied(), args.get(1).copied()) else {
                return this_val;
            };
            if let Some(id) = named_items(this_val, "__entries", heap) {
                let existing = heap.array_elements(id).and_then(|entries| {
                    entries.iter().position(|entry| match entry {
                        Value::Obj(pair_id) => heap
                            .array_elements(*pair_id)
                            .is_some_and(|pair| pair.first().is_some_and(|k| k.strict_eq(key))),
                        _ => false,
                    })
                });
                let pair = heap.alloc_array(vec![key, value]);
                if let Some(pos) = existing
                    && let Some(obj) = heap.object_mut(id)
                    && let Some(entries) = obj.array_elements.as_mut()
                {
                    entries[pos] = Value::Obj(pair);
                } else if let Some(obj) = heap.object_mut(id)
                    && let Some(entries) = obj.array_elements.as_mut()
                {
                    entries.push(Value::Obj(pair));
                }
            }
            this_val
        }
        89 => {
            let len = named_items(this_val, "__entries", heap)
                .and_then(|id| heap.array_elements(id))
                .map_or(0, |entries| entries.len());
            Value::Int(len as i32)
        }
        1195..=1197 => {
            let mut result = Vec::new();
            if let Some(entries_id) = named_items(this_val, "__entries", heap)
                && let Some(entries) = heap.array_elements(entries_id)
            {
                for entry in entries.iter().copied() {
                    let Value::Obj(pair_id) = entry else {
                        continue;
                    };
                    let Some(pair) = heap.array_elements(pair_id) else {
                        continue;
                    };
                    match id {
                        1195 => result.extend(pair.first().copied()),
                        1196 => result.extend(pair.get(1).copied()),
                        _ => result.push(entry),
                    }
                }
            }
            make_iterator(result, heap)
        }
        1198 => {
            let Some(key) = args.first().copied() else {
                return Value::Bool(false);
            };
            let Some(id) = named_items(this_val, "__entries", heap) else {
                return Value::Bool(false);
            };
            let position = heap.array_elements(id).and_then(|entries| {
                entries.iter().position(|entry| match entry {
                    Value::Obj(pair_id) => heap
                        .array_elements(*pair_id)
                        .is_some_and(|pair| pair.first().is_some_and(|k| k.strict_eq(key))),
                    _ => false,
                })
            });
            if let Some(position) = position
                && let Some(obj) = heap.object_mut(id)
                && let Some(entries) = obj.array_elements.as_mut()
                && position < entries.len()
            {
                entries.remove(position);
                return Value::Bool(true);
            }
            Value::Bool(false)
        }
        _ => Value::Undefined,
    }
}

/// Builds an iterator object with a native `next` and `@@iterator` method.
pub(super) fn make_iterator(items: Vec<Value>, heap: &mut Heap) -> Value {
    let items_id = heap.alloc_array(items);
    let iter = heap.alloc_object(None);
    let items_key = heap.intern("__iter_items");
    let index_key = heap.intern("__iter_index");
    let next_key = heap.intern("next");
    let iterator_key = heap.intern("__megiIterator");
    heap.set_prop(iter, items_key, Value::Obj(items_id));
    heap.set_prop(iter, index_key, Value::Int(0));
    heap.set_prop(iter, next_key, Value::NativeFunc(1200));
    heap.set_prop(iter, iterator_key, Value::NativeFunc(1199));
    Value::Obj(iter)
}

/// Native helpers for collection iterators: `next` (1200) and `@@iterator`
/// (1199) which returns the iterator itself.
pub(super) fn iterator_builtin(id: u16, this_val: Value, heap: &mut Heap) -> Value {
    if id == 1199 {
        return this_val;
    }
    let Some(items_id) = named_items(this_val, "__iter_items", heap) else {
        return Value::Undefined;
    };
    let index = match property(this_val, "__iter_index", heap) {
        Some(Value::Int(index)) => index.max(0) as usize,
        _ => 0,
    };
    let (value, done) = heap
        .array_elements(items_id)
        .and_then(|items| items.get(index).copied())
        .map_or((Value::Undefined, true), |value| (value, false));
    let next_index = i32::try_from(index.saturating_add(1)).unwrap_or(i32::MAX);
    let index_key = heap.intern("__iter_index");
    heap.set_prop(
        match this_val {
            Value::Obj(id) => id,
            _ => return Value::Undefined,
        },
        index_key,
        Value::Int(next_index),
    );
    let result = heap.alloc_object(None);
    let value_key = heap.intern("value");
    let done_key = heap.intern("done");
    heap.set_prop(result, value_key, value);
    heap.set_prop(result, done_key, Value::Bool(done));
    Value::Obj(result)
}

/// WeakMap/WeakSet constructors and `delete` methods (ECMA-262 §24.3).
///
/// The VM has no ephemeron GC yet, so entries are kept strongly, but the
/// observable call surface matches weak collections (no `size`).
pub(super) fn weak_collections_builtin(
    id: u16,
    this_val: Value,
    args: &[Value],
    heap: &mut Heap,
) -> Value {
    match id {
        1188 => {
            let map = map_builtin(85, Value::Undefined, args, heap);
            if let Value::Obj(obj) = map {
                let size_key = heap.intern("size");
                heap.delete_prop(obj, size_key);
                let delete_key = heap.intern("delete");
                heap.set_prop(obj, delete_key, Value::NativeFunc(1190));
            }
            map
        }
        1189 => {
            let set = set_builtin(81, Value::Undefined, args, heap);
            if let Value::Obj(obj) = set {
                let size_key = heap.intern("size");
                heap.delete_prop(obj, size_key);
                let delete_key = heap.intern("delete");
                heap.set_prop(obj, delete_key, Value::NativeFunc(1191));
            }
            set
        }
        1190 => {
            let Some(key) = args.first().copied() else {
                return Value::Bool(false);
            };
            let Some(entries_id) = named_items(this_val, "__entries", heap) else {
                return Value::Bool(false);
            };
            let position = heap.array_elements(entries_id).and_then(|entries| {
                entries.iter().position(|entry| match entry {
                    Value::Obj(pair_id) => heap
                        .array_elements(*pair_id)
                        .is_some_and(|pair| pair.first().is_some_and(|k| k.strict_eq(key))),
                    _ => false,
                })
            });
            if let Some(pos) = position
                && let Some(obj) = heap.object_mut(entries_id)
                && let Some(entries) = obj.array_elements.as_mut()
                && pos < entries.len()
            {
                entries.remove(pos);
                return Value::Bool(true);
            }
            Value::Bool(false)
        }
        1191 => {
            let Some(value) = args.first().copied() else {
                return Value::Bool(false);
            };
            let Some(items_id) = items(this_val, heap) else {
                return Value::Bool(false);
            };
            let position = heap
                .array_elements(items_id)
                .and_then(|values| values.iter().position(|v| v.strict_eq(value)));
            if let Some(pos) = position
                && let Some(obj) = heap.object_mut(items_id)
                && let Some(values) = obj.array_elements.as_mut()
                && pos < values.len()
            {
                values.remove(pos);
                return Value::Bool(true);
            }
            Value::Bool(false)
        }
        _ => Value::Undefined,
    }
}

/// Dispatches ids 90 (`Error`), 91 (`TypeError`), 92 (`RangeError`) and
/// 93 (`Error.prototype.toString`).
pub(crate) fn error_builtin(id: u16, this_val: Value, args: &[Value], heap: &mut Heap) -> Value {
    match id {
        90..=92 | 261 => {
            let name = match id {
                90 => "Error",
                91 => "TypeError",
                92 => "RangeError",
                _ => "ReferenceError",
            };
            let obj = heap.alloc_object(None);
            let name_key = heap.intern("name");
            let message_key = heap.intern("message");
            let to_string_key = heap.intern("toString");
            let name_val = Value::Str(heap.intern(name));
            // ToString of a string primitive is itself (lossless); other
            // values format in units so lone surrogates survive.
            let message_val = match args.first().copied() {
                Some(Value::Str(sid)) => Value::Str(sid),
                Some(other) => Value::Str(heap.intern_units(&other.format_units(heap))),
                None => Value::Str(heap.intern("")),
            };
            heap.set_prop(obj, name_key, name_val);
            heap.set_prop(obj, message_key, message_val);
            heap.set_prop(obj, to_string_key, Value::NativeFunc(93));
            let constructor_key = heap.intern("constructor");
            heap.set_prop(obj, constructor_key, Value::NativeFunc(id));
            Value::Obj(obj)
        }
        93 => {
            let mut units: Vec<u16> = property(this_val, "name", heap).map_or_else(
                || "Error".encode_utf16().collect(),
                |v| v.format_units(heap),
            );
            units.extend([58, 32]);
            units.extend(
                property(this_val, "message", heap).map_or_else(Vec::new, |v| v.format_units(heap)),
            );
            Value::Str(heap.intern_units(&units))
        }
        _ => Value::Undefined,
    }
}
