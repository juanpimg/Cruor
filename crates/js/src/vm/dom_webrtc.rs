//! WebRTC subset for the native VM: `RTCPeerConnection` signaling with
//! in-process pairing, ICE candidate events, data channels, and media
//! tracks/streams (WebRTC API sections 4-6). Two peer connections in
//! the same realm link directly on description exchange -- there is no
//! network transport; remote peers are emulated by the pairing itself.

use std::sync::{Arc, Mutex};

use megi_core::Document;

use super::Vm;
use super::dom_host_state::{ListenerTarget, NativeHostState, prop_by_name};
use super::value::{ObjId, Value};

fn set_str(vm: &mut Vm, obj: ObjId, name: &str, text: &str) {
    let key = vm.heap.intern(name);
    let value = vm.heap.intern(text);
    vm.heap.set_prop(obj, key, Value::Str(value));
}

fn set_val(vm: &mut Vm, obj: ObjId, name: &str, value: Value) {
    let key = vm.heap.intern(name);
    vm.heap.set_prop(obj, key, value);
}

fn arr_prop(vm: &Vm, obj: ObjId, name: &str) -> Vec<Value> {
    match prop_by_name(obj, name, &vm.heap) {
        Some(Value::Obj(arr)) => vm
            .heap
            .array_elements(arr)
            .map_or_else(Vec::new, <[Value]>::to_vec),
        _ => Vec::new(),
    }
}

fn push_arr_prop(vm: &mut Vm, obj: ObjId, name: &str, value: Value) {
    let mut items = arr_prop(vm, obj, name);
    items.push(value);
    let arr = vm.heap.alloc_array(items);
    set_val(vm, obj, name, Value::Obj(arr));
}

fn fulfilled(vm: &mut Vm, value: Value) -> Value {
    super::dom_fetch::fulfilled_promise(value, &mut vm.heap)
}

fn make_event(vm: &mut Vm, ty: &str) -> ObjId {
    let ev = vm.heap.alloc_object(None);
    set_str(vm, ev, "type", ty);
    set_val(vm, ev, "__megi_event", Value::Bool(true));
    set_val(vm, ev, "bubbles", Value::Bool(false));
    set_val(vm, ev, "cancelable", Value::Bool(false));
    set_val(vm, ev, "defaultPrevented", Value::Bool(false));
    ev
}

/// Fires an event at a peer connection: registered listeners first
/// (via the shared dispatch), then the `on*` handler property.
fn fire_pc_event(
    vm: &mut Vm,
    doc: &Arc<Mutex<Document>>,
    state: &Arc<Mutex<NativeHostState>>,
    pc: ObjId,
    ty: &str,
    ev: ObjId,
) {
    // fire_phases also invokes the IDL `on*` attribute as a listener, so
    // the handler must not be called a second time here.
    let _ = super::dom_events::dispatch_existing_event(
        vm,
        doc,
        state,
        ListenerTarget::Object(pc),
        ev,
        ty,
        false,
    );
    let _ = vm.last_error.take();
}

fn fire_ice(
    vm: &mut Vm,
    doc: &Arc<Mutex<Document>>,
    state: &Arc<Mutex<NativeHostState>>,
    pc: ObjId,
) {
    let candidate = vm.heap.alloc_object(None);
    set_str(
        vm,
        candidate,
        "candidate",
        "candidate:1 1 udp 2122260223 127.0.0.1 3478 typ host",
    );
    set_str(vm, candidate, "sdpMid", "0");
    set_val(vm, candidate, "sdpMLineIndex", Value::Int(0));
    let ev = make_event(vm, "icecandidate");
    set_val(vm, ev, "candidate", Value::Obj(candidate));
    fire_pc_event(vm, doc, state, pc, "icecandidate", ev);
    let ev_end = make_event(vm, "icecandidate");
    set_val(vm, ev_end, "candidate", Value::Null);
    fire_pc_event(vm, doc, state, pc, "icecandidate", ev_end);
}

