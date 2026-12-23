//! WebXR surface (`navigator.xr`, sessions, reference spaces, frames)
//! for the native VM, backed by the host `XrDeviceAdapter` (WebXR
//! Device API sections 3-8). Without an adapter every mode is
//! unsupported: `isSessionSupported` resolves false and
//! `requestSession` rejects with `NotSupportedError`.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::Document;

use super::Vm;
use super::dom_host_state::{ListenerTarget, NativeHostState, prop_by_name};
use super::value::{ObjId, Value};
use crate::host::{XrFrameData, XrPose, XrSessionMode};

fn set_str(vm: &mut Vm, obj: ObjId, name: &str, text: &str) {
    let key = vm.heap.intern(name);
    let value = vm.heap.intern(text);
    vm.heap.set_prop(obj, key, Value::Str(value));
}

fn set_val(vm: &mut Vm, obj: ObjId, name: &str, value: Value) {
    let key = vm.heap.intern(name);
    vm.heap.set_prop(obj, key, value);
}

fn named_error(vm: &mut Vm, name: &str, message: &str) -> Value {
    let message_value = Value::Str(vm.heap.intern(message));
    let error = super::exec_collections::error_builtin(
        90,
        Value::Undefined,
        &[message_value],
        &mut vm.heap,
    );
    if let Value::Obj(object) = error {
        set_str(vm, object, "name", name);
    }
    error
}

fn rejected(vm: &mut Vm, name: &str, message: &str) -> Value {
    let error = named_error(vm, name, message);
    super::exec_promise::rejected(error, &mut vm.heap)
}

fn fulfilled(vm: &mut Vm, value: Value) -> Value {
    super::dom_fetch::fulfilled_promise(value, &mut vm.heap)
}

fn adapter(state: &Arc<Mutex<NativeHostState>>) -> Option<Arc<dyn crate::host::XrDeviceAdapter>> {
    state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .xr_adapter
        .clone()
}

fn point(vm: &mut Vm, x: f64, y: f64, z: f64, w: f64) -> Value {
    let obj = vm.heap.alloc_object(None);
    set_val(vm, obj, "x", Value::from_f64(x));
    set_val(vm, obj, "y", Value::from_f64(y));
    set_val(vm, obj, "z", Value::from_f64(z));
    set_val(vm, obj, "w", Value::from_f64(w));
    Value::Obj(obj)
}

fn transform_obj(vm: &mut Vm, pose: &XrPose) -> Value {
    let obj = vm.heap.alloc_object(None);
    let position = point(
        vm,
        f64::from(pose.position[0]),
        f64::from(pose.position[1]),
        f64::from(pose.position[2]),
        1.0,
    );
    set_val(vm, obj, "position", position);
    let orientation = point(
        vm,
        f64::from(pose.orientation[0]),
        f64::from(pose.orientation[1]),
        f64::from(pose.orientation[2]),
        f64::from(pose.orientation[3]),
    );
    set_val(vm, obj, "orientation", orientation);
    Value::Obj(obj)
}

fn make_frame(vm: &mut Vm, frame: &XrFrameData) -> ObjId {
    let pose_obj = vm.heap.alloc_object(None);
    let viewer_transform = transform_obj(vm, &frame.viewer_pose);
    set_val(vm, pose_obj, "transform", viewer_transform);
    let mut views = Vec::new();
    for view in &frame.views {
        let view_obj = vm.heap.alloc_object(None);
        set_str(vm, view_obj, "eye", view.eye);
        let view_transform = transform_obj(vm, &view.pose);
        set_val(vm, view_obj, "transform", view_transform);
        let matrix: Vec<Value> = view
            .projection_matrix
            .iter()
            .map(|n| Value::from_f64(f64::from(*n)))
            .collect();
        let matrix_arr = vm.heap.alloc_array(matrix);
        set_val(vm, view_obj, "projectionMatrix", Value::Obj(matrix_arr));
        views.push(Value::Obj(view_obj));
    }
    let views_arr = vm.heap.alloc_array(views);
    set_val(vm, pose_obj, "views", Value::Obj(views_arr));

    let frame_obj = vm.heap.alloc_object(None);
    set_val(vm, frame_obj, "getViewerPose", Value::NativeFunc(1146));
    set_val(vm, frame_obj, "__xrPose", Value::Obj(pose_obj));
    frame_obj
}

