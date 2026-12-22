//! Built-in native globals and arithmetic/comparison helpers for [`Vm`].

use std::time::{SystemTime, UNIX_EPOCH};

use super::exec::Vm;
use super::exec_array::{array_builtin, array_callback_builtin};
use super::exec_collections::{
    error_builtin, iterator_builtin, map_builtin, set_builtin, weak_collections_builtin,
};
use super::exec_json::json_builtin;
use super::exec_math::math_builtin;
use super::exec_object::object_builtin;
use super::exec_promise::promise_builtin;
use super::exec_regexp_builtin::regexp_builtin;
use super::exec_string::string_builtin;
use super::exec_uri::uri_builtin;
use super::heap::{Heap, JsFunction};
use super::parse_numbers::{global_parse_float, global_parse_int};
use super::token::VmError;
use super::value::{Accessor, Value};

// ToPrimitive and `+` coercion live in their own file (§4 file-size cap).
mod coercion;

/// `Number.prototype.toString(radix)` (ECMA-262 §21.1.3.6).
fn number_to_string_radix(x: f64, radix: f64) -> String {
    if !x.is_finite() {
        return x.to_string();
    }
    let radix = if radix == 10.0 || radix.is_nan() {
        10
    } else {
        radix as u32
    };
    if !(2..=36).contains(&radix) {
        return x.to_string();
    }
    if radix == 10 {
        return x.to_string();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let mut magnitude = x.abs();
    let mut int_part = magnitude.trunc();
    let mut fraction = magnitude - int_part;
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut int_digits = Vec::new();
    if int_part == 0.0 {
        int_digits.push(b'0');
    }
    while int_part >= 1.0 {
        let digit = (int_part % f64::from(radix)) as u32;
        int_digits.push(digits[digit as usize]);
        int_part = (int_part / f64::from(radix)).trunc();
    }
    int_digits.reverse();
    let mut out = format!("{sign}{}", String::from_utf8_lossy(&int_digits));
    if fraction > 0.0 {
        out.push('.');
        for _ in 0..32 {
            if fraction == 0.0 {
                break;
            }
            fraction *= f64::from(radix);
            let digit = fraction.trunc() as u32;
            out.push(digits[digit.min(35) as usize] as char);
            fraction -= fraction.trunc();
        }
    }
    let _ = &mut magnitude;
    out
}

/// `Number.prototype.toFixed` (ECMA-262 §21.1.3.3): pick the integer `n`
/// minimising |n / 10^f - x| (ties to the larger `n`), then render it with
/// exactly `f` fraction digits.
fn number_to_fixed(x: f64, digits: u32) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if !x.is_finite() {
        return x.to_string();
    }
    if x.abs() >= 1e21 {
        return x.to_string();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let scaled = x.abs() * 10_f64.powi(digits as i32);
    let n = (scaled + 0.5).floor();
    let mut text = format!("{n:.0}");
    if digits == 0 {
        return format!("{sign}{text}");
    }
    while text.len() <= digits as usize {
        text.insert(0, '0');
    }
    let split = text.len() - digits as usize;
    text.insert(split, '.');
    format!("{sign}{text}")
}

/// `Number.prototype.toPrecision` (ECMA-262 §21.1.3.5) for `1 <= p <= 100`.
fn number_to_precision(x: f64, prec: u32) -> String {
    if x.is_nan() || !x.is_finite() {
        return x.to_string();
    }
    if x == 0.0 {
        if prec == 1 {
            return "0".to_owned();
        }
        return format!("0.{}", "0".repeat((prec - 1) as usize));
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let sci = format!("{:.*e}", (prec - 1) as usize, x.abs());
    // sci like "1.23e4" or "5e-7": digits are the first `prec` significant digits.
    let (mantissa, exp_text) = sci.split_once('e').expect("LowerExp shape");
    let exp: i32 = exp_text.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if (-6..(prec as i32)).contains(&exp) {
        // Fixed notation with exactly `prec` significant digits.
        if exp >= 0 {
            let int_len = (exp + 1) as usize;
            let mut padded = digits.clone();
            while padded.len() < int_len {
                padded.push('0');
            }
            if padded.len() == int_len {
                return format!("{sign}{padded}");
            }
            return format!("{sign}{}.{}", &padded[..int_len], &padded[int_len..]);
        }
        let zeros = (-exp - 1) as usize;
        return format!("{sign}0.{}{digits}", "0".repeat(zeros));
    }
    let mut mant = String::with_capacity(prec as usize + 1);
    mant.push(digits.chars().next().unwrap_or('0'));
    if prec > 1 {
        mant.push('.');
        mant.push_str(&digits[1..]);
    }
    format!("{sign}{mant}e{exp:+}")
}

/// `Number.prototype.toExponential` (ECMA-262 §21.1.3.2).
fn number_to_exponential(x: f64, digits: Option<u32>) -> String {
    if x.is_nan() || !x.is_finite() {
        return x.to_string();
    }
    let raw = match digits {
        Some(f) => format!("{:.*e}", f as usize, x),
        None => format!("{x:e}"),
    };
    let Some((mantissa, exp)) = raw.split_once('e') else {
        return raw;
    };
    let exp_val: i32 = exp.parse().unwrap_or(0);
    format!("{mantissa}e{exp_val:+}")
}

impl Vm {
    pub(super) fn install_builtins(&mut self) {
        let console = self.heap.alloc_object(None);
        for (name, id) in [("log", 0_u16), ("warn", 71), ("error", 72)] {
            let key = self.heap.intern(name);
            self.heap.set_prop(console, key, Value::NativeFunc(id));
        }
        let console_key = self.heap.intern("console");
        self.heap
            .set_prop(self.global_obj, console_key, Value::Obj(console));

        // WebGL interface namespace (ECMA-262 global bindings for the stub
        // context installed by canvas.getContext("webgl")).
        let float32_key = self.heap.intern("Float32Array");
        self.heap
            .set_prop(self.global_obj, float32_key, Value::NativeFunc(550));
        let webgl = self.heap.alloc_object(None);
        let no_error = self.heap.intern("NO_ERROR");
        self.heap.set_prop(webgl, no_error, Value::Int(0));
        let webgl_key = self.heap.intern("WebGLRenderingContext");
        self.heap
            .set_prop(self.global_obj, webgl_key, Value::Obj(webgl));
        // WebAssembly namespace (JS API §1): instantiate() is native id 670.
        let wasm_obj = self.heap.alloc_object(None);
        let instantiate_key = self.heap.intern("instantiate");
        self.heap
            .set_prop(wasm_obj, instantiate_key, Value::NativeFunc(670));
        super::wasm_api::install_namespace(self, wasm_obj);
        let wasm_key = self.heap.intern("WebAssembly");
        self.heap
            .set_prop(self.global_obj, wasm_key, Value::Obj(wasm_obj));

        let math = self.heap.alloc_object(None);
        for (name, id) in [
            ("floor", 1_u16),
            ("ceil", 2),
            ("abs", 3),
            ("max", 4),
            ("min", 5),
            ("sqrt", 6),
            ("round", 16),
            ("trunc", 17),
            ("sign", 18),
            ("pow", 19),
            ("random", 47),
            ("exp", 125),
            ("log", 126),
            ("log2", 127),
            ("log10", 128),
            ("cbrt", 129),
            ("sin", 130),
            ("cos", 131),
            ("tan", 132),
            ("asin", 133),
            ("acos", 134),
            ("atan", 135),
            ("atan2", 136),
            ("hypot", 137),
            ("fround", 138),
            ("imul", 139),
            ("clz32", 140),
            ("PI", 247),
            ("E", 248),
            ("LN2", 249),
            ("LN10", 250),
            ("LOG2E", 251),
            ("LOG10E", 252),
            ("SQRT2", 253),
            ("SQRT1_2", 254),
        ] {
            let k = self.heap.intern(name);
            let value = if (247..=254).contains(&id) {
                let constant = match id {
                    247 => std::f64::consts::PI,
                    248 => std::f64::consts::E,
                    249 => std::f64::consts::LN_2,
                    250 => std::f64::consts::LN_10,
                    251 => std::f64::consts::LOG2_E,
                    252 => std::f64::consts::LOG10_E,
                    253 => std::f64::consts::SQRT_2,
                    _ => std::f64::consts::FRAC_1_SQRT_2,
                };
                Value::from_f64(constant)
            } else {
                Value::NativeFunc(id)
            };
            self.heap.set_prop(math, k, value);
        }
        let math_key = self.heap.intern("Math");
        self.heap
            .set_prop(self.global_obj, math_key, Value::Obj(math));

        let array_obj = self.heap.alloc_object(None);
        let is_arr = self.heap.intern("isArray");
        self.heap.set_prop(array_obj, is_arr, Value::NativeFunc(7));
        let arr_key = self.heap.intern("Array");
        self.heap
            .set_prop(self.global_obj, arr_key, Value::Obj(array_obj));
        let array_proto = self.heap.alloc_object(None);
        let mk = self.heap.intern("prototype");
        self.heap.set_prop(array_obj, mk, Value::Obj(array_proto));
        for &(name, id) in super::exec_array::ARRAY_PROTOTYPE_METHODS {
            let k = self.heap.intern(name);
            self.heap.set_prop(array_proto, k, Value::NativeFunc(id));
            self.heap.set_enumerable(array_proto, k, false);
        }
        let array_iterator_key = self.heap.intern("__megiIterator");
        self.heap
            .set_prop(array_proto, array_iterator_key, Value::NativeFunc(1217));
        self.heap
            .set_enumerable(array_proto, array_iterator_key, false);
        let array_proto_key = self.heap.intern("__MegiArrayProto");
        self.heap
            .set_prop(self.global_obj, array_proto_key, Value::Obj(array_proto));
        let ctor_key = self.heap.intern("__megiCtor");
        self.heap
            .set_prop(array_obj, ctor_key, Value::NativeFunc(242));

        let obj_ctor = self.heap.alloc_object(None);
        let keys_fn = self.heap.intern("keys");
        self.heap.set_prop(obj_ctor, keys_fn, Value::NativeFunc(8));
        let assign_fn = self.heap.intern("assign");
        self.heap
            .set_prop(obj_ctor, assign_fn, Value::NativeFunc(39));
        let values_fn = self.heap.intern("values");
        self.heap
            .set_prop(obj_ctor, values_fn, Value::NativeFunc(118));
        let entries_fn = self.heap.intern("entries");
        self.heap
            .set_prop(obj_ctor, entries_fn, Value::NativeFunc(117));
        let from_entries_fn = self.heap.intern("fromEntries");
        self.heap
            .set_prop(obj_ctor, from_entries_fn, Value::NativeFunc(1210));
        let is_fn = self.heap.intern("is");
        self.heap.set_prop(obj_ctor, is_fn, Value::NativeFunc(522));
        let has_own_fn = self.heap.intern("hasOwn");
        self.heap
            .set_prop(obj_ctor, has_own_fn, Value::NativeFunc(124));
        for (name, id) in [("freeze", 1158_u16), ("isFrozen", 1159)] {
            let k = self.heap.intern(name);
            self.heap.set_prop(obj_ctor, k, Value::NativeFunc(id));
        }
        let obj_key = self.heap.intern("Object");
        self.heap
            .set_prop(self.global_obj, obj_key, Value::Obj(obj_ctor));
        self.heap
            .set_prop(obj_ctor, ctor_key, Value::NativeFunc(241));
        let object_proto = self.heap.alloc_object(None);
        for (name, id) in [
            ("hasOwnProperty", 517_u16),
            ("propertyIsEnumerable", 524),
            ("toString", 1160),
            ("isPrototypeOf", 1209),
        ] {
            let k = self.heap.intern(name);
            self.heap.set_prop(object_proto, k, Value::NativeFunc(id));
            self.heap.set_enumerable(object_proto, k, false);
        }
        self.heap.set_prop(obj_ctor, mk, Value::Obj(object_proto));
        self.heap.set_proto(array_proto, object_proto);
        let object_proto_key = self.heap.intern("__MegiObjectProto");
        self.heap
            .set_prop(self.global_obj, object_proto_key, Value::Obj(object_proto));
        for (name, id) in [
            ("getOwnPropertyDescriptor", 525_u16),
            ("getOwnPropertyNames", 526),
            ("getOwnPropertySymbols", 1194),
        ] {
            let k = self.heap.intern(name);
            self.heap.set_prop(obj_ctor, k, Value::NativeFunc(id));
        }

        // %TypedArray%.prototype: the Test262 harness captures its
        // `byteLength` getter through `Object.getPrototypeOf(Uint8Array.prototype)`.
        let typed_array_proto = self.heap.alloc_object(None);
        let byte_length_key = self.heap.intern("byteLength");
        let byte_length = self.heap.alloc_accessor(Accessor {
            get: Some(Value::NativeFunc(527)),
            set: None,
        });
        self.heap.set_prop(
            typed_array_proto,
            byte_length_key,
            Value::Accessor(byte_length),
        );
        let typed_proto_key = self.heap.intern("__megiTypedArrayProto");
        self.heap.set_prop(
            self.global_obj,
            typed_proto_key,
            Value::Obj(typed_array_proto),
        );

        // Function and Reflect are first-class namespace objects (§19.2/§26).
        let function_ctor = self.heap.alloc_object(None);
        self.heap
            .set_prop(function_ctor, ctor_key, Value::NativeFunc(243));
        let function_proto = self.heap.alloc_object(None);
        for (name, id) in [("call", 200_u16), ("apply", 201), ("bind", 202)] {
            let k = self.heap.intern(name);
            self.heap.set_prop(function_proto, k, Value::NativeFunc(id));
        }
        self.heap
            .set_prop(function_ctor, mk, Value::Obj(function_proto));
        let function_key = self.heap.intern("Function");
        self.heap
            .set_prop(self.global_obj, function_key, Value::Obj(function_ctor));
        let reflect = self.heap.alloc_object(None);
        let reflect_construct = self.heap.intern("construct");
        self.heap
            .set_prop(reflect, reflect_construct, Value::NativeFunc(262));
        let reflect_key = self.heap.intern("Reflect");
        self.heap
            .set_prop(self.global_obj, reflect_key, Value::Obj(reflect));

        // Symbol and Proxy are constructible namespaces (ES2020 §20.4/§28.1).
        let symbol_obj = self.heap.alloc_object(None);
        self.heap
            .set_prop(symbol_obj, ctor_key, Value::NativeFunc(255));
        let iterator = self.construct_builtin(255, &[]);
        if let Value::Obj(symbol_id) = iterator {
            let marker = self.heap.intern("__megiSymbolIterator");
            self.heap.set_prop(symbol_id, marker, Value::Bool(true));
        }
        let iterator_key = self.heap.intern("iterator");
        self.heap.set_prop(symbol_obj, iterator_key, iterator);
        let async_iterator = self.construct_builtin(255, &[]);
        if let Value::Obj(symbol_id) = async_iterator {
            let marker = self.heap.intern("__megiSymbolAsyncIterator");
            self.heap.set_prop(symbol_id, marker, Value::Bool(true));
        }
        let async_iterator_key = self.heap.intern("asyncIterator");
        self.heap
            .set_prop(symbol_obj, async_iterator_key, async_iterator);
        let to_primitive = self.construct_builtin(255, &[]);
        if let Value::Obj(symbol_id) = to_primitive {
            let marker = self.heap.intern("__megiSymbolToPrimitive");
            self.heap.set_prop(symbol_id, marker, Value::Bool(true));
        }
        let to_primitive_key = self.heap.intern("toPrimitive");
        self.heap
            .set_prop(symbol_obj, to_primitive_key, to_primitive);
        let symbol_for_key = self.heap.intern("for");
        self.heap
            .set_prop(symbol_obj, symbol_for_key, Value::NativeFunc(1185));
        let symbol_key_for_key = self.heap.intern("keyFor");
        self.heap
            .set_prop(symbol_obj, symbol_key_for_key, Value::NativeFunc(1186));
        let symbol_key = self.heap.intern("Symbol");
        self.heap
            .set_prop(self.global_obj, symbol_key, Value::Obj(symbol_obj));

        let proxy_obj = self.heap.alloc_object(None);
        self.heap
            .set_prop(proxy_obj, ctor_key, Value::NativeFunc(256));
        let revocable_key = self.heap.intern("revocable");
        self.heap
            .set_prop(proxy_obj, revocable_key, Value::NativeFunc(257));
        let bigint_key = self.heap.intern("BigInt");
        self.heap
            .set_prop(self.global_obj, bigint_key, Value::NativeFunc(259));
        let proxy_key = self.heap.intern("Proxy");
        self.heap
            .set_prop(self.global_obj, proxy_key, Value::Obj(proxy_obj));
        // Internal hook used by the ES module wrapper to attach the module's
        // live import bindings as the body function's outer environment.
        let module_scope_key = self.heap.intern("__megiBindModuleScope");
        self.heap
            .set_prop(self.global_obj, module_scope_key, Value::NativeFunc(1187));
        self.heap
            .set_enumerable(self.global_obj, module_scope_key, false);

        let json = self.heap.alloc_object(None);
        for (name, id) in [("parse", 37_u16), ("stringify", 38)] {
            let k = self.heap.intern(name);
            self.heap.set_prop(json, k, Value::NativeFunc(id));
        }
        let json_key = self.heap.intern("JSON");
        self.heap
            .set_prop(self.global_obj, json_key, Value::Obj(json));

        let date = self.heap.alloc_object(None);
        let now_key = self.heap.intern("now");
        self.heap.set_prop(date, now_key, Value::NativeFunc(246));
        let parse_date_key = self.heap.intern("parse");
        self.heap
            .set_prop(date, parse_date_key, Value::NativeFunc(1216));
        let date_key = self.heap.intern("Date");
        self.heap
            .set_prop(self.global_obj, date_key, Value::Obj(date));
        self.heap.set_prop(date, ctor_key, Value::NativeFunc(245));

        let host = self.heap.alloc_object(None);
        let add_key = self.heap.intern("add");
        self.heap.set_prop(host, add_key, Value::NativeFunc(52));
        let host_key = self.heap.intern("host");
        self.heap
            .set_prop(self.global_obj, host_key, Value::Obj(host));

        for (name, id) in [
            ("setTimeout", 65_u16),
            ("clearTimeout", 66),
            ("setInterval", 67),
            ("clearInterval", 66),
            ("postMessage", 450),
        ] {
            let k = self.heap.intern(name);
            self.heap
                .set_prop(self.global_obj, k, Value::NativeFunc(id));
        }
        let fetch_key = self.heap.intern("fetch");
        self.heap
            .set_prop(self.global_obj, fetch_key, Value::NativeFunc(75));
        let set_key = self.heap.intern("Set");
        self.heap
            .set_prop(self.global_obj, set_key, Value::NativeFunc(81));
        let map_key = self.heap.intern("Map");
        self.heap
            .set_prop(self.global_obj, map_key, Value::NativeFunc(85));
        let weak_map_key = self.heap.intern("WeakMap");
        self.heap
            .set_prop(self.global_obj, weak_map_key, Value::NativeFunc(1188));
        let weak_set_key = self.heap.intern("WeakSet");
        self.heap
            .set_prop(self.global_obj, weak_set_key, Value::NativeFunc(1189));
        let microtask_key = self.heap.intern("queueMicrotask");
        self.heap
            .set_prop(self.global_obj, microtask_key, Value::NativeFunc(98));
        let regexp_key = self.heap.intern("RegExp");
        self.heap
            .set_prop(self.global_obj, regexp_key, Value::NativeFunc(108));
        for (name, id) in [("Error", 90), ("TypeError", 91), ("RangeError", 92)] {
            let key = self.heap.intern(name);
            self.heap
                .set_prop(self.global_obj, key, Value::NativeFunc(id));
        }

        let document = self.heap.alloc_object(None);
        for (name, id) in [
            ("getElementById", 53_u16),
            ("createElement", 54),
            ("body", 58),
            ("getElementsByTagName", 59),
            ("querySelector", 67),
            ("querySelectorAll", 68),
        ] {
            let k = self.heap.intern(name);
            self.heap.set_prop(document, k, Value::NativeFunc(id));
        }
        let document_key = self.heap.intern("document");
        self.heap
            .set_prop(self.global_obj, document_key, Value::Obj(document));

        let isnan_key = self.heap.intern("isNaN");
        self.heap
            .set_prop(self.global_obj, isnan_key, Value::NativeFunc(9));
        let isfinite_key = self.heap.intern("isFinite");
        self.heap
            .set_prop(self.global_obj, isfinite_key, Value::NativeFunc(1108));
        for (name, id) in [
            ("parseInt", 11_u16),
            ("parseFloat", 12),
            ("String", 13),
            ("Number", 14),
            ("Boolean", 15),
            ("Promise", 101),
            ("encodeURI", 1084),
            ("encodeURIComponent", 1085),
            ("decodeURI", 1086),
            ("decodeURIComponent", 1087),
        ] {
            let key = self.heap.intern(name);
            self.heap
                .set_prop(self.global_obj, key, Value::NativeFunc(id));
        }

        for (name, number) in [("NaN", f64::NAN), ("Infinity", f64::INFINITY)] {
            let key = self.heap.intern(name);
            self.heap
                .set_prop(self.global_obj, key, Value::from_f64(number));
        }

        let reference_key = self.heap.intern("ReferenceError");
        self.heap
            .set_prop(self.global_obj, reference_key, Value::NativeFunc(261));

        // `window`, `self` and `globalThis` are the global object itself, so
        // `window.document` and `window.setTimeout` reach the same bindings as
        // the bare names (HTML §7.1.1, ECMA-262 §18.1).
        for name in ["window", "self", "globalThis"] {
            let key = self.heap.intern(name);
            self.heap
                .set_prop(self.global_obj, key, Value::Obj(self.global_obj));
        }
    }

    pub(super) fn call_native(
        &mut self,
        id: u16,
        this_val: Value,
        args_begin: usize,
        argc: usize,
    ) -> Value {
        if id == 1160 {
            let tag = match this_val {
                Value::Undefined => "Undefined",
                Value::Null => "Null",
                Value::Bool(_) => "Boolean",
                Value::Int(_) | Value::Num(_) => "Number",
                Value::Str(_) => "String",
                Value::Func(_) | Value::NativeFunc(_) => "Function",
                Value::Accessor(_) => "Undefined",
                Value::Obj(oid) => {
                    if self.heap.array_elements(oid).is_some() {
                        "Array"
                    } else if self.heap.find_prop_name(oid, "__megiBigInt").is_some()
                        || self.heap.find_prop_name(oid, "__bigintWrapper").is_some()
                    {
                        "BigInt"
                    } else {
                        "Object"
                    }
                }
            };
            let text = format!("[object {tag}]");
            return Value::Str(self.heap.intern(&text));
        }
        let args = &self.regs[args_begin..args_begin + argc];
        if id == 1161 || (1162..=1177).contains(&id) {
            return super::exec_data_view::data_view_builtin(
                id,
                this_val,
                args,
                &mut self.heap,
                self.global_obj,
            );
        }
        if (1178..=1182).contains(&id) {
            return super::exec_text_codec::text_codec_builtin(id, this_val, args, &mut self.heap);
        }
        if id == 515 || id == 516 {
            let value = self
                .heap
                .find_prop_name(
                    match this_val {
                        Value::Obj(object) => object,
                        _ => return Value::Undefined,
                    },
                    "value",
                )
                .unwrap_or(Value::Undefined);
            return if id == 515 {
                value
            } else {
                Value::Str(self.heap.intern(&value.format(&self.heap)))
            };
        }
        if id == 529 {
            return Value::Str(self.heap.intern("[object Object]"));
        }
        if id == 670 {
            let owned = args.to_vec();
            return self.wasm_instantiate(&owned);
        }
        if id == 671 {
            // ArrayBuffer.isView (ECMA-262 §25.1.3.2): true for typed-array
            // (byte-backed, non-ArrayBuffer) objects.
            let is_view = match args.first().copied() {
                Some(Value::Obj(object)) => self.heap.object(object).is_some_and(|o| {
                    o.bytes_kind != super::typed_data::KIND_ARRAY_BUFFER
                        && (self.heap.byte_view(object).is_some() || o.array_elements.is_some())
                }),
                _ => false,
            };
            return Value::Bool(is_view);
        }
        if (639..=643).contains(&id) {
            // Number.prototype family (ECMA-262 §21.1.3). `this` may be a
            // primitive number or a Number wrapper object holding `value`.
            let this_num = |this: Value, heap: &super::heap::Heap| -> f64 {
                match this {
                    Value::Int(i) => f64::from(i),
                    Value::Num(n) => n,
                    Value::Obj(object) => heap
                        .find_prop_name(object, "value")
                        .map_or(f64::NAN, |v| v.to_f64(heap)),
                    other => other.to_f64(heap),
                }
            };
            if id == 643 {
                return match this_val {
                    Value::Obj(object) => self
                        .heap
                        .find_prop_name(object, "value")
                        .unwrap_or(this_val),
                    other => other,
                };
            }
            if id == 639 && matches!(this_val, Value::Bool(_)) {
                let text = if this_val.to_bool(&self.heap) {
                    "true"
                } else {
                    "false"
                };
                return Value::Str(self.heap.intern(text));
            }
            let x = this_num(this_val, &self.heap);
            let radix = args.first().map_or(10.0, |v| v.to_f64(&self.heap));
            let text = match id {
                639 => number_to_string_radix(x, radix),
                640 => {
                    let digits = args
                        .first()
                        .map_or(0.0, |v| v.to_f64(&self.heap))
                        .trunc()
                        .clamp(0.0, 100.0) as u32;
                    number_to_fixed(x, digits)
                }
                641 => match args.first() {
                    Some(v) if !matches!(v, Value::Undefined) => {
                        let prec = v.to_f64(&self.heap).trunc().clamp(1.0, 100.0) as u32;
                        number_to_precision(x, prec)
                    }
                    _ => x.to_string(),
                },
                _ => match args.first() {
                    Some(v) if !matches!(v, Value::Undefined) => {
                        let digits = v.to_f64(&self.heap).trunc().clamp(0.0, 100.0) as u32;
                        number_to_exponential(x, Some(digits))
                    }
                    _ => number_to_exponential(x, None),
                },
            };
            return Value::Str(self.heap.intern(&text));
        }
        if id == 1104 {
            // Number.prototype.toLocaleString (native; no reachable
            // Number.prototype object exists for the prelude to patch).
            let owned = args.to_vec();
            return super::intl_format::number_to_locale(this_val, &owned, self);
        }
        if (1105..=1107).contains(&id) {
            let owned = args.to_vec();
            return super::intl_format::date_to_locale(id, this_val, &owned, self);
        }
        if (563..=580).contains(&id) {
            // Date instance getters (ECMA-262 §21.4.4): read the epoch-ms
            // slot installed by the constructor. Local getters use the UTC
            // fields (no timezone database in the VM; see date_calc).
            let ms = match this_val {
                Value::Obj(object) => self
                    .heap
                    .find_prop_name(object, "__dateMs")
                    .map_or(f64::NAN, |value| value.to_f64(&self.heap)),
                _ => f64::NAN,
            };
            if id == 563 {
                return Value::from_f64(ms);
            }
            let (year, month, day, hour, min, sec, milli, weekday) =
                super::date_calc::fields_from_epoch_ms(ms);
            return match id {
                564 | 572 => Value::Int(weekday as i32),
                565 | 573 => Value::Int(day as i32),
                566 | 574 => Value::Int(month as i32),
                567 | 575 => Value::Int(year as i32),
                568 | 576 => Value::Int(hour as i32),
                569 | 577 => Value::Int(min as i32),
                570 | 578 => Value::Int(sec as i32),
                571 | 579 => Value::Int(milli as i32),
                _ => Value::Str(self.heap.intern(&format!(
                    "{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{milli:03}Z",
                    month = month + 1
                ))),
            };
        }
        if id == 1221 || id == 1222 {
            let ms = match this_val {
                Value::Obj(object) => self
                    .heap
                    .find_prop_name(object, "__dateMs")
                    .map_or(f64::NAN, |value| value.to_f64(&self.heap)),
                _ => f64::NAN,
            };
            if id == 1222 {
                // No timezone database is available; local time equals UTC.
                return Value::Int(0);
            }
            if !ms.is_finite() {
                return Value::Str(self.heap.intern("Invalid Date"));
            }
            let (year, month, day, hour, min, sec, _, weekday) =
                super::date_calc::fields_from_epoch_ms(ms);
            const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let weekday = WEEKDAYS[usize::try_from(weekday.rem_euclid(7)).unwrap_or(0)];
            let month = MONTHS[usize::try_from(month.rem_euclid(12)).unwrap_or(0)];
            return Value::Str(self.heap.intern(&format!(
                "{weekday}, {day:02} {month} {year:04} {hour:02}:{min:02}:{sec:02} GMT"
            )));
        }
        if id == 528 {
            let text = match this_val {
                Value::Obj(object) => self
                    .heap
                    .find_prop_name(object, "__dateText")
                    .map(|value| value.format(&self.heap))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            return Value::Str(self.heap.intern(&text));
        }
        if id == 521 {
            let description = match this_val {
                Value::Obj(object) => self
                    .heap
                    .find_prop_name(object, "__symbolDesc")
                    .map(|value| value.format(&self.heap))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            return Value::Str(self.heap.intern(&format!("Symbol({description})")));
        }
        if id == 525 || id == 526 {
            // Object.getOwnPropertyDescriptor / getOwnPropertyNames
            // (ECMA-262 §19.1.2.4/§19.1.2.7): fast path here instead of the
            // host fallthrough below, which routes every call through the
            // full DOM host match (and returns Undefined today).
            let owned = args.to_vec();
            return object_descriptor_builtin(id, &owned, &mut self.heap);
        }
        if id == 522 {
            return object_builtin(id, this_val, args, &mut self.heap);
        }
        if id == 1158 || id == 1159 {
            let owned = args.to_vec();
            return object_builtin(id, this_val, &owned, &mut self.heap);
        }
        if id == 517 {
            let Value::Obj(object) = this_val else {
                return Value::Bool(false);
            };
            let key_value = args.first().copied().unwrap_or(Value::Undefined);
            let key = self.heap.index_key(key_value);
            return Value::Bool(
                self.heap
                    .object(object)
                    .is_some_and(|obj| self.heap.shape(obj.shape).owns(key)),
            );
        }
        if id == 523 {
            return Value::Str(self.heap.intern("function () { [native] }"));
        }
        if (125..=140).contains(&id) {
            return math_builtin(&mut self.heap, id, args);
        }
        if (241..=245).contains(&id) || (255..=256).contains(&id) || id == 259 {
            let owned = self.regs[args_begin..args_begin + argc].to_vec();
            return self.construct_builtin(id, &owned);
        }
        if id == 257 {
            let owned = self.regs[args_begin..args_begin + argc].to_vec();
            let result = self.heap.alloc_object(None);
            let marker_key = self.heap.intern("__megiProxy");
            self.heap.set_prop(result, marker_key, Value::Bool(true));
            let proxy_key = self.heap.intern("proxy");
            self.heap.set_prop(
                result,
                proxy_key,
                owned.first().copied().unwrap_or(Value::Undefined),
            );
            let revoke_key = self.heap.intern("revoke");
            self.heap
                .set_prop(result, revoke_key, Value::NativeFunc(258));
            return Value::Obj(result);
        }
        if id == 258 {
            return Value::Undefined;
        }
        if (247..=254).contains(&id) {
            let constant = match id {
                247 => std::f64::consts::PI,
                248 => std::f64::consts::E,
                249 => std::f64::consts::LN_2,
                250 => std::f64::consts::LN_10,
                251 => std::f64::consts::LOG2_E,
                252 => std::f64::consts::LOG10_E,
                253 => std::f64::consts::SQRT_2,
                _ => std::f64::consts::FRAC_1_SQRT_2,
            };
            return Value::from_f64(constant);
        }
        if id == 246 {
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0_u64, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
            return Value::from_f64(millis as f64);
        }
        if id == 1216 {
            // ECMA-262 §21.4.3.2: Date.parse applies ToString, then parses.
            let raw = args.first().copied().unwrap_or(Value::Undefined);
            let text = match self.string_of_units(raw) {
                Ok(units) => String::from_utf16_lossy(&units),
                Err(error) => {
                    self.last_error = Some(error);
                    return Value::Undefined;
                }
            };
            let parsed = super::date_calc::parse_iso_ms(&text)
                .or_else(|| text.trim().parse::<f64>().ok())
                .unwrap_or(f64::NAN);
            return Value::from_f64(parsed);
        }
        if id == 1217 {
            // ECMA-262 §23.1.3.34: Array.prototype[@@iterator] yields values.
            let items = match this_val {
                Value::Obj(oid) => self
                    .heap
                    .array_like_elements(oid)
                    .map(<[Value]>::to_vec)
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            return super::exec_collections::make_iterator(items, &mut self.heap);
        }
        match id {
            46 => {
                let millis = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0_u64, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
                Value::Str(self.heap.intern(&millis.to_string()))
            }
            47 => {
                let mut x = self.rng_state;
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                self.rng_state = x;
                // The shifted value fits in 53 bits, so the cast is exact.
                Value::from_f64((x >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0))
            }
            76 => {
                let body = self.fetch_response_body.clone().unwrap_or_default();
                Value::Str(self.heap.intern(&body))
            }
            0 | 71 | 72 => {
                // Space-joined argument stringification in WTF-16 units
                // (lone surrogates preserved end-to-end in the capture).
                let mut units: Vec<u16> = Vec::new();
                for (i, value) in args.iter().enumerate() {
                    if i > 0 {
                        units.push(32);
                    }
                    units.extend(value.format_units(&self.heap));
                }
                // Bound page-controlled console text at the source
                // (host MAX_CONSOLE_MESSAGE_BYTES/ENTRIES parity): cap the
                // decoded byte length on a scalar boundary.
                let decoded = String::from_utf16_lossy(&units);
                if decoded.len() > 8192 {
                    let mut end = 8192;
                    while end > 0 && !decoded.is_char_boundary(end) {
                        end -= 1;
                    }
                    units.truncate(decoded[..end].encode_utf16().count());
                }
                let prefix: &[u16] = match id {
                    71 => &[91, 119, 97, 114, 110, 93, 32],
                    72 => &[91, 101, 114, 114, 111, 114, 93, 32],
                    _ => &[],
                };
                let mut entry: Vec<u16> = Vec::with_capacity(prefix.len() + units.len());
                entry.extend_from_slice(prefix);
                entry.extend_from_slice(&units);
                if self.console_log.len() >= 4096 {
                    self.console_log.remove(0);
                }
                self.console_log.push(entry);
                Value::Undefined
            }
            1 => Value::from_f64(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .floor(),
            ),
            2 => Value::from_f64(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .ceil(),
            ),
            3 => Value::from_f64(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .abs(),
            ),
            4 => Value::from_f64(
                args.iter()
                    .map(|v| v.to_f64(&self.heap))
                    .fold(f64::NEG_INFINITY, f64::max),
            ),
            5 => Value::from_f64(
                args.iter()
                    .map(|v| v.to_f64(&self.heap))
                    .fold(f64::INFINITY, f64::min),
            ),
            6 => Value::from_f64(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .sqrt(),
            ),
            7 => Value::Bool(matches!(
                args.first().copied(),
                Some(Value::Obj(oid)) if self.heap.array_elements(oid).is_some()
            )),
            8 => {
                // ECMA-262 §19.1.2.14: own enumerable string keys in order.
                let mut keys = Vec::new();
                if let Some(Value::Obj(id)) = args.first().copied() {
                    let mut props: Vec<(u32, super::value::StrId)> = self
                        .heap
                        .object(id)
                        .map(|object| {
                            self.heap
                                .shape(object.shape)
                                .props
                                .iter()
                                .map(|&(key, slot)| (slot, key))
                                .collect()
                        })
                        .unwrap_or_default();
                    props.sort_unstable_by_key(|(slot, _)| *slot);
                    keys.extend(
                        props
                            .into_iter()
                            .filter(|(_, key)| {
                                self.heap.is_enumerable(id, *key)
                                    && !self.heap.get_str(*key).starts_with("\u{0}symbol:")
                            })
                            .map(|(_, key)| Value::Str(key)),
                    );
                    // ECMA-262 7.3.19: integer indices first, ascending.
                    keys.sort_by_key(|value| {
                        let Value::Str(sid) = *value else {
                            return (1, 0);
                        };
                        let text = self.heap.get_str(sid);
                        match text.parse::<u32>() {
                            Ok(index) if index < u32::MAX && text == index.to_string() => {
                                (0, index)
                            }
                            _ => (1, 0),
                        }
                    });
                }
                Value::Obj(self.heap.alloc_array(keys))
            }
            9 => Value::Bool(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .is_nan(),
            ),
            1108 => Value::Bool(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap)
                    .is_finite(),
            ),
            10 => {
                let pushed: Vec<Value> = args.to_vec();
                if let Value::Obj(oid) = this_val
                    && let Some(obj) = self.heap.object_mut(oid)
                    && let Some(elems) = &mut obj.array_elements
                {
                    elems.extend(pushed);
                    return Value::Int(elems.len() as i32);
                }
                Value::Undefined
            }
            11 => {
                let text = args
                    .first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .format(&self.heap);
                let radix = args
                    .get(1)
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_i32(&self.heap);
                Value::from_f64(global_parse_int(&text, radix))
            }
            12 => {
                let text = args
                    .first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .format(&self.heap);
                Value::from_f64(global_parse_float(&text))
            }
            13 => {
                let value = args.first().copied().unwrap_or(Value::Undefined);
                // ECMA-262 §7.1.17: ToString via ToPrimitive (custom hooks run;
                // Error objects stringify as `Name: message` through their
                // toString method, never the bare message).
                match self.string_of_units(value) {
                    Ok(units) => Value::Str(self.heap.intern_units(&units)),
                    Err(error) => {
                        self.last_error = Some(error);
                        Value::Undefined
                    }
                }
            }
            1084..=1087 => {
                let owned = args.to_vec();
                uri_builtin(id, &owned, self)
            }
            14 => Value::from_f64(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_f64(&self.heap),
            ),
            15 => Value::Bool(
                args.first()
                    .copied()
                    .unwrap_or(Value::Undefined)
                    .to_bool(&self.heap),
            ),
            16 => Value::from_f64(args.first().copied().map_or(f64::NAN, |v| {
                let n = v.to_f64(&self.heap);
                if n.is_finite() { (n + 0.5).floor() } else { n }
            })),
            17 => Value::from_f64(
                args.first()
                    .copied()
                    .map_or(f64::NAN, |v| v.to_f64(&self.heap).trunc()),
            ),
            18 => Value::from_f64(args.first().copied().map_or(f64::NAN, |v| {
                let n = v.to_f64(&self.heap);
                if n == 0.0 || n.is_nan() {
                    n
                } else {
                    n.signum()
                }
            })),
            19 => {
                let base = args
                    .first()
                    .copied()
                    .map_or(f64::NAN, |v| v.to_f64(&self.heap));
                let exponent = args
                    .get(1)
                    .copied()
                    .map_or(f64::NAN, |v| v.to_f64(&self.heap));
                Value::from_f64(base.powf(exponent))
            }
            81 => set_builtin(81, this_val, args, &mut self.heap),
            102 => {
                // Bound form (promise resolve): args[0] is the promise.
                if let Some(Value::Obj(promise)) = args.first().copied()
                    && (super::exec_promise::is_pending_our_promise(&self.heap, promise)
                        || super::exec_promise::promise_state(&self.heap, promise).is_some())
                {
                    let value = args.get(1).copied().unwrap_or(Value::Undefined);
                    self.settle_promise(promise, value, false);
                }
                Value::Undefined
            }
            103 => {
                if let Some(Value::Obj(promise)) = args.first().copied()
                    && (super::exec_promise::is_pending_our_promise(&self.heap, promise)
                        || super::exec_promise::promise_state(&self.heap, promise).is_some())
                {
                    let value = args.get(1).copied().unwrap_or(Value::Undefined);
                    self.settle_promise(promise, value, true);
                }
                Value::Undefined
            }
            85 => map_builtin(85, this_val, args, &mut self.heap),
            1199 | 1200 => iterator_builtin(id, this_val, &mut self.heap),
            1188..=1191 => weak_collections_builtin(id, this_val, args, &mut self.heap),
            90..=92 => error_builtin(id, this_val, args, &mut self.heap),
            96 => {
                // Number.isNaN (ECMA-262 §21.1.2.3): no coercion — only the
                // numeric NaN value itself qualifies.
                let value = args.first().copied().unwrap_or(Value::Undefined);
                Value::Bool(matches!(value, Value::Num(n) if n.is_nan()))
            }
            94 | 95 => {
                let value = args.first().copied().unwrap_or(Value::Undefined);
                let number = value.to_f64(&self.heap);
                if id == 94 {
                    Value::Bool(number.is_finite() && number.fract() == 0.0)
                } else {
                    Value::Bool(number.is_finite())
                }
            }
            _ => {
                // Callback-taking Array.prototype ids live alongside host ids,
                // so dispatch them explicitly before the generic host fallback.
                if (82..=84).contains(&id) || (1206..=1208).contains(&id) {
                    let owned = args.to_vec();
                    return set_builtin(id, this_val, &owned, &mut self.heap);
                }
                if id == 122 || id == 1231 {
                    return array_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 121 {
                    return array_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 121 {
                    return array_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 120 {
                    return array_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 119 {
                    return array_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 124 {
                    return object_builtin(id, this_val, args, &mut self.heap);
                }
                if id == 1209 {
                    let owned = args.to_vec();
                    return object_builtin(id, this_val, &owned, &mut self.heap);
                }
                if (117..=118).contains(&id) {
                    let owned = args.to_vec();
                    return object_builtin(id, this_val, &owned, &mut self.heap);
                }
                if id == 1210 {
                    let owned = args.to_vec();
                    return object_builtin(id, this_val, &owned, &mut self.heap);
                }
                if (86..=89).contains(&id) || (1195..=1198).contains(&id) {
                    let owned = args.to_vec();
                    return map_builtin(id, this_val, &owned, &mut self.heap);
                }
                if id == 93 {
                    let owned = args.to_vec();
                    return error_builtin(id, this_val, &owned, &mut self.heap);
                }
                if (1084..=1087).contains(&id) {
                    let owned = args.to_vec();
                    return uri_builtin(id, &owned, self);
                }
                if (112..=116).contains(&id) || id == 607 || id == 1083 || id == 1213 || id == 1230
                {
                    let owned = args.to_vec();
                    return string_builtin(id, this_val, &owned, self);
                }
                if (108..=110).contains(&id) {
                    let owned = args.to_vec();
                    return regexp_builtin(id, this_val, &owned, &mut self.heap);
                }
                if (99..=101).contains(&id) || id == 111 || id == 500 || id == 1218 {
                    let owned = args.to_vec();
                    return promise_builtin(id, this_val, &owned, self);
                }
                if (48..=51).contains(&id) || (77..=80).contains(&id) || id == 107 || id == 123 {
                    let owned = args.to_vec();
                    return array_callback_builtin(id, this_val, owned, self);
                }
                // Custom-element APIs are dispatched directly from the VM so
                // calls made from inside a Proxy trap remain re-entrant: a
                // host call would find `self.host` taken (ECMA-262 §10.5.8).
                if (975..=978).contains(&id)
                    && let Some((state, document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return super::dom_custom_elements::handle_custom_element_api(
                        id, &owned, &state, &document, self,
                    );
                }
                if id == 530 {
                    // String.fromCharCode: arguments are UTF-16 code units
                    // (ToUint16), so surrogate pairs form astral characters.
                    let units: Vec<u16> = args
                        .iter()
                        .map(|value| value.to_f64(&self.heap) as u32 as u16)
                        .collect();
                    return Value::Str(self.heap.intern_units(&units));
                }
                if id == 1183 {
                    // String.fromCodePoint (ECMA-262 §21.1.2.2): ToNumber each
                    // argument, require an integral code point in [0, 0x10FFFF],
                    // and either emit one UTF-16 unit or a surrogate pair.
                    let mut units = Vec::with_capacity(args.len() * 2);
                    for value in args {
                        let number = value.to_f64(&self.heap);
                        if !number.is_finite()
                            || number.fract() != 0.0
                            || number < 0.0
                            || number > 0x10_FFFF as f64
                        {
                            let message = Value::Str(self.heap.intern("Invalid code point"));
                            let error = super::exec_collections::error_builtin(
                                92,
                                Value::Undefined,
                                &[message],
                                &mut self.heap,
                            );
                            self.last_error = Some(VmError::Thrown(error));
                            return Value::Undefined;
                        }
                        let code_point = number as u32;
                        if code_point <= 0xFFFF {
                            units.push(code_point as u16);
                        } else {
                            let offset = code_point - 0x1_0000;
                            units.push(0xD800 + (offset >> 10) as u16);
                            units.push(0xDC00 + (offset & 0x3FF) as u16);
                        }
                    }
                    return Value::Str(self.heap.intern_units(&units));
                }
                if id == 1185 {
                    // Symbol.for (ECMA-262 §20.4.2.2): the global symbol
                    // registry keys symbols by their string description.
                    let key = args
                        .first()
                        .copied()
                        .unwrap_or(Value::Undefined)
                        .format(&self.heap);
                    let registry_key = "__megiSymbolRegistry";
                    let registry = match self.heap.find_prop_name(self.global_obj, registry_key) {
                        Some(Value::Obj(id)) => id,
                        _ => {
                            let registry = self.heap.alloc_object(None);
                            let name = self.heap.intern(registry_key);
                            self.heap
                                .set_prop(self.global_obj, name, Value::Obj(registry));
                            registry
                        }
                    };
                    if let Some(existing) = self.heap.find_prop_name(registry, &key) {
                        return existing;
                    }
                    let description = Value::Str(self.heap.intern(&key));
                    let symbol = self.construct_builtin(255, &[description]);
                    if let Value::Obj(symbol_id) = symbol {
                        let symbol_key_marker = self.heap.intern("__megiSymbolKey");
                        self.heap
                            .set_prop(symbol_id, symbol_key_marker, description);
                    }
                    let key_id = self.heap.intern(&key);
                    self.heap.set_prop(registry, key_id, symbol);
                    return symbol;
                }
                if id == 1186 {
                    // Symbol.keyFor (ECMA-262 §20.4.2.5): only symbols
                    // created through Symbol.for have a registry key.
                    let argument = args.first().copied().unwrap_or(Value::Undefined);
                    if let Value::Obj(symbol_id) = argument {
                        let is_symbol = self
                            .heap
                            .find_prop_name(symbol_id, "__megiSymbol")
                            .is_some();
                        if !is_symbol {
                            let message =
                                Value::Str(self.heap.intern("Symbol.keyFor requires a symbol"));
                            let error = super::exec_collections::error_builtin(
                                91,
                                Value::Undefined,
                                &[message],
                                &mut self.heap,
                            );
                            self.last_error = Some(VmError::Thrown(error));
                            return Value::Undefined;
                        }
                        if let Some(key) = self.heap.find_prop_name(symbol_id, "__megiSymbolKey") {
                            return key;
                        }
                        return Value::Undefined;
                    }
                    let message = Value::Str(self.heap.intern("Symbol.keyFor requires a symbol"));
                    let error = super::exec_collections::error_builtin(
                        91,
                        Value::Undefined,
                        &[message],
                        &mut self.heap,
                    );
                    self.last_error = Some(VmError::Thrown(error));
                    return Value::Undefined;
                }
                if id == 1187 {
                    // Internal module hook: attaches the live import-binding
                    // environment to a function literal, so lexical shadowing
                    // (parameters, locals, nested functions) resolves through
                    // the VM's normal environment chain instead of source
                    // rewriting (ECMA-262 §16.2.1.6.2).
                    let function = args.first().copied().unwrap_or(Value::Undefined);
                    let scope = args.get(1).copied().unwrap_or(Value::Undefined);
                    let (Value::Func(func_id), Value::Obj(scope_id)) = (function, scope) else {
                        let message = Value::Str(self.heap.intern("Invalid module scope binding"));
                        let error = super::exec_collections::error_builtin(
                            91,
                            Value::Undefined,
                            &[message],
                            &mut self.heap,
                        );
                        self.last_error = Some(VmError::Thrown(error));
                        return Value::Undefined;
                    };
                    let Some(template) = self.heap.function(func_id).cloned() else {
                        return Value::Undefined;
                    };
                    let closure = JsFunction {
                        captured_env: Some(scope_id),
                        prototype: None,
                        ..template
                    };
                    return Value::Func(self.heap.alloc_function(closure));
                }
                if id == 1072 {
                    // `reportError` (WHATWG HTML §8.1.3.7.6): report the
                    // exception through the console capture without throwing.
                    let mut units: Vec<u16> = match args.first() {
                        Some(Value::Str(sid)) => self.heap.get_units(*sid).to_vec(),
                        Some(Value::Obj(oid)) => match self.heap.find_prop_name(*oid, "message") {
                            Some(Value::Str(sid)) => self.heap.get_units(sid).to_vec(),
                            Some(other) => other.format_units(&self.heap),
                            None => Value::Obj(*oid).format_units(&self.heap),
                        },
                        Some(other) => other.format_units(&self.heap),
                        None => Vec::new(),
                    };
                    let decoded = String::from_utf16_lossy(&units);
                    if decoded.len() > 8192 {
                        let mut end = 8192;
                        while end > 0 && !decoded.is_char_boundary(end) {
                            end -= 1;
                        }
                        units.truncate(decoded[..end].encode_utf16().count());
                    }
                    let mut entry: Vec<u16> = Vec::with_capacity(8 + units.len());
                    entry.extend_from_slice(&[91, 101, 114, 114, 111, 114, 93, 32]);
                    entry.extend_from_slice(&units);
                    if self.console_log.len() >= 4096 {
                        self.console_log.remove(0);
                    }
                    self.console_log.push(entry);
                    return Value::Undefined;
                }
                if id == 350 || id == 351 {
                    // WebIDL DOMString conversion: ToString (invokes custom
                    // `toString` hooks, ECMA-262 §7.1.17).
                    let raw = args.first().copied().unwrap_or(Value::Undefined);
                    let input = match self.string_of_units(raw) {
                        Ok(units) => units,
                        Err(error) => {
                            self.last_error = Some(error);
                            return Value::Undefined;
                        }
                    };
                    if id == 351 {
                        // WindowOrWorkerGlobalScope.btoa: Latin-1 code units,
                        // not UTF-8 bytes (HTML §8.3.1).
                        let mut bytes = Vec::with_capacity(input.len());
                        for unit in &input {
                            if *unit > 255 {
                                self.last_error = Some(self.invalid_character_error());
                                return Value::Undefined;
                            }
                            bytes.push(*unit as u8);
                        }
                        const TABLE: &[u8; 64] =
                            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
                        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
                        for chunk in bytes.chunks(3) {
                            let n = (u32::from(chunk[0]) << 16)
                                | (u32::from(chunk.get(1).copied().unwrap_or(0)) << 8)
                                | u32::from(chunk.get(2).copied().unwrap_or(0));
                            out.push(TABLE[((n >> 18) & 63) as usize] as char);
                            out.push(TABLE[((n >> 12) & 63) as usize] as char);
                            out.push(if chunk.len() > 1 {
                                TABLE[((n >> 6) & 63) as usize] as char
                            } else {
                                '='
                            });
                            out.push(if chunk.len() > 2 {
                                TABLE[(n & 63) as usize] as char
                            } else {
                                '='
                            });
                        }
                        return Value::Str(self.heap.intern(&out));
                    }
                    // atob: WHATWG forgiving-base64 decode (§8.3.2): drop
                    // ASCII whitespace, drop up to two trailing `=` when the
                    // length is divisible by 4, reject length % 4 == 1 and
                    // any remaining non-alphabet byte, then decode 6-bit
                    // groups (map each byte to its Latin-1 code point).
                    // Forgiving-base64 operates on code units: ASCII
                    // whitespace drops, any unit > 0x7F is invalid.
                    let mut text: Vec<u8> = Vec::new();
                    for &unit in &input {
                        if matches!(unit, 32 | 9 | 10 | 12 | 13) {
                            continue;
                        }
                        match u8::try_from(unit) {
                            Ok(byte) => text.push(byte),
                            Err(_) => {
                                self.last_error = Some(self.invalid_character_error());
                                return Value::Undefined;
                            }
                        }
                    }
                    if text.len().is_multiple_of(4) {
                        for _ in 0..2 {
                            if text.last() == Some(&b'=') {
                                text.pop();
                            } else {
                                break;
                            }
                        }
                    }
                    let value = |byte: u8| -> Option<u32> {
                        Some(match byte {
                            b'A'..=b'Z' => u32::from(byte - b'A'),
                            b'a'..=b'z' => u32::from(byte - b'a' + 26),
                            b'0'..=b'9' => u32::from(byte - b'0' + 52),
                            b'+' => 62,
                            b'/' => 63,
                            _ => return None,
                        })
                    };
                    if text.len() % 4 == 1 || text.iter().any(|byte| value(*byte).is_none()) {
                        self.last_error = Some(self.invalid_character_error());
                        return Value::Undefined;
                    }
                    let mut decoded: Vec<u16> = Vec::new();
                    let (mut buffer, mut bits) = (0_u32, 0_u32);
                    for byte in text {
                        buffer = (buffer << 6) | value(byte).expect("alphabet checked above");
                        bits += 6;
                        if bits >= 8 {
                            bits -= 8;
                            let code = (buffer >> bits) & 0xff;
                            decoded.push(code as u16);
                        }
                    }
                    return Value::Str(self.heap.intern_units(&decoded));
                }
                if id == 550 {
                    let length = args
                        .first()
                        .copied()
                        .unwrap_or(Value::Undefined)
                        .to_f64(&self.heap)
                        .max(0.0) as usize;
                    let elements = vec![Value::Int(0); length.min(1_000_000)];
                    return Value::Obj(self.heap.alloc_array(elements));
                }
                // dispatchEvent reroutes here so listeners dispatched from
                // it can themselves call host natives (the host is taken
                // while WebDomHost::call frames this dispatch).
                if id == 333
                    && let Some((state, document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    if let Some(Value::Obj(ev_oid)) = owned.first().copied()
                        && !super::dom_event_ctor::is_dispatchable_object(self, ev_oid)
                    {
                        super::dom_interfaces::throw_named(
                            self,
                            "TypeError",
                            "Failed to execute 'dispatchEvent' on 'EventTarget': parameter 1 is not of type 'Event'.",
                        );
                        return Value::Undefined;
                    }
                    let data = {
                        let st = state
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let target = super::dom_host_state::resolve_listener_target(
                            this_val, &st, &self.heap,
                        );
                        match owned.first().copied() {
                            Some(Value::Obj(ev_oid)) => {
                                let tkey = self.heap.intern("type");
                                let ty = self
                                    .heap
                                    .get_prop(ev_oid, tkey)
                                    .map_or_else(String::new, |(v, _)| v.format(&self.heap));
                                let bubbles = super::dom_host_state::prop_by_name(
                                    ev_oid, "bubbles", &self.heap,
                                )
                                .is_some_and(|v| v.to_bool(&self.heap));
                                Some((target, ev_oid, ty, bubbles))
                            }
                            other => {
                                let ty = other.map_or_else(String::new, |v| v.format(&self.heap));
                                if ty.is_empty() {
                                    None
                                } else {
                                    let ev = self.heap.alloc_object(None);
                                    let tk = self.heap.intern("type");
                                    let tv = self.heap.intern(&ty);
                                    self.heap.set_prop(ev, tk, Value::Str(tv));
                                    Some((target, ev, ty, false))
                                }
                            }
                        }
                    };
                    let Some((target, ev_oid, ty, bubbles)) = data else {
                        return Value::Undefined;
                    };
                    return match super::dom_events::dispatch_existing_event(
                        self, &document, &state, target, ev_oid, &ty, bubbles,
                    ) {
                        Ok(not_prevented) => Value::Bool(not_prevented),
                        Err(error) => {
                            self.last_error = Some(error);
                            Value::Undefined
                        }
                    };
                }
                // Event control natives run inside listeners dispatched
                // from a host call (dispatchEvent), when `self.host` is
                // taken: handle them here like custom elements above.
                if id == 1076 {
                    let owned = args.to_vec();
                    return super::dom_event_ctor::init_event(self, this_val, &owned);
                }
                if id == 470
                    && let Some((state, _document)) = self.dom_state.clone()
                {
                    // location.href getter while the host is taken (reroute).
                    let url = state
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .url
                        .clone();
                    return Value::Str(self.heap.intern(&url));
                }
                if id == 1082
                    && let Some((state, _document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return super::dom_abort::handle_abort_api(id, this_val, &owned, &state, self);
                }
                if (1112..=1129).contains(&id)
                    && let Some((_state, document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return if (1112..=1115).contains(&id) {
                        super::dom_cssom::handle_adopted_api(id, this_val, &owned, &document, self)
                    } else {
                        super::dom_cssom::handle_sheet_api(id, this_val, &owned, &document, self)
                    };
                }
                if (1088..=1090).contains(&id)
                    && let Some((state, document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return super::dom_xhr_ws::handle_xhr_method(
                        id, this_val, &owned, &state, &document, self,
                    );
                }
                if (1091..=1095).contains(&id) {
                    // FormData iterators driven from Array.from while the
                    // host is taken by the outer host call.
                    let owned = args.to_vec();
                    return super::dom_form_data::handle_form_data_method(
                        id, this_val, &owned, self,
                    );
                }
                if ((1077..=1080).contains(&id) || (1096..=1103).contains(&id))
                    && let Some((state, document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return super::dom_validity::handle_validity(
                        id, this_val, &owned, &state, &document, self,
                    );
                }
                if matches!(id, 431 | 432 | 1070) {
                    if let Value::Obj(ev_oid) = this_val {
                        let cancelable = {
                            let k = self.heap.intern("cancelable");
                            self.heap
                                .get_prop(ev_oid, k)
                                .is_none_or(|(v, _)| v.to_bool(&self.heap))
                        };
                        let passive = super::dom_host_state::prop_by_name(
                            ev_oid,
                            "__megiPassive",
                            &self.heap,
                        )
                        .is_some_and(|v| v.to_bool(&self.heap));
                        let allow = id != 431 || (cancelable && !passive);
                        if allow {
                            let key_name = match id {
                                431 => "defaultPrevented",
                                432 => "__stopped",
                                _ => "__stoppedImmediate",
                            };
                            let k = self.heap.intern(key_name);
                            self.heap.set_prop(ev_oid, k, Value::Bool(true));
                            if id == 1070 {
                                let sk = self.heap.intern("__stopped");
                                self.heap.set_prop(ev_oid, sk, Value::Bool(true));
                            }
                        }
                    }
                    return Value::Undefined;
                }
                if (1233..=1234).contains(&id) {
                    return super::dom_iterables::indexed_iterator(id, this_val, self);
                }
                if (1254..=1255).contains(&id)
                    && let Some((state, _document)) = self.dom_state.clone()
                {
                    let owned = args.to_vec();
                    return super::dom_fonts_api::font_hook(id, &owned, &state, self);
                }
                if (1141..=1146).contains(&id) {
                    let owned = args.to_vec();
                    return super::dom_xr::handle_xr_api(id, this_val, &owned, self);
                }
                if (1147..=1157).contains(&id) {
                    let owned = args.to_vec();
                    return super::dom_webrtc::handle_rtc_api(id, this_val, &owned, self);
                }
                if (1130..=1140).contains(&id) {
                    let owned = args.to_vec();
                    return super::wasm_api::handle_wasm_api(id, this_val, &owned, self);
                }
                if id >= 52 {
                    let owned = args.to_vec();
                    let mut host = self.host.take();
                    let result = if let Some(host) = host.as_mut() {
                        host.call(id, this_val, &owned, self)
                    } else {
                        Value::Undefined
                    };
                    self.host = host;
                    return result;
                }
                if id >= 48 {
                    let owned = args.to_vec();
                    return array_callback_builtin(id, this_val, owned, self);
                }
                let owned = args.to_vec();
                let value = string_builtin(id, this_val, &owned, self);
                if value != Value::Undefined {
                    return value;
                }
                let value = array_builtin(id, this_val, &owned, &mut self.heap);
                if value != Value::Undefined {
                    return value;
                }
                let value = object_builtin(id, this_val, &owned, &mut self.heap);
                if value != Value::Undefined {
                    return value;
                }
                json_builtin(id, &owned, &mut self.heap)
            }
        }
    }

    pub(super) fn num_bin(
        &mut self,
        base: usize,
        dst: u16,
        lhs: u16,
        rhs: u16,
        f: fn(f64, f64) -> f64,
    ) {
        let a = self.regs[base + lhs as usize].to_f64(&self.heap);
        let b = self.regs[base + rhs as usize].to_f64(&self.heap);
        self.regs[base + dst as usize] = Value::from_f64(f(a, b));
    }

    pub(super) fn bit_bin(
        &mut self,
        base: usize,
        dst: u16,
        lhs: u16,
        rhs: u16,
        f: fn(i32, i32) -> i32,
    ) {
        let a = self.regs[base + lhs as usize].to_i32(&self.heap);
        let b = self.regs[base + rhs as usize].to_i32(&self.heap);
        self.regs[base + dst as usize] = Value::Int(f(a, b));
    }

    pub(super) fn cmp_bin(
        &mut self,
        base: usize,
        dst: u16,
        lhs: u16,
        rhs: u16,
        f: fn(f64, f64) -> bool,
    ) {
        let a = self.regs[base + lhs as usize];
        let b = self.regs[base + rhs as usize];
        let res = if let (Value::Str(sa), Value::Str(sb)) = (a, b) {
            let la = self.heap.get_str(sa);
            let lb = self.heap.get_str(sb);
            la < lb && f(0.0, 1.0)
                || la <= lb && f(0.0, 0.0) && !f(1.0, 0.0)
                || la > lb && f(1.0, 0.0)
                || la >= lb && f(0.0, 0.0) && !f(0.0, 1.0)
        } else {
            f(a.to_f64(&self.heap), b.to_f64(&self.heap))
        };
        self.regs[base + dst as usize] = Value::Bool(res);
    }

    pub(super) fn abstract_eq(&self, a: Value, b: Value) -> bool {
        if matches!(
            (a, b),
            (Value::Null, Value::Undefined) | (Value::Undefined, Value::Null)
        ) {
            return true;
        }
        if a.strict_eq(b) {
            return true;
        }
        match (a, b) {
            (Value::Str(_), Value::Int(_) | Value::Num(_))
            | (Value::Int(_) | Value::Num(_), Value::Str(_))
            | (Value::Bool(_), _)
            | (_, Value::Bool(_)) => a.to_f64(&self.heap) == b.to_f64(&self.heap),
            _ => false,
        }
    }
}

impl Vm {
    /// `WebAssembly.instantiate(bytes, imports?)` (JS API §1): decodes the
    /// module, resolves imports against the given object, applies data
    /// segments, runs the start function, and fulfills with
    /// `{ module, instance }`. Failures reject with Compile/Link/Runtime
    /// error objects by name.
    pub(super) fn wasm_instantiate(&mut self, args: &[Value]) -> Value {
        super::wasm_api::instantiate_promise(self, args)
    }

    /// Calls an exported wasm function by (instance wrapper, function index).
    pub(super) fn call_wasm_exported(
        &mut self,
        instance_id: super::value::ObjId,
        func_idx: u32,
        args: Vec<super::wasm_interp::WasmValue>,
    ) -> Result<Value, super::token::VmError> {
        let Some((state, _doc)) = self.dom_state.clone() else {
            return Err(super::token::VmError::Type(
                "wasm instance has no host state".to_owned(),
            ));
        };
        let mut instance = {
            let mut st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            st.wasm_instances
                .remove(&instance_id)
                .ok_or_else(|| super::token::VmError::Type("unknown wasm instance".to_owned()))?
        };
        super::wasm_memory::sync_memory_in(self, instance_id, &mut instance);
        let result = super::wasm_exec::call_wasm(self, &mut instance, func_idx, args);
        let last_error = self.last_error.take();
        super::wasm_memory::sync_memory_out(self, instance_id, &instance);
        state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .wasm_instances
            .insert(instance_id, instance);
        if let Some(error) = last_error {
            return Err(error);
        }
        match result {
            Ok(values) => Ok(values
                .first()
                .copied()
                .map_or(Value::Undefined, |v| v.to_js())),
            Err(message) => {
                let message_value = Value::Str(self.heap.intern(&message));
                let error = error_builtin(90, Value::Undefined, &[message_value], &mut self.heap);
                if let Value::Obj(object) = error {
                    let name_key = self.heap.intern("name");
                    let name_id = self.heap.intern("RuntimeError");
                    self.heap.set_prop(object, name_key, Value::Str(name_id));
                }
                Err(super::token::VmError::Thrown(error))
            }
        }
    }
}

/// `Object.getOwnPropertyDescriptor(obj, key)` (525, §19.1.2.4) and
/// `Object.getOwnPropertyNames(obj)` (526, §19.1.2.7) over own properties.
fn object_descriptor_builtin(id: u16, args: &[Value], heap: &mut Heap) -> Value {
    let Some(Value::Obj(target)) = args.first().copied() else {
        return Value::Undefined;
    };
    if id == 526 {
        let props = super::exec_object::own_properties(target, heap);
        let mut names = Vec::with_capacity(props.len());
        for (k, _) in props {
            let key = heap.get_str(k);
            if key.starts_with('\u{0}')
                || matches!(
                    key.as_str(),
                    "__megiIterator" | "__megiAsyncIterator" | "__megiToPrimitive"
                )
            {
                continue;
            }
            names.push(Value::Str(heap.intern(&key)));
        }
        return Value::Obj(heap.alloc_array(names));
    }
    let Some(key_val) = args.get(1).copied() else {
        return Value::Undefined;
    };
    let key = heap.index_key(key_val);
    // Own properties only (ECMA-262 §19.1.2.4): read the slot straight from
    // the target's shape instead of walking the prototype chain via get_prop
    // and re-checking ownership afterwards.
    let Some(value) = heap.object(target).and_then(|obj| {
        let shape = heap.shape(obj.shape);
        shape
            .slot_of(key)
            .and_then(|slot| obj.slots.get(slot as usize).copied())
    }) else {
        return Value::Undefined;
    };
    let desc = heap.alloc_object(None);
    match value {
        Value::Accessor(aid) => {
            let acc = heap.accessor(aid).unwrap_or(super::value::Accessor {
                get: None,
                set: None,
            });
            for (name, v) in [
                ("get", acc.get.unwrap_or(Value::Undefined)),
                ("set", acc.set.unwrap_or(Value::Undefined)),
            ] {
                let k = heap.intern(name);
                heap.set_prop(desc, k, v);
            }
        }
        _ => {
            let vk = heap.intern("value");
            heap.set_prop(desc, vk, value);
            let wk = heap.intern("writable");
            heap.set_prop(desc, wk, Value::Bool(true));
        }
    }
    let ek = heap.intern("enumerable");
    heap.set_prop(desc, ek, Value::Bool(heap.is_enumerable(target, key)));
    let ck = heap.intern("configurable");
    heap.set_prop(desc, ck, Value::Bool(true));
    Value::Obj(desc)
}
