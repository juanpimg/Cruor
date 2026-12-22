//! Browser-surface Web APIs (Worker, Notification, navigator, fonts, ...).

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::Document;

use super::dom_font_parse::font_shorthand_families;
#[cfg(feature = "native-vm")]
use super::dom_font_parse::normalize_family;
use super::dom_host_state::{NativeHostState, install_accessor, prop_by_name};
use super::heap::Heap;
use super::value::{ObjId, Value};

/// Installs `print`, `Notification`, `Worker`, `navigator`, `document.fonts`, `activeElement`, `currentScript`.
pub(super) fn install_browser_apis(heap: &mut Heap, global_obj: ObjId, doc_obj: ObjId) {
    for (name, id) in [
        ("print", 433_u16),
        ("Notification", 434),
        ("Worker", 435),
        ("Image", 1239),
    ] {
        let k = heap.intern(name);
        heap.set_prop(global_obj, k, Value::NativeFunc(id));
    }
    for (name, id) in [
        ("AbortController", 621_u16),
        ("FormData", 626),
        ("IntersectionObserver", 634),
        ("RTCPeerConnection", 1147),
        ("MediaStreamTrack", 1156),
        ("MediaStream", 1157),
        ("__megiDynamicImport", 645),
        ("__megi_fetch_native", 664),
        ("__megiDeclaredFonts", 1254),
        ("__megiFontAvailable", 1255),
    ] {
        let k = heap.intern(name);
        heap.set_prop(global_obj, k, Value::NativeFunc(id));
    }

    let perms = heap.alloc_object(None);
    let qk = heap.intern("query");
    heap.set_prop(perms, qk, Value::NativeFunc(438));

    let sw = heap.alloc_object(None);
    let rk = heap.intern("register");
    heap.set_prop(sw, rk, Value::NativeFunc(439));

    let nav = heap.alloc_object(None);
    let ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    let ua_id = heap.intern(ua);
    let app_version_id = heap.intern(ua.strip_prefix("Mozilla/").unwrap_or(ua));
    let platform_id = heap.intern("Linux x86_64");
    let ua_key = heap.intern("userAgent");
    heap.set_prop(nav, ua_key, Value::Str(ua_id));
    let app_version_key = heap.intern("appVersion");
    heap.set_prop(nav, app_version_key, Value::Str(app_version_id));
    let platform_key = heap.intern("platform");
    heap.set_prop(nav, platform_key, Value::Str(platform_id));
    // Navigator.language/languages (HTML 8.9): en-US as a real array.
    let lang_key = heap.intern("language");
    let en_us = heap.intern("en-US");
    heap.set_prop(nav, lang_key, Value::Str(en_us));
    let langs = heap.alloc_array(vec![Value::Str(en_us)]);
    let langs_key = heap.intern("languages");
    heap.set_prop(nav, langs_key, Value::Obj(langs));
    let pk = heap.intern("permissions");
    heap.set_prop(nav, pk, Value::Obj(perms));
    let swk = heap.intern("serviceWorker");
    let sw_get_key = heap.intern("getRegistrations");
    heap.set_prop(sw, sw_get_key, Value::NativeFunc(1223));
    heap.set_prop(nav, swk, Value::Obj(sw));
    let xr = heap.alloc_object(None);
    for (name, id) in [("isSessionSupported", 1141_u16), ("requestSession", 1142)] {
        let k = heap.intern(name);
        heap.set_prop(xr, k, Value::NativeFunc(id));
    }
    let xrk = heap.intern("xr");
    heap.set_prop(nav, xrk, Value::Obj(xr));
    let nk = heap.intern("navigator");
    heap.set_prop(global_obj, nk, Value::Obj(nav));
    super::webgpu_store::install_webgpu(heap, global_obj, nav);

    let fonts = heap.alloc_object(None);
    let ck = heap.intern("check");
    heap.set_prop(fonts, ck, Value::NativeFunc(440));
    // CSS Font Loading §3.3 `load()`: fonts resolve synchronously in
    // this engine (see id 444 below) and the set holds no FontFace
    // objects, so it fulfills with an empty array. Without it, sites
    // calling `document.fonts.load(...)` throw synchronously.
    let lk = heap.intern("load");
    heap.set_prop(fonts, lk, Value::NativeFunc(445));
    install_accessor(heap, fonts, "size", Some(441), None);
    install_accessor(heap, fonts, "status", Some(444), None);
    let ready_p = fulfilled(Value::Obj(fonts), heap);
    let rdy_k = heap.intern("ready");
    heap.set_prop(fonts, rdy_k, ready_p);
    let fk = heap.intern("fonts");
    heap.set_prop(doc_obj, fk, Value::Obj(fonts));

    // performance.now() over the virtual clock (User Timing): the handler
    // (id 672) reads the host state's mirrored virtual time.
    let perf = heap.alloc_object(None);
    let now_key = heap.intern("now");
    heap.set_prop(perf, now_key, Value::NativeFunc(672));
    let origin_key = heap.intern("timeOrigin");
    heap.set_prop(perf, origin_key, Value::from_f64(0.0));
    let perf_key = heap.intern("performance");
    heap.set_prop(global_obj, perf_key, Value::Obj(perf));

    install_accessor(heap, doc_obj, "activeElement", Some(442), None);
    install_accessor(heap, doc_obj, "currentScript", Some(443), None);
    super::dom_crypto::install_crypto(heap, global_obj);
}