fn make_session(vm: &mut Vm, mode: XrSessionMode) -> ObjId {
    let obj = vm.heap.alloc_object(None);
    set_val(vm, obj, "__megiXrSession", Value::Bool(true));
    set_val(vm, obj, "__xrEnded", Value::Bool(false));
    set_str(vm, obj, "mode", mode.as_js_name());
    for (name, id) in [
        ("end", 1143_u16),
        ("requestReferenceSpace", 1144),
        ("requestAnimationFrame", 1145),
        ("addEventListener", 332),
        ("removeEventListener", 334),
        ("dispatchEvent", 333),
    ] {
        set_val(vm, obj, name, Value::NativeFunc(id));
    }
    obj
}

/// Dispatches XR native ids 1141..=1146.
pub(super) fn handle_xr_api(id: u16, this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    let Some((state, _document)) = vm.dom_state.clone() else {
        return Value::Undefined;
    };
    match id {
        1141 => {
            let mode_text = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let Some(mode) = XrSessionMode::from_js_name(&mode_text) else {
                return rejected(vm, "TypeError", "invalid XR session mode");
            };
            let supported = adapter(&state).is_some_and(|a| a.supports_mode(mode));
            fulfilled(vm, Value::Bool(supported))
        }
        1142 => {
            let mode_text = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let Some(mode) = XrSessionMode::from_js_name(&mode_text) else {
                return rejected(vm, "TypeError", "invalid XR session mode");
            };
            match adapter(&state) {
                Some(a) if a.supports_mode(mode) => {
                    let session = make_session(vm, mode);
                    fulfilled(vm, Value::Obj(session))
                }
                _ => rejected(vm, "NotSupportedError", "XR session mode is not supported"),
            }
        }
        1143 => {
            let Value::Obj(session) = this_val else {
                return Value::Undefined;
            };
            if matches!(
                prop_by_name(session, "__xrEnded", &vm.heap),
                Some(Value::Bool(true))
            ) {
                return fulfilled(vm, Value::Undefined);
            }
            set_val(vm, session, "__xrEnded", Value::Bool(true));
            let doc = _document;
            let ev = vm.heap.alloc_object(None);
            set_str(vm, ev, "type", "end");
            set_val(vm, ev, "bubbles", Value::Bool(false));
            set_val(vm, ev, "cancelable", Value::Bool(false));
            set_val(vm, ev, "__megi_event", Value::Bool(true));
            let _ = super::dom_events::dispatch_existing_event(
                vm,
                &doc,
                &state,
                ListenerTarget::Object(session),
                ev,
                "end",
                false,
            );
            let _ = vm.last_error.take();
            fulfilled(vm, Value::Undefined)
        }
        1144 => {
            let _ty = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let ref_space = vm.heap.alloc_object(None);
            fulfilled(vm, Value::Obj(ref_space))
        }
        1145 => {
            let Value::Obj(session) = this_val else {
                return Value::Undefined;
            };
            let Some(Value::Func(func)) = args.first().copied() else {
                return Value::Undefined;
            };
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            st.xr_pending_frames.push((session, func));
            Value::Int(st.xr_pending_frames.len() as i32)
        }
        1146 => match this_val {
            Value::Obj(frame) => prop_by_name(frame, "__xrPose", &vm.heap).unwrap_or(Value::Null),
            _ => Value::Null,
        },
        _ => Value::Undefined,
    }
}

/// Delivers queued XR frame callbacks at the microtask checkpoint:
/// samples the adapter per callback and invokes it with (time, frame).
pub(super) fn drain_xr_frames(
    vm: &mut Vm,
    doc: &Arc<Mutex<Document>>,
    state: &Arc<Mutex<NativeHostState>>,
) -> usize {
    #[cfg(feature = "native-vm")]
    {
        let pending = {
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut st.xr_pending_frames)
        };
        if pending.is_empty() {
            return 0;
        }
        let count = pending.len();
        for (session, func) in pending {
            let ended = matches!(
                prop_by_name(session, "__xrEnded", &vm.heap),
                Some(Value::Bool(true))
            );
            if ended {
                continue;
            }
            let mode_text = prop_by_name(session, "mode", &vm.heap)
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let Some(mode) = XrSessionMode::from_js_name(&mode_text) else {
                continue;
            };
            let Some(adapter) = adapter(state) else {
                continue;
            };
            let frame_index = {
                let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
                let index = st.xr_frame_counter;
                st.xr_frame_counter += 1;
                index
            };
            let Some(frame_data) = adapter.next_frame(mode, frame_index) else {
                continue;
            };
            let frame_obj = make_frame(vm, &frame_data);
            vm.call_callback_with_this(
                func,
                Value::Obj(session),
                vec![Value::from_f64(frame_data.time_ms), Value::Obj(frame_obj)],
            );
            let _ = vm.last_error.take();
            let _ = doc;
        }
        count
    }
    #[cfg(not(feature = "native-vm"))]
    {
        let _ = (vm, doc, state);
        0
    }
}
