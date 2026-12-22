//! Web Worker execution loop (`run_worker_tasks`) for Boa-free [`JsRuntime`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::error::JsError;
use crate::providers::WorkerLoader;
use crate::vm::value::{FuncId, ObjId};
use crate::vm::{DomRuntime, Value, Vm, VmHost, prop_by_name};

struct WorkerVmHost {
    outbound: Arc<Mutex<Vec<String>>>,
    listeners: Arc<Mutex<Vec<(String, FuncId)>>>,
}

impl VmHost for WorkerVmHost {
    fn call(&mut self, id: u16, _this_val: Value, args: &[Value], vm: &mut Vm) -> Value {
        if id == 332 {
            // addEventListener(type, callback) in the worker global scope.
            if let Some(Value::Func(func)) = args.get(1).copied() {
                let ty = args
                    .first()
                    .map_or_else(String::new, |v| v.format(&vm.heap));
                let mut list = self
                    .listeners
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if !list.iter().any(|(t, f)| *t == ty && *f == func) {
                    list.push((ty, func));
                }
            }
            return Value::Undefined;
        }
        if id == 334 {
            if let Some(Value::Func(func)) = args.get(1).copied() {
                let ty = args
                    .first()
                    .map_or_else(String::new, |v| v.format(&vm.heap));
                self.listeners
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .retain(|(t, f)| !(*t == ty && *f == func));
            }
            return Value::Undefined;
        }
        if id == 445 {
            let msg = match args.first().copied() {
                Some(
                    v @ (Value::Obj(_)
                    | Value::Str(_)
                    | Value::Int(_)
                    | Value::Num(_)
                    | Value::Bool(_)),
                ) => crate::vm::exec_json::json_builtin(38, &[v], &mut vm.heap).format(&vm.heap),
                Some(v) => v.format(&vm.heap),
                None => String::new(),
            };
            self.outbound
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(msg);
        }
        Value::Undefined
    }
}

/// One live dedicated Web Worker instance backed by its own isolated `Vm`.
pub(super) struct WorkerInstance {
    vm: Vm,
    main_obj: ObjId,
    outbound: Arc<Mutex<Vec<String>>>,
    listeners: Arc<Mutex<Vec<(String, FuncId)>>>,
}

/// Instantiates queued `new Worker(url)` calls and pumps bidirectional messages.
pub(super) fn run_worker_tasks(
    main_rt: &mut DomRuntime,
    worker_loader: Option<&WorkerLoader>,
    workers: &mut HashMap<u32, WorkerInstance>,
    max_steps: usize,
) -> Result<usize, JsError> {
    run_worker_rounds(main_rt, worker_loader, workers, max_steps, 0)
}

