//! `DataView` implementation (ECMA-262 §25.3) over the shared ArrayBuffer
//! byte storage used by typed arrays.

use super::heap::Heap;
use super::typed_data::{KIND_ARRAY_BUFFER, KIND_DATA_VIEW};
use super::value::{ObjId, Value};

const DATA_VIEW_CTOR: u16 = 1161;

const DATA_VIEW_METHODS: [(&str, u16); 16] = [
    ("getInt8", 1162),
    ("getUint8", 1163),
    ("getInt16", 1164),
    ("getUint16", 1165),
    ("getInt32", 1166),
    ("getUint32", 1167),
    ("getFloat32", 1168),
    ("getFloat64", 1169),
    ("setInt8", 1170),
    ("setUint8", 1171),
    ("setInt16", 1172),
    ("setUint16", 1173),
    ("setInt32", 1174),
    ("setUint32", 1175),
    ("setFloat32", 1176),
    ("setFloat64", 1177),
];

/// Installs the `DataView` constructor and its prototype object.
pub(super) fn install_data_view_builtin(heap: &mut Heap, global_obj: ObjId) {
    let key = heap.intern("DataView");
    heap.set_prop(global_obj, key, Value::NativeFunc(DATA_VIEW_CTOR));
    let proto = heap.alloc_object(None);
    for (name, id) in DATA_VIEW_METHODS {
        let method_key = heap.intern(name);
        heap.set_prop(proto, method_key, Value::NativeFunc(id));
    }
    let ctor_key = heap.intern("constructor");
    heap.set_prop(proto, ctor_key, Value::NativeFunc(DATA_VIEW_CTOR));
    let proto_key = heap.intern("__MegiDataViewProto");
    heap.set_prop(global_obj, proto_key, Value::Obj(proto));
}

/// Returns the cached `DataView.prototype` object.
pub(super) fn data_view_prototype(heap: &mut Heap, global_obj: ObjId) -> Option<ObjId> {
    let key = heap.intern("__MegiDataViewProto");
    match heap.get_prop(global_obj, key) {
        Some((Value::Obj(proto), _)) => Some(proto),
        _ => None,
    }
}

/// Resolves `DataView.prototype` method names to native ids.
#[must_use]
pub(super) fn data_view_method(name: &str) -> Option<u16> {
    DATA_VIEW_METHODS
        .iter()
        .find_map(|&(method, id)| (method == name).then_some(id))
}

/// Dispatches the `DataView` constructor and its accessor/mutator methods.
pub(super) fn data_view_builtin(
    id: u16,
    this_val: Value,
    args: &[Value],
    heap: &mut Heap,
    global_obj: ObjId,
) -> Value {
    if id == DATA_VIEW_CTOR {
        return construct_data_view(args, heap, global_obj);
    }
    let Value::Obj(view) = this_val else {
        return Value::Undefined;
    };
    if !is_data_view(view, heap) {
        return Value::Undefined;
    }
    let offset = args.first().map_or(0, |v| v.to_i32(heap).max(0) as usize);
    let little = args.get(1).is_some_and(|v| v.to_bool(heap));
    match id {
        1162..=1169 => read_value(id, offset, little, view, heap),
        1170..=1177 => {
            let little = args.get(2).is_some_and(|v| v.to_bool(heap));
            let number = args.get(1).map_or(0.0, |v| v.to_f64(heap));
            write_value(id, offset, little, number, view, heap);
            Value::Undefined
        }
        _ => Value::Undefined,
    }
}

fn construct_data_view(args: &[Value], heap: &mut Heap, global_obj: ObjId) -> Value {
    let Some(Value::Obj(buffer)) = args.first().copied() else {
        return Value::Undefined;
    };
    if heap.object(buffer).map(|o| o.bytes_kind) != Some(KIND_ARRAY_BUFFER) {
        return Value::Undefined;
    }
    let Some((root, _, buffer_len)) = heap.byte_view(buffer) else {
        return Value::Undefined;
    };
    let offset = args
        .get(1)
        .map_or(0, |v| v.to_i32(heap).max(0) as usize)
        .min(buffer_len);
    let len = args
        .get(2)
        .map_or(buffer_len - offset, |v| v.to_i32(heap).max(0) as usize)
        .min(buffer_len - offset);
    let view = heap.alloc_typed_view(root, offset, len, KIND_DATA_VIEW);
    if let Some(proto) = data_view_prototype(heap, global_obj) {
        heap.set_proto(view, proto);
    }
    Value::Obj(view)
}

