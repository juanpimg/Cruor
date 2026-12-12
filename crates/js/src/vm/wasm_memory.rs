//! WebAssembly memory objects and JS-buffer synchronization for the
//! native VM (split from `wasm_api` for the per-file size cap).

use std::sync::PoisonError;

use super::Vm;
use super::dom_host_state::prop_by_name;
use super::value::{ObjId, Value};
use super::wasm_interp::{Module, WasmInstance};

const PAGE: usize = 65_536;

/// Copies JS-visible buffers into the interpreter memories before a call.
pub(super) fn sync_memory_in(vm: &mut Vm, instance_obj: ObjId, instance: &mut WasmInstance) {
    let Some(Value::Obj(list)) = prop_by_name(instance_obj, "__wasmMemories", &vm.heap) else {
        return;
    };
    let Some(memories) = vm.heap.array_elements(list).map(<[Value]>::to_vec) else {
        return;
    };
    for memory in memories {
        let Value::Obj(mem_obj) = memory else {
            continue;
        };
        let index = prop_by_name(mem_obj, "__wasmMemoryIndex", &vm.heap)
            .map_or(0, |v| v.to_i32(&vm.heap).max(0) as usize);
        let Some(Value::Obj(buffer)) = prop_by_name(mem_obj, "__wasmBuffer", &vm.heap) else {
            continue;
        };
        if let Some((_, _, window)) = vm.heap.typed_window(buffer)
            && let Some(slot) = instance.memories.get_mut(index)
        {
            *slot = window.to_vec();
        }
    }
}

/// Copies interpreter memories back into the JS-visible buffers.
pub(super) fn sync_memory_out(vm: &mut Vm, instance_obj: ObjId, instance: &WasmInstance) {
    let Some(Value::Obj(list)) = prop_by_name(instance_obj, "__wasmMemories", &vm.heap) else {
        return;
    };
    let Some(memories) = vm.heap.array_elements(list).map(<[Value]>::to_vec) else {
        return;
    };
    for memory in memories {
        let Value::Obj(mem_obj) = memory else {
            continue;
        };
        let index = prop_by_name(mem_obj, "__wasmMemoryIndex", &vm.heap)
            .map_or(0, |v| v.to_i32(&vm.heap).max(0) as usize);
        let Some(Value::Obj(buffer)) = prop_by_name(mem_obj, "__wasmBuffer", &vm.heap) else {
            continue;
        };
        if let Some(bytes) = instance.memories.get(index)
            && let Some(obj) = vm.heap.object_mut(buffer)
        {
            obj.bytes = Some(bytes.clone());
        }
    }
}

pub(super) fn memory_grow(vm: &mut Vm, this_val: Value, args: &[Value]) -> Value {
    let Value::Obj(mem_obj) = this_val else {
        return Value::Undefined;
    };
    let delta = args.first().map_or(0.0, |v| v.to_f64(&vm.heap)).max(0.0) as usize;
    let fail = Value::Int(-1);
    match prop_by_name(mem_obj, "__wasmInstance", &vm.heap) {
        Some(Value::Obj(instance_obj)) => {
            let index = prop_by_name(mem_obj, "__wasmMemoryIndex", &vm.heap)
                .map_or(0, |v| v.to_i32(&vm.heap).max(0) as usize);
            let Some(Value::Obj(buffer)) = prop_by_name(mem_obj, "__wasmBuffer", &vm.heap) else {
                return fail;
            };
            let Some((state, _doc)) = vm.dom_state.clone() else {
                return fail;
            };
            let mut instance = {
                let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
                st.wasm_instances
                    .remove(&instance_obj)
                    .unwrap_or(WasmInstance {
                        module: std::sync::Arc::new(Module {
                            types: Vec::new(),
                            imports: Vec::new(),
                            func_types: Vec::new(),
                            mem_min: 0,
                            mem_max: None,
                            imported_memories: 0,
                            globals: Vec::new(),
                            imported_globals: Vec::new(),
                            exports: Vec::new(),
                            start: None,
                            code: Vec::new(),
                            datas: Vec::new(),
                        }),
                        memories: Vec::new(),
                        globals: Vec::new(),
                        import_funcs: Vec::new(),
                    })
            };
            sync_memory_in(vm, instance_obj, &mut instance);
            if index >= instance.memories.len() {
                instance.memories.resize_with(index + 1, Vec::new);
            }
            let old_pages = instance.memories[index].len() / PAGE;
            let over_max = instance
                .module
                .mem_max
                .is_some_and(|max| old_pages + delta > max as usize);
            let result = if over_max {
                fail
            } else {
                instance.memories[index].resize(old_pages * PAGE + delta * PAGE, 0);
                Value::Int(old_pages as i32)
            };
            sync_memory_out(vm, instance_obj, &instance);
            let _ = buffer;
            state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .wasm_instances
                .insert(instance_obj, instance);
            result
        }
        _ => {
            let Some(Value::Obj(buffer)) = prop_by_name(mem_obj, "__wasmBuffer", &vm.heap) else {
                return fail;
            };
            let current = vm.heap.typed_window(buffer).map_or(0, |(_, _, w)| w.len());
            let old_pages = current / PAGE;
            let max_pages = prop_by_name(mem_obj, "__wasmMaxPages", &vm.heap)
                .map_or(i64::MAX, |v| i64::from(v.to_i32(&vm.heap)));
            if max_pages >= 0 && old_pages + delta > max_pages as usize {
                return fail;
            }
            if let Some(obj) = vm.heap.object_mut(buffer) {
                let bytes = obj.bytes.get_or_insert_with(Vec::new);
                bytes.resize(current + delta * PAGE, 0);
            }
            Value::Int(old_pages as i32)
        }
    }
}