/// One settling round of the pump: proxy round-trips alternate request and
/// reply across passes, so a chain (getById -> then -> listen) only finishes
/// after several rounds. Bounded to keep a self-posting page finite.
fn run_worker_rounds(
    main_rt: &mut DomRuntime,
    worker_loader: Option<&WorkerLoader>,
    workers: &mut HashMap<u32, WorkerInstance>,
    max_steps: usize,
    round: usize,
) -> Result<usize, JsError> {
    let mut protocol_exchanges = 0_usize;
    let (requests, terminated) = {
        let state = main_rt.host_state();
        let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
        (
            std::mem::take(&mut st.worker_requests),
            std::mem::take(&mut st.terminated_workers),
        )
    };
    let terminated_set: std::collections::HashSet<u32> = terminated.into_iter().collect();
    for &tid in &terminated_set {
        workers.remove(&tid);
    }

    for (wid, url, main_obj) in requests {
        if terminated_set.contains(&wid) {
            // Terminated before the task pump instantiated it: drop it.
            continue;
        }
        let Some(loader) = worker_loader else {
            return Err(JsError::Runtime(format!(
                "no WorkerLoader installed for `{url}`"
            )));
        };
        let src = loader(&url)?;
        let outbound = Arc::new(Mutex::new(Vec::new()));
        let listeners: Arc<Mutex<Vec<(String, FuncId)>>> = Arc::new(Mutex::new(Vec::new()));
        let mut vm = Vm::new().with_host(Box::new(WorkerVmHost {
            outbound: Arc::clone(&outbound),
            listeners: Arc::clone(&listeners),
        }));
        let self_k = vm.heap.intern("self");
        vm.heap
            .set_prop(vm.global_obj, self_k, Value::Obj(vm.global_obj));
        // WorkerGlobalScope has no `window` (HTML 10.2): Vm::new aliases it
        // to the global for classic scripts, so the worker realm removes it.
        let window_k = vm.heap.intern("window");
        vm.heap.delete_prop(vm.global_obj, window_k);
        let pm_k = vm.heap.intern("postMessage");
        vm.heap
            .set_prop(vm.global_obj, pm_k, Value::NativeFunc(445));
        for (name, id) in [("addEventListener", 332_u16), ("removeEventListener", 334)] {
            let k = vm.heap.intern(name);
            vm.heap.set_prop(vm.global_obj, k, Value::NativeFunc(id));
        }
        // Worker-side DOM proxy (HTML 10.2): document/element proxies over
        // the message channel, dispatched by __megi_dom_dispatch.
        if let Err(error) = vm.eval(include_str!("worker_dom_shim.js")) {
            let _ = deliver_worker_error(main_rt, main_obj, &error, &vm);
            continue;
        }
        if let Err(error) = vm.eval(&src) {
            // A worker whose top-level throws reports an error event to the
            // main thread (HTML §10.2.2) instead of failing the page load.
            let _ = deliver_worker_error(main_rt, main_obj, &error, &vm);
            continue;
        }
        workers.insert(
            wid,
            WorkerInstance {
                vm,
                main_obj,
                outbound,
                listeners,
            },
        );
    }

    // Inbound (main -> worker): take each worker's queue only when
    // delivering, and put back whatever the budget could not deliver.
    let mut delivered = 0_usize;
    let wids: Vec<u32> = {
        let state = main_rt.host_state();
        let st = state.lock().unwrap_or_else(PoisonError::into_inner);
        st.worker_inboxes.keys().copied().collect()
    };
    for wid in wids {
        if delivered >= max_steps {
            break;
        }
        if !workers.contains_key(&wid) {
            // Worker terminated: its queued messages are dropped with it.
            let state = main_rt.host_state();
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            st.worker_inboxes.remove(&wid);
            continue;
        }
        let msgs = {
            let state = main_rt.host_state();
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            st.worker_inboxes.remove(&wid).unwrap_or_default()
        };
        let w = workers.get_mut(&wid).expect("worker checked above");
        let mut remaining: Vec<String> = Vec::new();
        for msg in msgs {
            if delivered >= max_steps {
                remaining.push(msg);
                continue;
            }
            if msg.contains("__megi_dom") {
                // Proxy reply or forwarded DOM event: hand it to the shim,
                // never to the worker's own message handlers.
                let payload = parse_message(&mut w.vm, &msg);
                if let Some(Value::Func(dispatch_func)) =
                    prop_by_name(w.vm.global_obj, "__megi_dom_dispatch", &w.vm.heap)
                {
                    w.vm.call_callback_with_this(
                        dispatch_func,
                        Value::Obj(w.vm.global_obj),
                        vec![payload],
                    );
                    w.vm.drain_pending_callbacks();
                    // The proxy's promise chain lives in the worker VM:
                    // settle it so its continuations post the next request.
                    w.vm.run_microtasks();
                    if let Some(error) = w.vm.take_last_error() {
                        let _ = deliver_worker_error(main_rt, w.main_obj, &error, &w.vm);
                    }
                }
                delivered = delivered.saturating_add(1);
                protocol_exchanges += 1;
                continue;
            }
            let listener_funcs: Vec<FuncId> = w
                .listeners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .filter(|(ty, _)| ty == "message")
                .map(|(_, f)| *f)
                .collect();
            let onmessage = prop_by_name(w.vm.global_obj, "onmessage", &w.vm.heap);
            let mut handlers: Vec<FuncId> = listener_funcs;
            if let Some(Value::Func(cb)) = onmessage {
                handlers.push(cb);
            }
            if handlers.is_empty() {
                continue;
            }
            let ev = w.vm.heap.alloc_object(None);
            let dk = w.vm.heap.intern("data");
            let dv = parse_message(&mut w.vm, &msg);
            w.vm.heap.set_prop(ev, dk, dv);
            for cb in handlers {
                if delivered >= max_steps {
                    break;
                }
                w.vm.call_callback_with_this(cb, Value::Obj(w.vm.global_obj), vec![Value::Obj(ev)]);
                w.vm.drain_pending_callbacks();
                if let Some(error) = w.vm.take_last_error() {
                    let _ = deliver_worker_error(main_rt, w.main_obj, &error, &w.vm);
                }
                delivered = delivered.saturating_add(1);
            }
        }
        if !remaining.is_empty() {
            let state = main_rt.host_state();
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            let entry = st.worker_inboxes.entry(wid).or_default();
            entry.splice(0..0, remaining);
        }
    }

    // Outbound (worker -> main): same take/put-back discipline.
    let main_objs: Vec<u32> = workers.keys().copied().collect();
    for wid in main_objs {
        if delivered >= max_steps {
            break;
        }
        let Some(w) = workers.get_mut(&wid) else {
            continue;
        };
        let out: Vec<String> =
            std::mem::take(&mut *w.outbound.lock().unwrap_or_else(PoisonError::into_inner));
        let mut remaining: Vec<String> = Vec::new();
        for msg in out {
            if delivered >= max_steps {
                remaining.push(msg);
                continue;
            }
            if msg.contains("__megi_dom") {
                // Proxy request from the worker: apply it to the owning
                // document and queue the reply on the worker inbox.
                if let Some(reply) =
                    crate::vm::dom_worker_proxy::handle_dom_request(main_rt, wid, &msg)
                {
                    let state = main_rt.host_state();
                    let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
                    let inbox = st.worker_inboxes.entry(wid).or_default();
                    if inbox.len() < crate::vm::dom_worker_proxy::MAX_WORKER_MESSAGES {
                        inbox.push(reply);
                    }
                }
                delivered = delivered.saturating_add(1);
                protocol_exchanges += 1;
                continue;
            }
            let onmessage = prop_by_name(w.main_obj, "onmessage", &main_rt.vm.heap);
            let listener_funcs: Vec<FuncId> = {
                let state = main_rt.host_state();
                let st = state.lock().unwrap_or_else(PoisonError::into_inner);
                st.worker_listeners
                    .get(&w.main_obj)
                    .map_or_else(Vec::new, |entries| {
                        entries
                            .iter()
                            .filter(|(ty, _)| ty == "message")
                            .map(|(_, f)| *f)
                            .collect()
                    })
            };
            if onmessage.is_none() && listener_funcs.is_empty() {
                continue;
            }
            let ev = main_rt.vm.heap.alloc_object(None);
            let dk = main_rt.vm.heap.intern("data");
            let dv = parse_message(&mut main_rt.vm, &msg);
            main_rt.vm.heap.set_prop(ev, dk, dv);
            // The IDL onmessage attribute is invoked before listeners added
            // with addEventListener (#2156).
            let mut cbs: Vec<FuncId> = Vec::with_capacity(listener_funcs.len() + 1);
            if let Some(Value::Func(cb)) = onmessage {
                cbs.push(cb);
            }
            cbs.extend(listener_funcs);
            for cb in cbs {
                if delivered >= max_steps {
                    break;
                }
                main_rt.vm.call_callback_with_this(
                    cb,
                    Value::Obj(w.main_obj),
                    vec![Value::Obj(ev)],
                );
                main_rt.vm.drain_pending_callbacks();
                if let Some(error) = main_rt.vm.take_last_error() {
                    // An exception in the page's reply handler is reported,
                    // not lost (HTML 8.1.3.7.6).
                    let units = error_message_units(&main_rt.vm, &error);
                    main_rt
                        .vm
                        .record_console_error(&String::from_utf16_lossy(&units));
                }
                delivered = delivered.saturating_add(1);
            }
        }
        if !remaining.is_empty() {
            let mut outbound = w.outbound.lock().unwrap_or_else(PoisonError::into_inner);
            outbound.splice(0..0, remaining);
        }
    }
    if protocol_exchanges > 0 && round < 15 {
        delivered = delivered.saturating_add(run_worker_rounds(
            main_rt,
            worker_loader,
            workers,
            max_steps,
            round + 1,
        )?);
    }
    Ok(delivered)
}

