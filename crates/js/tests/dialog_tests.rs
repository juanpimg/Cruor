//! #1546: HTMLDialogElement show/showModal/close and the `open` / `returnValue` API.

#![cfg(feature = "js")]

use megi_js::runtime::JsRuntime;

fn runtime() -> JsRuntime {
    JsRuntime::new().expect("runtime")
}

#[test]
fn dialog_show_and_close_toggle_open_and_fire_events() {
    let mut runtime = runtime();
    // HTML 4.9.14 queues toggle/close events as tasks, so the test pumps the
    // event loop between the lifecycle steps instead of reading them in the
    // same script (the synchronous read only ever saw empty lists).
    runtime
        .eval(
            "var d = document.createElement('dialog'); document.body.appendChild(d); \
             var events = []; \
             d.addEventListener('toggle', function () { events.push('toggle'); }); \
             d.addEventListener('close', function () { events.push('close'); }); \
             var initial = d.open; \
             d.show(); var afterShow = d.open;",
            "t",
        )
        .expect("dialog show");
    runtime.run_microtasks().expect("toggle task");
    runtime
        .eval("d.close('done'); var afterClose = d.open;", "t")
        .expect("dialog close");
    runtime.run_microtasks().expect("close tasks");
    let out = runtime
        .eval(
            "String([initial, afterShow, afterClose, d.returnValue, events.join(',')].join('|'))",
            "t",
        )
        .expect("dialog summary");
    // HTML 4.9.14: show() queues one toggle; close() queues toggle and close.
    assert_eq!(
        out, "false|true|false|done|toggle,toggle,close",
        "dialog lifecycle: {out}"
    );
}

#[test]
fn dialog_show_modal_marks_modality() {
    let mut runtime = runtime();
    let out = runtime
        .eval(
            "var d = document.createElement('dialog'); document.body.appendChild(d); \
             d.showModal(); var modal = d.hasAttribute('data-megi-modal'); \
             d.close(); var cleared = d.hasAttribute('data-megi-modal'); \
             String(modal && !cleared && !d.open);",
            "t",
        )
        .expect("showModal");
    assert_eq!(out, "true");
}

#[test]
fn dialog_open_property_sets_attribute() {
    let mut runtime = runtime();
    let out = runtime
        .eval(
            "var d = document.createElement('dialog'); d.open = true; \
             var a = d.hasAttribute('open'); d.open = false; \
             String(a && !d.hasAttribute('open'));",
            "t",
        )
        .expect("open property");
    assert_eq!(out, "true");
}