/// Dispatches native ids `433..=445`.
pub(super) fn handle_browser_api(
    id: u16,
    this_val: Value,
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    doc: &Arc<Mutex<Document>>,
    heap: &mut Heap,
) -> Value {
    match id {
        433 => {
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            st.print_requests = st.print_requests.saturating_add(1);
            Value::Undefined
        }
        434 => create_notification(args, state, heap),
        435 => create_worker(args, state, heap),
        436 => {
            if let Value::Obj(oid) = this_val
                && let Some(wid_v) = prop_by_name(oid, "__wid", heap)
            {
                let wid = wid_v.to_i32(heap) as u32;
                // Structured-clone-lite: transport the JSON serialization so
                // objects/numbers survive into the worker realm.
                let msg = match args.first().copied() {
                    Some(
                        v @ (Value::Obj(_)
                        | Value::Str(_)
                        | Value::Int(_)
                        | Value::Num(_)
                        | Value::Bool(_)),
                    ) => super::exec_json::json_builtin(38, &[v], heap).format(heap),
                    Some(v) => v.format(heap),
                    None => String::new(),
                };
                state
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .worker_inboxes
                    .entry(wid)
                    .or_default()
                    .push(msg);
            }
            Value::Undefined
        }
        437 => {
            if let Value::Obj(oid) = this_val
                && let Some(wid_v) = prop_by_name(oid, "__wid", heap)
            {
                let wid = wid_v.to_i32(heap) as u32;
                let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
                if st.terminated_workers.insert(wid) {
                    st.worker_count = st.worker_count.saturating_sub(1);
                }
            }
            Value::Undefined
        }
        438 => query_permission(args, state, heap),
        439 => register_service_worker(args, state, heap),
        440 => check_font(args, state, heap),
        1254 => {
            // FontFaceSet declared faces: the provider's descriptors in
            // document order, as plain JS objects (CSS Font Loading 4).
            let declared = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .font
                .clone()
                .map_or_else(Vec::new, |provider| (provider.declared)());
            let entries: Vec<Value> = declared
                .iter()
                .map(|descriptor| {
                    let obj = heap.alloc_object(None);
                    for (name, text) in [
                        ("family", descriptor.family.clone()),
                        ("source", descriptor.source.clone()),
                        ("weight", descriptor.weight.clone()),
                        ("style", descriptor.style.clone()),
                    ] {
                        let key = heap.intern(name);
                        let value = heap.intern(&text);
                        heap.set_prop(obj, key, Value::Str(value));
                    }
                    let ranges: Vec<Value> = descriptor
                        .unicode_ranges
                        .iter()
                        .map(|(start, end)| {
                            let pair = heap.alloc_array(vec![
                                Value::Int(*start as i32),
                                Value::Int(*end as i32),
                            ]);
                            Value::Obj(pair)
                        })
                        .collect();
                    let range_key = heap.intern("unicode_ranges");
                    let range_array = heap.alloc_array(ranges);
                    heap.set_prop(obj, range_key, Value::Obj(range_array));
                    Value::Obj(obj)
                })
                .collect();
            Value::Obj(heap.alloc_array(entries))
        }
        1255 => {
            // Whether the engine can actually provide a family.
            let family = args.first().map_or_else(String::new, |v| v.format(heap));
            let provider = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .font
                .clone();
            Value::Bool(provider.is_some_and(|provider| (provider.available)(&family)))
        }
        441 => font_count(state),
        // CSS Font Loading §3.4: this engine loads fonts synchronously on the
        // pipeline stage, so an empty (or fully resolved) set is never pending
        // — `status` is "loaded" from construction, as is `fonts.ready`.
        444 => Value::Str(heap.intern("loaded")),
        445 => {
            let empty = heap.alloc_array(Vec::new());
            fulfilled(Value::Obj(empty), heap)
        }
        442 | 443 => {
            let (nid, node_proto) = {
                let st = state.lock().unwrap_or_else(PoisonError::into_inner);
                let nid = if id == 442 {
                    st.active_element
                } else {
                    st.current_script
                };
                (nid, st.node_proto)
            };
            nid.map_or(Value::Null, |n| {
                let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
                super::dom_interfaces::wrap_node_in(&guard, n, node_proto, heap)
            })
        }
        _ => Value::Undefined,
    }
}