/// Reconstructs a transported message value from its JSON text in the
/// receiving realm, falling back to the raw string.
fn parse_message(vm: &mut Vm, json: &str) -> Value {
    let text = Value::Str(vm.heap.intern(json));
    let parsed = crate::vm::exec_json::json_builtin(37, &[text], &mut vm.heap);
    match parsed {
        Value::Undefined => Value::Str(vm.heap.intern(json)),
        other => other,
    }
}

/// Extracts a human-readable message from a thrown VM error.
fn error_message_units(vm: &Vm, error: &crate::vm::VmError) -> Vec<u16> {
    if let crate::vm::VmError::Thrown(Value::Obj(id)) = error
        && let Some(message) = crate::vm::prop_by_name(*id, "message", &vm.heap)
    {
        let units = message.format_units(&vm.heap);
        if !units.is_empty() {
            return units;
        }
    }
    error.to_string().encode_utf16().collect()
}

/// Delivers an `error` event (`{ message }`) to the worker object's
/// `onerror` handler on the main thread. Returns true if delivered.
fn deliver_worker_error(
    main_rt: &mut DomRuntime,
    main_obj: ObjId,
    error: &crate::vm::VmError,
    worker_vm: &Vm,
) -> bool {
    let message = error_message_units(worker_vm, error);
    deliver_error_message(main_rt, main_obj, &message)
}

