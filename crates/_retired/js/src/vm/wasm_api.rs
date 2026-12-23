//! `WebAssembly` JS API surface (namespace objects, Module/Instance/
//! Memory constructors, validation and introspection) for the native VM,
//! on top of the MVP interpreter in `wasm_interp`/`wasm_exec`.

use std::sync::PoisonError;

use super::Vm;
use super::dom_host_state::prop_by_name;
use super::value::{ObjId, Value};
use super::wasm_interp::{ExportKind, ImportKind, Module};

const PAGE: usize = 65_536;

fn bytes_of(vm: &Vm, value: Value) -> Option<Vec<u8>> {
    let Value::Obj(id) = value else {
        return None;
    };
    if let Some((_, _, window)) = vm.heap.typed_window(id) {
        return Some(window.to_vec());
    }
    vm.heap
        .array_elements(id)
        .map(|elements| elements.iter().map(|v| v.to_f64(&vm.heap) as u8).collect())
}

fn set_str(vm: &mut Vm, obj: ObjId, name: &str, text: &str) {
    let key = vm.heap.intern(name);
    let value = vm.heap.intern(text);
    vm.heap.set_prop(obj, key, Value::Str(value));
}

fn set_val(vm: &mut Vm, obj: ObjId, name: &str, value: Value) {
    let key = vm.heap.intern(name);
    vm.heap.set_prop(obj, key, value);
}

fn proto_cached(vm: &mut Vm, key_name: &str) -> Option<ObjId> {
    let key = vm.heap.intern(key_name);
    match vm.heap.get_prop(vm.global_obj, key) {
        Some((Value::Obj(proto), _)) => Some(proto),
        _ => None,
    }
}

fn module_proto(vm: &mut Vm) -> ObjId {
    if let Some(proto) = proto_cached(vm, "__MegiWasmModuleProto") {
        return proto;
    }
    let proto = vm.heap.alloc_object(None);
    set_val(vm, proto, "constructor", Value::NativeFunc(1131));
    let key = vm.heap.intern("__MegiWasmModuleProto");
    vm.heap.set_prop(vm.global_obj, key, Value::Obj(proto));
    proto
}

fn instance_proto(vm: &mut Vm) -> ObjId {
    if let Some(proto) = proto_cached(vm, "__MegiWasmInstanceProto") {
        return proto;
    }
    let proto = vm.heap.alloc_object(None);
    set_val(vm, proto, "constructor", Value::NativeFunc(1132));
    let key = vm.heap.intern("__MegiWasmInstanceProto");
    vm.heap.set_prop(vm.global_obj, key, Value::Obj(proto));
    proto
}

fn memory_proto(vm: &mut Vm) -> ObjId {
    if let Some(proto) = proto_cached(vm, "__MegiWasmMemoryProto") {
        return proto;
    }
    let proto = vm.heap.alloc_object(None);
    set_val(vm, proto, "constructor", Value::NativeFunc(1140));
    set_val(vm, proto, "grow", Value::NativeFunc(1135));
    super::dom_host_state::install_accessor(&mut vm.heap, proto, "buffer", Some(1136), None);
    let key = vm.heap.intern("__MegiWasmMemoryProto");
    vm.heap.set_prop(vm.global_obj, key, Value::Obj(proto));
    proto
}

/// Installs Module/Instance/Memory/validate and the error constructors
/// on the WebAssembly namespace object (id 670 instantiate is already
/// installed by the caller).
pub(super) fn install_namespace(vm: &mut Vm, ns: ObjId) {
    for (name, id) in [
        ("validate", 1130_u16),
        ("Module", 1131),
        ("Instance", 1132),
        ("Memory", 1140),
        ("CompileError", 1137),
        ("LinkError", 1138),
        ("RuntimeError", 1139),
    ] {
        set_val(vm, ns, name, Value::NativeFunc(id));
    }
    let _ = module_proto(vm);
    let _ = instance_proto(vm);
    let _ = memory_proto(vm);
}

fn error_object(vm: &mut Vm, name: &str, message: &str, ctor_id: u16) -> Value {
    let message_value = Value::Str(vm.heap.intern(message));
    let error = super::exec_collections::error_builtin(
        90,
        Value::Undefined,
        &[message_value],
        &mut vm.heap,
    );
    if let Value::Obj(object) = error {
        set_str(vm, object, "name", name);
        set_val(vm, object, "constructor", Value::NativeFunc(ctor_id));
    }
    error
}

