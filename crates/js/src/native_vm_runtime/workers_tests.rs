//! Listener and message round-trip tests for the worker pump (split from
//! workers.rs for the per-file size cap).

use super::*;
use crate::vm::DomRuntime;

#[test]
fn worker_messages_reach_main_thread_add_event_listeners() {
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut main_rt = DomRuntime::new(doc, "https://x.test/");
    // These tests drive the pump with a loader directly; declare that a
    // loader exists so the Worker constructor accepts the request.
    main_rt
        .host_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .worker_loader_available = true;
    main_rt
        .vm
        .eval(
            "globalThis.__mainGot = ''; \
                 var w = new Worker('w.js'); \
                 w.addEventListener('message', function (e) { globalThis.__mainGot = e.data; }); \
                 w.postMessage(41); w;",
        )
        .expect("worker setup");
    let loader: WorkerLoader = Arc::new(|_url| {
        Ok("self.onmessage = function (e) { postMessage('back:' + e.data); };".to_owned())
    });
    let mut workers: HashMap<u32, WorkerInstance> = HashMap::new();
    run_worker_tasks(&mut main_rt, Some(&loader), &mut workers, 10).expect("pump");
    assert_eq!(
        main_rt
            .vm
            .eval("globalThis.__mainGot")
            .expect("main got")
            .format(&main_rt.vm.heap),
        "back:41"
    );
}

#[test]
fn lone_surrogate_survives_worker_round_trip() {
    // JSON transport escapes lone halves as \udXXX, so a lone
    // surrogate string echoes back with its unit intact.
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut main_rt = DomRuntime::new(doc, "https://x.test/");
    // These tests drive the pump with a loader directly; declare that a
    // loader exists so the Worker constructor accepts the request.
    main_rt
        .host_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .worker_loader_available = true;
    main_rt
            .vm
            .eval(
                "globalThis.__code = -1; \
                 var w = new Worker('w.js'); \
                 w.addEventListener('message', function (e) { globalThis.__code = e.data.charCodeAt(0); }); \
                 w.postMessage('\\uD834'); w;",
            )
            .expect("worker setup");
    let loader: WorkerLoader =
        Arc::new(|_url| Ok("self.onmessage = function (e) { postMessage(e.data); };".to_owned()));
    let mut workers: HashMap<u32, WorkerInstance> = HashMap::new();
    run_worker_tasks(&mut main_rt, Some(&loader), &mut workers, 10).expect("pump");
    assert_eq!(
        main_rt
            .vm
            .eval("globalThis.__code")
            .expect("main got")
            .format(&main_rt.vm.heap),
        "55348"
    );
}

#[test]
fn lone_surrogate_worker_error_message_round_trips() {
    // The error event delivered to the main thread carries the
    // thrown Error's message in WTF-16 units (no lossy decode).
    let doc = megi_html::parse_document("<html><body></body></html>", false);
    let mut main_rt = DomRuntime::new(doc, "https://x.test/");
    // These tests drive the pump with a loader directly; declare that a
    // loader exists so the Worker constructor accepts the request.
    main_rt
        .host_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .worker_loader_available = true;
    main_rt
        .vm
        .eval(
            "globalThis.__code = -1; \
                 var w = new Worker('w.js'); \
                 w.onerror = function (e) { globalThis.__code = e.message.charCodeAt(0); }; \
                 w.postMessage('go'); w;",
        )
        .expect("worker setup");
    let loader: WorkerLoader = Arc::new(|_url| {
        Ok("self.onmessage = function (e) { throw new Error('\\uD834'); };".to_owned())
    });
    let mut workers: HashMap<u32, WorkerInstance> = HashMap::new();
    run_worker_tasks(&mut main_rt, Some(&loader), &mut workers, 10).expect("pump");
    assert_eq!(
        main_rt
            .vm
            .eval("globalThis.__code")
            .expect("main got")
            .format(&main_rt.vm.heap),
        "55348"
    );
}
