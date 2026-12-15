//! Web Crypto surface used by real sites: `crypto.getRandomValues` and
//! `crypto.randomUUID` backed by the OS CSPRNG (W3C Web Crypto §4.1/§4.2).

use super::Vm;
use super::dom_interfaces::throw_named;
use super::heap::Heap;
use super::typed_data::{KIND_ARRAY_BUFFER, KIND_DATA_VIEW};
use super::value::{ObjId, Value};

const CRYPTO_GET_RANDOM_VALUES: u16 = 1192;
const CRYPTO_RANDOM_UUID: u16 = 1193;
const MAX_RANDOM_BYTES: usize = 65_536;

/// Installs the `crypto` global object.
pub(super) fn install_crypto(heap: &mut Heap, global_obj: ObjId) {
    let crypto = heap.alloc_object(None);
    for (name, id) in [
        ("getRandomValues", CRYPTO_GET_RANDOM_VALUES),
        ("randomUUID", CRYPTO_RANDOM_UUID),
    ] {
        let key = heap.intern(name);
        heap.set_prop(crypto, key, Value::NativeFunc(id));
    }
    let key = heap.intern("crypto");
    heap.set_prop(global_obj, key, Value::Obj(crypto));
}

/// Dispatches `crypto` native ids.
pub(super) fn handle_crypto_api(id: u16, args: &[Value], vm: &mut Vm) -> Value {
    match id {
        CRYPTO_GET_RANDOM_VALUES => get_random_values(args, vm),
        CRYPTO_RANDOM_UUID => random_uuid(vm),
        _ => Value::Undefined,
    }
}

fn get_random_values(args: &[Value], vm: &mut Vm) -> Value {
    let Some(Value::Obj(oid)) = args.first().copied() else {
        return throw_named(
            vm,
            "TypeError",
            "parameter 1 is not of type 'ArrayBufferView'",
        );
    };
    let kind = vm
        .heap
        .object(oid)
        .map_or(KIND_ARRAY_BUFFER, |o| o.bytes_kind);
    if kind == KIND_ARRAY_BUFFER || kind == KIND_DATA_VIEW || vm.heap.byte_view(oid).is_none() {
        return throw_named(
            vm,
            "TypeError",
            "parameter 1 is not of type 'ArrayBufferView'",
        );
    }
    let Some((_, _, len)) = vm.heap.byte_view(oid) else {
        return throw_named(
            vm,
            "TypeError",
            "parameter 1 is not of type 'ArrayBufferView'",
        );
    };
    if len > MAX_RANDOM_BYTES {
        return throw_named(
            vm,
            "QuotaExceededError",
            "The ArrayBufferView's byte length exceeds 65536 bytes.",
        );
    }
    let Some((_, _, window)) = vm.heap.typed_window_mut(oid) else {
        return throw_named(
            vm,
            "TypeError",
            "parameter 1 is not of type 'ArrayBufferView'",
        );
    };
    if getrandom::fill(window).is_err() {
        return throw_named(vm, "OperationError", "failed to obtain random bytes");
    }
    args[0]
}

fn random_uuid(vm: &mut Vm) -> Value {
    let mut bytes = [0_u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        return throw_named(vm, "OperationError", "failed to obtain random bytes");
    }
    // W3C Web Crypto §4.2.1: UUID v4 with RFC 4122 variant bits.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let uuid = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    );
    let value = vm.heap.intern(&uuid);
    Value::Str(value)
}