fn reject(vm: &mut Vm, name: &str, message: &str) -> Value {
    let error = error_object(vm, name, message, 90);
    super::exec_promise::rejected(error, &mut vm.heap)
}

fn make_module_obj(vm: &mut Vm, bytes: &[u8]) -> ObjId {
    let proto = module_proto(vm);
    let obj = vm.heap.alloc_object(Some(proto));
    set_val(vm, obj, "__wasmModule", Value::Bool(true));
    let stored = vm
        .heap
        .alloc_bytes(bytes.to_vec(), super::typed_data::KIND_UINT8);
    set_val(vm, obj, "__wasmBytes", Value::Obj(stored));
    obj
}

fn module_bytes(vm: &Vm, value: Value) -> Option<Vec<u8>> {
    let Value::Obj(obj) = value else {
        return None;
    };
    if !matches!(
        prop_by_name(obj, "__wasmModule", &vm.heap),
        Some(Value::Bool(true))
    ) {
        return None;
    }
    match prop_by_name(obj, "__wasmBytes", &vm.heap) {
        Some(bytes) => bytes_of(vm, bytes),
        None => None,
    }
}

fn kind_name_func() -> &'static str {
    "function"
}

fn make_memory_obj(vm: &mut Vm, instance_obj: ObjId, index: u32, initial: Vec<u8>) -> ObjId {
    let proto = memory_proto(vm);
    let obj = vm.heap.alloc_object(Some(proto));
    set_val(vm, obj, "__wasmInstance", Value::Obj(instance_obj));
    set_val(vm, obj, "__wasmMemoryIndex", Value::Int(index as i32));
    let buffer = vm
        .heap
        .alloc_bytes(initial, super::typed_data::KIND_ARRAY_BUFFER);
    set_val(vm, obj, "__wasmBuffer", Value::Obj(buffer));
    obj
}

/// Builds a live instance from a decoded module: resolves imports
/// (LinkError), instantiates (CompileError), exposes exports, and
/// registers the instance in host state. Returns (instance, exports).
fn build_instance(
    vm: &mut Vm,
    module: Module,
    imports: Option<Value>,
) -> Result<(ObjId, ObjId), (String, String)> {
    let imports_obj = match imports {
        Some(Value::Obj(id)) => Some(id),
        _ => None,
    };
    let mut import_funcs: Vec<Value> = Vec::new();
    let mut import_globals: Vec<super::wasm_interp::WasmValue> = Vec::new();
    for import in &module.imports {
        let module_key = vm.heap.intern(&import.module);
        let module_value = imports_obj
            .and_then(|obj| vm.heap.get_prop(obj, module_key))
            .and_then(|(v, _)| match v {
                Value::Obj(id) => Some(id),
                _ => None,
            });
        let Some(module_obj) = module_value else {
            return Err((
                "LinkError".to_owned(),
                format!(
                    "Import #0 module=\"{}\": module not provided",
                    import.module
                ),
            ));
        };
        let name_key = vm.heap.intern(&import.name);
        let Some((value, _)) = vm.heap.get_prop(module_obj, name_key) else {
            return Err((
                "LinkError".to_owned(),
                format!(
                    "Import #0 module=\"{}\": \"{}\" is not present",
                    import.module, import.name
                ),
            ));
        };
        match import.kind {
            ImportKind::Func(_) => import_funcs.push(value),
            ImportKind::Global(ty, _) => {
                import_globals
                    .push(super::wasm_interp::WasmValue::from_js(value, &vm.heap).coerce(ty));
            }
            ImportKind::Memory | ImportKind::Table => {
                return Err((
                    "TypeError".to_owned(),
                    "imported memories/tables are not supported".to_owned(),
                ));
            }
        }
    }
    let instance = super::wasm_interp::instantiate(module.clone(), import_funcs, import_globals)
        .map_err(|m| ("CompileError".to_owned(), m))?;
    let proto = instance_proto(vm);
    let instance_obj = vm.heap.alloc_object(Some(proto));
    let exports_obj = vm.heap.alloc_object(None);
    let mut memory_objs: Vec<Value> = Vec::new();
    for (name, kind) in &module.exports {
        let value = match kind {
            ExportKind::Func(idx) => {
                let func_obj = vm.heap.alloc_object(None);
                set_val(vm, func_obj, "__wasmInstance", Value::Obj(instance_obj));
                set_val(vm, func_obj, "__wasmFuncIndex", Value::Int(*idx as i32));
                Value::Obj(func_obj)
            }
            ExportKind::Global(idx) => instance
                .globals
                .get(*idx as usize)
                .map_or(Value::Undefined, |v| v.to_js()),
            ExportKind::Memory(index) => {
                let initial = instance
                    .memories
                    .get(*index as usize)
                    .cloned()
                    .unwrap_or_default();
                let mem = make_memory_obj(vm, instance_obj, *index, initial);
                memory_objs.push(Value::Obj(mem));
                Value::Obj(mem)
            }
            ExportKind::Table(index) => {
                let _ = index;
                Value::Obj(vm.heap.alloc_object(None))
            }
        };
        let key = vm.heap.intern(name);
        vm.heap.set_prop(exports_obj, key, value);
    }
    set_val(vm, instance_obj, "exports", Value::Obj(exports_obj));
    let memories_arr = vm.heap.alloc_array(memory_objs);
    set_val(vm, instance_obj, "__wasmMemories", Value::Obj(memories_arr));
    let Some((state, _doc)) = vm.dom_state.clone() else {
        return Err((
            "TypeError".to_owned(),
            "no DOM host for wasm instances".to_owned(),
        ));
    };
    state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wasm_instances
        .insert(instance_obj, instance);
    Ok((instance_obj, exports_obj))
}