fn deliver_error_message(main_rt: &mut DomRuntime, main_obj: ObjId, units: &[u16]) -> bool {
    let Some(Value::Func(cb)) = prop_by_name(main_obj, "onerror", &main_rt.vm.heap) else {
        return false;
    };
    let ev = main_rt.vm.heap.alloc_object(None);
    let mk = main_rt.vm.heap.intern("message");
    let mv = main_rt.vm.heap.intern_units(units);
    main_rt.vm.heap.set_prop(ev, mk, Value::Str(mv));
    main_rt
        .vm
        .call_callback_with_this(cb, Value::Obj(main_obj), vec![Value::Obj(ev)]);
    main_rt.vm.drain_pending_callbacks();
    let _ = main_rt.vm.take_last_error();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_worker_messages_survive_zero_budget_and_reach_listeners() {
        let doc = megi_html::parse_document("<html><body></body></html>", false);
        let mut main_rt = DomRuntime::new(doc, "about:blank");
        let outbound = Arc::new(Mutex::new(Vec::new()));
        let listeners: Arc<Mutex<Vec<(String, FuncId)>>> = Arc::new(Mutex::new(Vec::new()));
        let mut vm = Vm::new().with_host(Box::new(WorkerVmHost {
            outbound: Arc::clone(&outbound),
            listeners: Arc::clone(&listeners),
        }));
        for (name, id) in [("addEventListener", 332_u16), ("removeEventListener", 334)] {
            let k = vm.heap.intern(name);
            vm.heap.set_prop(vm.global_obj, k, Value::NativeFunc(id));
        }
        let self_k = vm.heap.intern("self");
        vm.heap
            .set_prop(vm.global_obj, self_k, Value::Obj(vm.global_obj));
        vm.eval(
            "globalThis.__got = ''; globalThis.__got2 = ''; \
             self.onmessage = function (e) { globalThis.__got = e.data; }; \
             addEventListener('message', function (e) { globalThis.__got2 = e.data; });",
        )
        .expect("worker script");
        let main_obj = main_rt.vm.heap.alloc_object(None);
        let mut workers: HashMap<u32, WorkerInstance> = HashMap::new();
        workers.insert(
            7,
            WorkerInstance {
                vm,
                main_obj,
                outbound,
                listeners,
            },
        );
        {
            let state = main_rt.host_state();
            let mut st = state.lock().unwrap_or_else(PoisonError::into_inner);
            st.worker_inboxes
                .insert(7, vec!["41".to_owned(), "42".to_owned()]);
        }
        run_worker_tasks(&mut main_rt, None, &mut workers, 0).expect("zero budget");
        {
            let state = main_rt.host_state();
            let st = state.lock().unwrap_or_else(PoisonError::into_inner);
            assert_eq!(
                st.worker_inboxes.get(&7).map(Vec::len),
                Some(2),
                "undelivered messages must stay queued"
            );
        }
        run_worker_tasks(&mut main_rt, None, &mut workers, 10).expect("deliver");
        let w = workers.get_mut(&7).expect("worker");
        assert_eq!(
            w.vm.eval("globalThis.__got")
                .expect("onmessage got")
                .format(&w.vm.heap),
            "42"
        );
        assert_eq!(
            w.vm.eval("globalThis.__got2")
                .expect("listener got")
                .format(&w.vm.heap),
            "42"
        );
    }
}

#[cfg(test)]
#[path = "workers_tests.rs"]
mod listener_tests;