fn make_pc(vm: &mut Vm) -> ObjId {
    let obj = vm.heap.alloc_object(None);
    set_val(vm, obj, "__rtcPc", Value::Bool(true));
    set_str(vm, obj, "signalingState", "stable");
    set_str(vm, obj, "iceConnectionState", "new");
    let empty_tracks = vm.heap.alloc_array(Vec::new());
    set_val(vm, obj, "__rtcTracksOut", Value::Obj(empty_tracks));
    let empty_channels = vm.heap.alloc_array(Vec::new());
    set_val(vm, obj, "__rtcChannels", Value::Obj(empty_channels));
    for (name, id) in [
        ("createOffer", 1148_u16),
        ("createAnswer", 1149),
        ("setLocalDescription", 1150),
        ("setRemoteDescription", 1151),
        ("addIceCandidate", 1152),
        ("createDataChannel", 1153),
        ("addTrack", 1154),
        ("addEventListener", 332),
        ("removeEventListener", 334),
        ("dispatchEvent", 333),
    ] {
        set_val(vm, obj, name, Value::NativeFunc(id));
    }
    obj
}

fn make_dc(vm: &mut Vm, label: &str) -> ObjId {
    let obj = vm.heap.alloc_object(None);
    set_val(vm, obj, "__rtcDc", Value::Bool(true));
    set_str(vm, obj, "label", label);
    set_str(vm, obj, "readyState", "open");
    set_val(vm, obj, "__rtcPair", Value::Null);
    set_val(vm, obj, "send", Value::NativeFunc(1155));
    obj
}

fn make_desc(vm: &mut Vm, pc: ObjId, ty: &str) -> ObjId {
    let obj = vm.heap.alloc_object(None);
    set_str(vm, obj, "type", ty);
    set_str(
        vm,
        obj,
        "sdp",
        "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=application 9 DTLS/SCTP 5000\r\n",
    );
    set_val(vm, obj, "__rtcFrom", Value::Obj(pc));
    let tracks = arr_prop(vm, pc, "__rtcTracksOut");
    let tracks_arr = vm.heap.alloc_array(tracks);
    set_val(vm, obj, "__rtcTracks", Value::Obj(tracks_arr));
    let channels = arr_prop(vm, pc, "__rtcChannels");
    let channels_arr = vm.heap.alloc_array(channels);
    set_val(vm, obj, "__rtcChannels", Value::Obj(channels_arr));
    obj
}

fn pc_signaling(vm: &mut Vm, pc: ObjId, state_name: &str) {
    set_str(vm, pc, "signalingState", state_name);
}