fn run_start(vm: &mut Vm, instance_obj: ObjId, module: &Module) -> Result<(), String> {
    if let Some(start_idx) = module.start {
        vm.call_wasm_exported(instance_obj, start_idx, Vec::new())
            .map(|_| ())
            .map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

/// `WebAssembly.instantiate(bytes, imports?)` (id 670, JS API section 1).
pub(super) fn instantiate_promise(vm: &mut Vm, args: &[Value]) -> Value {
    let Some(bytes) = args.first().and_then(|v| bytes_of(vm, *v)) else {
        return reject(
            vm,
            "TypeError",
            "WebAssembly.instantiate(): Argument 0 must be a BufferSource",
        );
    };
    let module = match super::wasm_interp::decode_module(&bytes) {
        Ok(module) => module,
        Err(message) => return reject(vm, "CompileError", &message),
    };
    let module_obj = make_module_obj(vm, &bytes);
    let imports = args.get(1).copied();
    let (instance_obj, _exports) = match build_instance(vm, module.clone(), imports) {
        Ok(pair) => pair,
        Err((name, message)) => return reject(vm, &name, &message),
    };
    if let Err(message) = run_start(vm, instance_obj, &module) {
        return reject(vm, "RuntimeError", &message);
    }
    let wrapper = vm.heap.alloc_object(None);
    set_val(vm, wrapper, "module", Value::Obj(module_obj));
    set_val(vm, wrapper, "instance", Value::Obj(instance_obj));
    super::exec_promise::fulfilled(Value::Obj(wrapper), vm)
}

/// Dispatches WebAssembly API native ids 1130..=1140.
pub(super) fn handle_wasm_api(id: u16, this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    match id {
        1130 => match args.first().and_then(|v| bytes_of(vm, *v)) {
            Some(bytes) => Value::Bool(super::wasm_interp::decode_module(&bytes).is_ok()),
            None => {
                super::dom_interfaces::throw_named(
                    vm,
                    "TypeError",
                    "WebAssembly.validate(): Argument 0 must be a BufferSource",
                );
                Value::Undefined
            }
        },
        1131 => {
            let Some(bytes) = args.first().and_then(|v| bytes_of(vm, *v)) else {
                super::dom_interfaces::throw_named(
                    vm,
                    "TypeError",
                    "WebAssembly.Module(): Argument 0 must be a BufferSource",
                );
                return Value::Undefined;
            };
            match super::wasm_interp::decode_module(&bytes) {
                Ok(_) => Value::Obj(make_module_obj(vm, &bytes)),
                Err(message) => {
                    super::dom_interfaces::throw_named(vm, "CompileError", &message);
                    Value::Undefined
                }
            }
        }
        1132 => {
            let Some(bytes) = args.first().and_then(|v| module_bytes(vm, *v)) else {
                super::dom_interfaces::throw_named(
                    vm,
                    "TypeError",
                    "WebAssembly.Instance(): Argument 0 must be a WebAssembly.Module",
                );
                return Value::Undefined;
            };
            let module = match super::wasm_interp::decode_module(&bytes) {
                Ok(module) => module,
                Err(message) => {
                    super::dom_interfaces::throw_named(vm, "CompileError", &message);
                    return Value::Undefined;
                }
            };
            let imports = args.get(1).copied();
            match build_instance(vm, module.clone(), imports) {
                Ok((instance_obj, _)) => {
                    if let Err(message) = run_start(vm, instance_obj, &module) {
                        super::dom_interfaces::throw_named(vm, "RuntimeError", &message);
                        return Value::Undefined;
                    }
                    Value::Obj(instance_obj)
                }
                Err((name, message)) => {
                    super::dom_interfaces::throw_named(vm, &name, &message);
                    Value::Undefined
                }
            }
        }
        1133 | 1134 => {
            let Some(bytes) = args.first().and_then(|v| module_bytes(vm, *v)) else {
                super::dom_interfaces::throw_named(
                    vm,
                    "TypeError",
                    "WebAssembly.Module.imports(): Argument 0 must be a WebAssembly.Module",
                );
                return Value::Undefined;
            };
            let Ok(module) = super::wasm_interp::decode_module(&bytes) else {
                return Value::Obj(vm.heap.alloc_array(Vec::new()));
            };
            let mut out = Vec::new();
            if id == 1133 {
                for import in &module.imports {
                    let obj = vm.heap.alloc_object(None);
                    set_str(vm, obj, "module", &import.module);
                    set_str(vm, obj, "name", &import.name);
                    let kind = match import.kind {
                        ImportKind::Func(_) => kind_name_func(),
                        ImportKind::Memory => "memory",
                        ImportKind::Table => "table",
                        ImportKind::Global(_, _) => "global",
                    };
                    set_str(vm, obj, "kind", kind);
                    out.push(Value::Obj(obj));
                }
            } else {
                for (name, kind) in &module.exports {
                    let obj = vm.heap.alloc_object(None);
                    set_str(vm, obj, "name", name);
                    let kind = match kind {
                        ExportKind::Func(_) => kind_name_func(),
                        ExportKind::Memory(_) => "memory",
                        ExportKind::Table(_) => "table",
                        ExportKind::Global(_) => "global",
                    };
                    set_str(vm, obj, "kind", kind);
                    out.push(Value::Obj(obj));
                }
            }
            Value::Obj(vm.heap.alloc_array(out))
        }
        1135 => super::wasm_memory::memory_grow(vm, this_val, args),
        1136 => match this_val {
            Value::Obj(mem_obj) => {
                prop_by_name(mem_obj, "__wasmBuffer", &vm.heap).unwrap_or(Value::Undefined)
            }
            _ => Value::Undefined,
        },
        1137..=1139 => {
            let name = match id {
                1137 => "CompileError",
                1138 => "LinkError",
                _ => "RuntimeError",
            };
            let message = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            error_object(vm, name, &message, id)
        }
        1140 => {
            let (initial, maximum) = match args.first().copied() {
                Some(Value::Obj(desc)) => {
                    let initial = prop_by_name(desc, "initial", &vm.heap)
                        .map_or(1, |v| v.to_i32(&vm.heap).max(0));
                    let maximum =
                        prop_by_name(desc, "maximum", &vm.heap).map_or(-1, |v| v.to_i32(&vm.heap));
                    (initial as usize, maximum)
                }
                _ => (1, -1),
            };
            let proto = memory_proto(vm);
            let obj = vm.heap.alloc_object(Some(proto));
            let buffer = vm.heap.alloc_bytes(
                vec![0_u8; initial * PAGE],
                super::typed_data::KIND_ARRAY_BUFFER,
            );
            set_val(vm, obj, "__wasmBuffer", Value::Obj(buffer));
            set_val(vm, obj, "__wasmMaxPages", Value::Int(maximum));
            Value::Obj(obj)
        }
        _ => Value::Undefined,
    }
}