fn fulfilled(value: Value, heap: &mut Heap) -> Value {
    let obj = heap.alloc_object(None);
    let vk = heap.intern("__value");
    heap.set_prop(obj, vk, value);
    let tk = heap.intern("then");
    heap.set_prop(obj, tk, Value::NativeFunc(100));
    Value::Obj(obj)
}

fn create_notification(
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Value {
    let title = args.first().map_or_else(String::new, |v| v.format(heap));
    let (body, tag) = if let Some(Value::Obj(opts)) = args.get(1).copied() {
        let body = prop_by_name(opts, "body", heap)
            .filter(|v| !matches!(v, Value::Undefined | Value::Null))
            .map_or_else(String::new, |v| v.format(heap));
        let tag = prop_by_name(opts, "tag", heap)
            .filter(|v| !matches!(v, Value::Undefined | Value::Null))
            .map(|v| v.format(heap));
        (body, tag)
    } else {
        (String::new(), None)
    };
    #[cfg(feature = "native-vm")]
    state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .notifications
        .push(crate::host::HostNotification {
            title: title.clone(),
            body: body.clone(),
            tag,
        });
    #[cfg(not(feature = "native-vm"))]
    let _ = (state, tag);

    let obj = heap.alloc_object(None);
    let tk = heap.intern("title");
    let tv = heap.intern(&title);
    heap.set_prop(obj, tk, Value::Str(tv));
    let bk = heap.intern("body");
    let bv = heap.intern(&body);
    heap.set_prop(obj, bk, Value::Str(bv));
    Value::Obj(obj)
}

/// Dispatches browser-surface ids 433..=444: the Worker constructor is
/// checked here (it needs the VM to throw), everything else delegates.
pub(super) fn dispatch_browser_api(
    id: u16,
    this_val: Value,
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    doc: &Arc<Mutex<Document>>,
    vm: &mut super::Vm,
) -> Value {
    if id == 435 {
        return create_worker_checked(args, state, vm);
    }
    handle_browser_api(id, this_val, args, state, doc, &mut vm.heap)
}

/// `new Worker(url)` with the constructor checks of HTML 10.2: a worker
/// loader must exist and the live-worker cap applies; both throw
/// synchronously instead of failing the later task pump.
pub(super) fn create_worker_checked(
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    vm: &mut super::Vm,
) -> Value {
    let (available, count, max) = {
        let st = state.lock().unwrap_or_else(PoisonError::into_inner);
        (st.worker_loader_available, st.worker_count, st.max_workers)
    };
    if !available {
        super::dom_interfaces::throw_named(
            vm,
            "Error",
            "Worker scripts are not available in this context",
        );
        return Value::Undefined;
    }
    if count >= max {
        super::dom_interfaces::throw_named(
            vm,
            "Error",
            "Failed to construct 'Worker': too many workers are already running",
        );
        return Value::Undefined;
    }
    create_worker(args, state, &mut vm.heap)
}

fn create_worker(args: &[Value], state: &Arc<Mutex<NativeHostState>>, heap: &mut Heap) -> Value {
    let raw_url = args.first().map_or_else(String::new, |v| v.format(heap));
    let url = {
        #[cfg(feature = "native-vm")]
        {
            let base = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .url
                .clone();
            crate::host::resolve_url_against(&base, &raw_url)
        }
        #[cfg(not(feature = "native-vm"))]
        {
            raw_url
        }
    };
    let obj = heap.alloc_object(None);
    let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
    let wid = st.next_worker;
    st.next_worker = st.next_worker.saturating_add(1);
    st.worker_count = st.worker_count.saturating_add(1);
    st.worker_requests.push((wid, url, obj));
    drop(st);

    let wk = heap.intern("__wid");
    heap.set_prop(obj, wk, Value::Int(wid as i32));
    // Public handle id: scripts read it, but cannot forge it (#1742).
    let public_id = heap.intern("__megi_worker");
    heap.set_prop(obj, public_id, Value::Int(wid as i32));
    heap.mark_immutable(obj, public_id);
    heap.mark_immutable(obj, wk);
    for (m, id) in [
        ("postMessage", 436_u16),
        ("terminate", 437),
        ("addEventListener", 332),
        ("removeEventListener", 334),
    ] {
        let mk = heap.intern(m);
        heap.set_prop(obj, mk, Value::NativeFunc(id));
    }
    Value::Obj(obj)
}

fn query_permission(args: &[Value], state: &Arc<Mutex<NativeHostState>>, heap: &mut Heap) -> Value {
    let name = match args.first().copied() {
        Some(Value::Obj(oid)) => {
            prop_by_name(oid, "name", heap).map_or_else(String::new, |v| v.format(heap))
        }
        Some(v) => v.format(heap),
        None => String::new(),
    };
    #[cfg(feature = "native-vm")]
    let perm_state = {
        let st = state.lock().unwrap_or_else(PoisonError::into_inner);
        st.permission_grants
            .iter()
            .find(|g| g.name == name)
            .map_or_else(|| "prompt".to_owned(), |g| g.state.clone())
    };
    #[cfg(not(feature = "native-vm"))]
    let perm_state = {
        let _ = (state, name);
        "prompt".to_owned()
    };
    let res = heap.alloc_object(None);
    let sk = heap.intern("state");
    let sv = heap.intern(&perm_state);
    heap.set_prop(res, sk, Value::Str(sv));
    fulfilled(Value::Obj(res), heap)
}

fn register_service_worker(
    args: &[Value],
    state: &Arc<Mutex<NativeHostState>>,
    heap: &mut Heap,
) -> Value {
    let url = args.first().map_or_else(String::new, |v| v.format(heap));
    state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .sw_registrations
        .push(url.clone());

    let active = heap.alloc_object(None);
    let uk = heap.intern("scriptURL");
    let uv = heap.intern(&url);
    heap.set_prop(active, uk, Value::Str(uv));

    let reg = heap.alloc_object(None);
    let sk = heap.intern("scope");
    let sv = heap.intern("/");
    heap.set_prop(reg, sk, Value::Str(sv));
    let ak = heap.intern("active");
    heap.set_prop(reg, ak, Value::Obj(active));
    fulfilled(Value::Obj(reg), heap)
}

fn check_font(args: &[Value], state: &Arc<Mutex<NativeHostState>>, heap: &Heap) -> Value {
    let spec = args.first().map_or_else(String::new, |v| v.format(heap));
    let families = font_shorthand_families(&spec);
    #[cfg(feature = "native-vm")]
    let ok = {
        // CSS Font Loading §3.4 `check()`: true when no font in the list is
        // still loading. A family that was never declared with @font-face is
        // not pending (browsers return true for unknown families); a declared
        // family that did not become available is.
        let fp = state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .font
            .clone();
        fp.is_none_or(|p| {
            let declared = (p.declared)();
            families.iter().all(|family| {
                (p.available)(family)
                    || !declared
                        .iter()
                        .any(|d| normalize_family(&d.family).eq_ignore_ascii_case(family))
            })
        })
    };
    #[cfg(not(feature = "native-vm"))]
    let ok = {
        let _ = (state, &families);
        false
    };
    Value::Bool(ok)
}

fn font_count(state: &Arc<Mutex<NativeHostState>>) -> Value {
    #[cfg(feature = "native-vm")]
    let count = {
        let fp = state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .font
            .clone();
        fp.map_or(0, |p| (p.declared)().len() as i32)
    };
    #[cfg(not(feature = "native-vm"))]
    let count = {
        let _ = state;
        0
    };
    Value::Int(count)
}

/// `navigator.serviceWorker.getRegistrations()`: the native runtime has no
/// service-worker registry, so the promise fulfills with an empty list.
pub(super) fn service_worker_registrations(vm: &mut super::exec::Vm) -> Value {
    let items = vm.heap.alloc_array(Vec::new());
    super::exec_promise::fulfilled(Value::Obj(items), vm)
}

#[cfg(all(test, feature = "native-vm"))]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::providers::{FontFaceDescriptor, FontProvider};

    use super::super::dom_host_state::NativeHostState;
    use super::super::heap::Heap;
    use super::super::value::Value;
    use super::check_font;

    #[test]
    fn check_font_matches_quoted_and_multiword_families() {
        // CSS Font Loading §3.4: `check()` takes a font shorthand; the
        // family list after the size token (quoted or multi-word) must
        // match declared @font-face families case-insensitively.
        let mut heap = Heap::new();
        let descriptor = FontFaceDescriptor {
            family: "My Font".to_owned(),
            ..FontFaceDescriptor::default()
        };
        let mut state = NativeHostState::new(
            "about:blank".to_owned(),
            heap.alloc_object(None),
            heap.alloc_object(None),
            heap.alloc_object(None),
        );
        state.font = Some(FontProvider {
            declared: Arc::new(move || vec![descriptor.clone()]),
            available: Arc::new(|_| false),
        });
        let state = Arc::new(Mutex::new(state));
        for (spec, expected) in [
            ("16px \"My Font\"", false),
            ("16px My Font", false),
            ("italic 700 12px/1.5 \"My Font\", sans-serif", false),
            ("16px Nope", true),
            ("16px \"my font\"", false),
        ] {
            let args = vec![Value::Str(heap.intern(spec))];
            assert_eq!(
                check_font(&args, &state, &heap),
                Value::Bool(expected),
                "{spec}"
            );
        }
    }
}