fn is_data_view(id: ObjId, heap: &Heap) -> bool {
    heap.object(id)
        .is_some_and(|o| o.bytes_kind == KIND_DATA_VIEW)
}

fn read_bytes<const N: usize>(view: ObjId, offset: usize, heap: &Heap) -> Option<[u8; N]> {
    let (_, _, window) = heap.typed_window(view)?;
    let end = offset.checked_add(N)?;
    let slice = window.get(offset..end)?;
    let mut bytes = [0_u8; N];
    bytes.copy_from_slice(slice);
    Some(bytes)
}

fn read_value(id: u16, offset: usize, little: bool, view: ObjId, heap: &Heap) -> Value {
    let number = match id {
        1162 => read_bytes::<1>(view, offset, heap).map(|b| f64::from(i8::from_ne_bytes(b))),
        1163 => read_bytes::<1>(view, offset, heap).map(|b| f64::from(b[0])),
        1164 => read_bytes::<2>(view, offset, heap).map(|b| {
            f64::from(if little {
                i16::from_le_bytes(b)
            } else {
                i16::from_be_bytes(b)
            })
        }),
        1165 => read_bytes::<2>(view, offset, heap).map(|b| {
            f64::from(if little {
                u16::from_le_bytes(b)
            } else {
                u16::from_be_bytes(b)
            })
        }),
        1166 => read_bytes::<4>(view, offset, heap).map(|b| {
            f64::from(if little {
                i32::from_le_bytes(b)
            } else {
                i32::from_be_bytes(b)
            })
        }),
        1167 => read_bytes::<4>(view, offset, heap).map(|b| {
            f64::from(if little {
                u32::from_le_bytes(b)
            } else {
                u32::from_be_bytes(b)
            })
        }),
        1168 => read_bytes::<4>(view, offset, heap).map(|b| {
            let bits = if little {
                u32::from_le_bytes(b)
            } else {
                u32::from_be_bytes(b)
            };
            f64::from(f32::from_bits(bits))
        }),
        1169 => read_bytes::<8>(view, offset, heap).map(|b| {
            if little {
                f64::from_le_bytes(b)
            } else {
                f64::from_be_bytes(b)
            }
        }),
        _ => None,
    };
    number.map_or(Value::Undefined, Value::from_f64)
}

fn write_value(id: u16, offset: usize, little: bool, number: f64, view: ObjId, heap: &mut Heap) {
    let width = match id {
        1170 | 1171 => 1,
        1172 | 1173 => 2,
        1174..=1176 => 4,
        _ => 8,
    };
    let mut bytes = [0_u8; 8];
    match id {
        1170 | 1171 => bytes[0] = number as i64 as u8,
        1172 => {
            let bits = if little {
                (number as i64 as i16).to_le_bytes()
            } else {
                (number as i64 as i16).to_be_bytes()
            };
            bytes[..2].copy_from_slice(&bits);
        }
        1173 => {
            let bits = if little {
                (number as i64 as u16).to_le_bytes()
            } else {
                (number as i64 as u16).to_be_bytes()
            };
            bytes[..2].copy_from_slice(&bits);
        }
        1174 => {
            let bits = if little {
                (number as i64 as i32).to_le_bytes()
            } else {
                (number as i64 as i32).to_be_bytes()
            };
            bytes[..4].copy_from_slice(&bits);
        }
        1175 => {
            let bits = if little {
                (number as i64 as u32).to_le_bytes()
            } else {
                (number as i64 as u32).to_be_bytes()
            };
            bytes[..4].copy_from_slice(&bits);
        }
        1176 => {
            let value = (number as f32).to_bits();
            let bits = if little {
                value.to_le_bytes()
            } else {
                value.to_be_bytes()
            };
            bytes[..4].copy_from_slice(&bits);
        }
        _ => {
            let bits = if little {
                number.to_le_bytes()
            } else {
                number.to_be_bytes()
            };
            bytes[..8].copy_from_slice(&bits);
        }
    }
    let Some((_, _, window)) = heap.typed_window_mut(view) else {
        return;
    };
    let Some(end) = offset.checked_add(width) else {
        return;
    };
    if let Some(dst) = window.get_mut(offset..end) {
        dst.copy_from_slice(&bytes[..width]);
    }
}