/// Dispatches WebRTC native ids 1147..=1157.
pub(super) fn handle_rtc_api(id: u16, this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
    match id {
        1147 => Value::Obj(make_pc(vm)),
        1156 => {
            let obj = vm.heap.alloc_object(None);
            let kind = args
                .first()
                .map_or_else(String::new, |v| v.format(&vm.heap));
            let track_id = args
                .get(1)
                .map_or_else(|| kind.clone(), |v| v.format(&vm.heap));
            set_str(vm, obj, "kind", &kind);
            set_str(vm, obj, "id", &track_id);
            set_val(vm, obj, "enabled", Value::Bool(true));
            set_str(vm, obj, "readyState", "live");
            set_val(vm, obj, "__rtcTrack", Value::Bool(true));
            Value::Obj(obj)
        }
        1157 => {
            let obj = vm.heap.alloc_object(None);
            let tracks = match args.first().copied() {
                Some(Value::Obj(arr)) => vm
                    .heap
                    .array_elements(arr)
                    .map_or_else(Vec::new, <[Value]>::to_vec),
                _ => Vec::new(),
            };
            let tracks_arr = vm.heap.alloc_array(tracks);
            set_val(vm, obj, "__tracks", Value::Obj(tracks_arr));
            Value::Obj(obj)
        }
        _ => {
            let Some((state, doc)) = vm.dom_state.clone() else {
                return Value::Undefined;
            };
            let Value::Obj(pc) = this_val else {
                return Value::Undefined;
            };
            match id {
                1148 | 1149 => {
                    let ty = if id == 1148 { "offer" } else { "answer" };
                    let desc = make_desc(vm, pc, ty);
                    fulfilled(vm, Value::Obj(desc))
                }
                1150 => {
                    let desc = args.first().copied().unwrap_or(Value::Null);
                    let ty = match desc {
                        Value::Obj(d) => prop_by_name(d, "type", &vm.heap)
                            .map_or_else(String::new, |v| v.format(&vm.heap)),
                        _ => String::new(),
                    };
                    set_val(vm, pc, "__rtcLocalDesc", desc);
                    match ty.as_str() {
                        "offer" => pc_signaling(vm, pc, "have-local-offer"),
                        "answer" => pc_signaling(vm, pc, "stable"),
                        _ => {}
                    }
                    fire_ice(vm, &doc, &state, pc);
                    fulfilled(vm, Value::Undefined)
                }
                1151 => {
                    let desc = args.first().copied().unwrap_or(Value::Null);
                    let Value::Obj(desc_obj) = desc else {
                        return fulfilled(vm, Value::Undefined);
                    };
                    let ty = prop_by_name(desc_obj, "type", &vm.heap)
                        .map_or_else(String::new, |v| v.format(&vm.heap));
                    set_val(vm, pc, "__rtcRemoteDesc", desc);
                    match ty.as_str() {
                        "offer" => {
                            pc_signaling(vm, pc, "have-remote-offer");
                            for track in arr_prop(vm, desc_obj, "__rtcTracks") {
                                let ev = make_event(vm, "track");
                                set_val(vm, ev, "track", track);
                                fire_pc_event(vm, &doc, &state, pc, "track", ev);
                            }
                            for channel in arr_prop(vm, desc_obj, "__rtcChannels") {
                                let Value::Obj(remote_dc) = channel else {
                                    continue;
                                };
                                if !matches!(
                                    prop_by_name(remote_dc, "__rtcPair", &vm.heap),
                                    Some(Value::Obj(_))
                                ) {
                                    let label = prop_by_name(remote_dc, "label", &vm.heap)
                                        .map_or_else(String::new, |v| v.format(&vm.heap));
                                    let local_dc = make_dc(vm, &label);
                                    set_val(vm, remote_dc, "__rtcPair", Value::Obj(local_dc));
                                    set_val(vm, local_dc, "__rtcPair", Value::Obj(remote_dc));
                                    push_arr_prop(vm, pc, "__rtcChannels", Value::Obj(local_dc));
                                    let ev = make_event(vm, "datachannel");
                                    set_val(vm, ev, "channel", Value::Obj(local_dc));
                                    fire_pc_event(vm, &doc, &state, pc, "datachannel", ev);
                                }
                            }
                        }
                        _ => pc_signaling(vm, pc, "stable"),
                    }
                    fulfilled(vm, Value::Undefined)
                }
                1152 => fulfilled(vm, Value::Undefined),
                1153 => {
                    let label = args
                        .first()
                        .map_or_else(String::new, |v| v.format(&vm.heap));
                    let dc = make_dc(vm, &label);
                    push_arr_prop(vm, pc, "__rtcChannels", Value::Obj(dc));
                    Value::Obj(dc)
                }
                1154 => {
                    let track = args.first().copied().unwrap_or(Value::Null);
                    push_arr_prop(vm, pc, "__rtcTracksOut", track);
                    track
                }
                1155 => {
                    let data = args.first().copied().unwrap_or(Value::Undefined);
                    let pair = prop_by_name(pc, "__rtcPair", &vm.heap);
                    if let Some(Value::Obj(pair_obj)) = pair {
                        let ev = make_event(vm, "message");
                        set_val(vm, ev, "data", data);
                        let _ = super::dom_events::dispatch_existing_event(
                            vm,
                            &doc,
                            &state,
                            ListenerTarget::Object(pair_obj),
                            ev,
                            "message",
                            false,
                        );
                        let _ = vm.last_error.take();
                    }
                    Value::Undefined
                }
                _ => Value::Undefined,
            }
        }
    }
}
