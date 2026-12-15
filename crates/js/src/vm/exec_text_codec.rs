//! Minimal `TextEncoder` / `TextDecoder` implementations (WHATWG Encoding)
//! for the native JS VM.

use super::heap::Heap;
use super::typed_data::{KIND_ARRAY_BUFFER, KIND_UINT8};
use super::value::{ObjId, Value};

const TEXT_DECODER_CTOR: u16 = 1178;
const TEXT_ENCODER_CTOR: u16 = 1179;
const TEXT_DECODE: u16 = 1180;
const TEXT_ENCODE: u16 = 1181;
const TEXT_ENCODE_INTO: u16 = 1182;

/// Installs the `TextDecoder` and `TextEncoder` constructors.
pub(super) fn install_text_codec_builtins(heap: &mut Heap, global_obj: ObjId) {
    for (name, id) in [
        ("TextDecoder", TEXT_DECODER_CTOR),
        ("TextEncoder", TEXT_ENCODER_CTOR),
    ] {
        let key = heap.intern(name);
        heap.set_prop(global_obj, key, Value::NativeFunc(id));
    }
}

/// Dispatches codec constructors and their instance methods.
pub(super) fn text_codec_builtin(
    id: u16,
    this_val: Value,
    args: &[Value],
    heap: &mut Heap,
) -> Value {
    match id {
        TEXT_DECODER_CTOR => {
            let label = match args.first() {
                Some(Value::Str(id)) => heap.get_str(*id).to_owned(),
                _ => "utf-8".to_owned(),
            };
            let obj = heap.alloc_object(None);
            let key = heap.intern("encoding");
            let encoding = Value::Str(heap.intern(&label.to_ascii_lowercase()));
            heap.set_prop(obj, key, encoding);
            let key = heap.intern("decode");
            heap.set_prop(obj, key, Value::NativeFunc(TEXT_DECODE));
            Value::Obj(obj)
        }
        TEXT_ENCODER_CTOR => {
            let obj = heap.alloc_object(None);
            let key = heap.intern("encoding");
            let encoding = Value::Str(heap.intern("utf-8"));
            heap.set_prop(obj, key, encoding);
            let key = heap.intern("encode");
            heap.set_prop(obj, key, Value::NativeFunc(TEXT_ENCODE));
            let key = heap.intern("encodeInto");
            heap.set_prop(obj, key, Value::NativeFunc(TEXT_ENCODE_INTO));
            Value::Obj(obj)
        }
        TEXT_DECODE => {
            let label = match this_val {
                Value::Obj(id) => heap
                    .find_prop_name(id, "encoding")
                    .and_then(|v| match v {
                        Value::Str(id) => Some(heap.get_str(id).to_owned()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "utf-8".to_owned()),
                _ => "utf-8".to_owned(),
            };
            let bytes = args
                .first()
                .and_then(|v| match v {
                    Value::Obj(id) => heap.byte_view(*id).map(|(_, _, len)| {
                        heap.typed_window(*id)
                            .map(|(_, _, window)| window.to_vec())
                            .unwrap_or_else(|| vec![0; len])
                    }),
                    _ => None,
                })
                .unwrap_or_default();
            let decoded = decode_bytes(&label, &bytes);
            Value::Str(heap.intern(&decoded))
        }
        TEXT_ENCODE | TEXT_ENCODE_INTO => {
            let source = args
                .first()
                .map(|v| match v {
                    Value::Str(id) => heap.get_str(*id).to_owned(),
                    other => other.format(heap),
                })
                .unwrap_or_default();
            if id == TEXT_ENCODE {
                let encoded = source.into_bytes();
                let len = encoded.len();
                let root = heap.alloc_bytes(encoded, KIND_ARRAY_BUFFER);
                return Value::Obj(heap.alloc_typed_view(root, 0, len, KIND_UINT8));
            }
            let (read, written) = write_encoded_into(&source, args.get(1).copied(), heap);
            let obj = heap.alloc_object(None);
            let read_key = heap.intern("read");
            heap.set_prop(obj, read_key, Value::Int(read as i32));
            let written_key = heap.intern("written");
            heap.set_prop(obj, written_key, Value::Int(written as i32));
            Value::Obj(obj)
        }
        _ => Value::Undefined,
    }
}

fn write_encoded_into(source: &str, target: Option<Value>, heap: &mut Heap) -> (usize, usize) {
    let Some(Value::Obj(id)) = target else {
        return (0, 0);
    };
    let Some((_, _, len)) = heap.byte_view(id) else {
        return (0, 0);
    };
    let mut written = 0_usize;
    let mut read = 0_usize;
    for ch in source.chars() {
        let step = ch.len_utf8();
        if written + step > len {
            break;
        }
        written += step;
        read += step;
        let mut bytes = [0_u8; 4];
        ch.encode_utf8(&mut bytes);
        if let Some((_, _, window)) = heap.typed_window_mut(id) {
            window[written - step..written].copy_from_slice(&bytes[..step]);
        }
    }
    (read, written)
}

fn decode_bytes(label: &str, bytes: &[u8]) -> String {
    let label = label.trim().to_ascii_lowercase();
    match label.as_str() {
        "utf-8" | "utf8" => String::from_utf8_lossy(bytes).into_owned(),
        "utf-16be" | "utf16be" => decode_utf16(bytes, true),
        "utf-16le" | "utf16le" => decode_utf16(bytes, false),
        "utf-16" | "utf16" => {
            if bytes.starts_with(&[0xFE, 0xFF]) {
                decode_utf16(&bytes[2..], true)
            } else if bytes.starts_with(&[0xFF, 0xFE]) {
                decode_utf16(&bytes[2..], false)
            } else {
                decode_utf16(bytes, false)
            }
        }
        "ascii" | "us-ascii" | "windows-1252" | "cp1252" | "latin1" | "iso-8859-1" => {
            bytes.iter().map(|&b| cp1252_char(b)).collect()
        }
        _ => bytes.iter().map(|&b| cp1252_char(b)).collect(),
    }
}

fn decode_utf16(bytes: &[u8], big_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if big_endian {
                u16::from_be_bytes([pair[0], pair[1]])
            } else {
                u16::from_le_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn cp1252_char(byte: u8) -> char {
    match byte {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => 'ˆ',
        0x89 => '‰',
        0x8A => 'Š',
        0x8B => '‹',
        0x8C => 'Œ',
        0x8E => 'Ž',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x98 => '˜',
        0x99 => '™',
        0x9A => 'š',
        0x9B => '›',
        0x9C => 'œ',
        0x9E => 'ž',
        0x9F => 'Ÿ',
        _ => char::from(byte),
    }
}
