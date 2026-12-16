//! Microtask checkpoint registry: the checkpoint must consult every queue, and
//! its fast path must be derived from the one source list.
//!
//! Regression context: 879c3eb4 added a hand-listed fast path that omitted
//! `Vm::pending_callbacks` (and later XR frames), which broke
//! `iframe_bidirectional_post_message_reaches_parent_and_child_pixels`.
//!
//! // PENDING_VERIFY: cargo test -p megi-js --test checkpoint_tests

use megi_js::vm::Value;
use megi_js::vm::Vm;
use megi_js::vm::VmHost;
use megi_js::vm::exec::CheckpointSource;

/// Independent restatement of the complete list: the test fails if a source
/// is added, removed or reordered without updating this expectation.
const EXPECTED_SOURCES: &[CheckpointSource] = &[
    CheckpointSource::VmMicrotasks,
    CheckpointSource::HostCallbacks,
    CheckpointSource::PendingFetch,
    CheckpointSource::PendingXhr,
    CheckpointSource::XrFrames,
    CheckpointSource::MutationObserver,
    CheckpointSource::CustomReactions,
    CheckpointSource::Intersection,
    CheckpointSource::Dialog,
    CheckpointSource::Media,
];

/// Sources whose queues live on the DOM host instead of the VM.
fn host_sources() -> Vec<CheckpointSource> {
    EXPECTED_SOURCES
        .iter()
        .copied()
        .filter(|source| {
            !matches!(
                source,
                CheckpointSource::VmMicrotasks | CheckpointSource::HostCallbacks
            )
        })
        .collect()
}

#[test]
fn checkpoint_sources_enumerates_every_source_in_drain_order() {
    let vm = Vm::new();
    assert_eq!(vm.checkpoint_sources(), EXPECTED_SOURCES);
    assert_eq!(CheckpointSource::ALL, EXPECTED_SOURCES);
}

#[test]
fn checkpoint_sources_has_no_duplicates() {
    let sources = Vm::new().checkpoint_sources();
    for (index, source) in sources.iter().enumerate() {
        assert!(
            !sources[index + 1..].contains(source),
            "{source:?} is listed twice"
        );
    }
}

#[test]
fn fast_path_consults_every_host_source() {
    let vm = Vm::new();
    let mut seen = Vec::new();
    let any = vm.has_checkpoint_work(|source| {
        seen.push(source);
        false
    });
    assert!(!any, "a fresh VM and an idle host have no checkpoint work");
    assert_eq!(seen, host_sources());
}

#[test]
fn fast_path_reports_each_host_source_individually() {
    let vm = Vm::new();
    let host = host_sources();
    for &pending in EXPECTED_SOURCES {
        let any = vm.has_checkpoint_work(|source| source == pending);
        assert_eq!(any, host.contains(&pending), "source {pending:?}");
    }
}

#[test]
fn fast_path_sees_vm_microtasks_and_clears_after_draining() {
    let mut vm = Vm::new();
    vm.eval("Promise.resolve(1).then(function () {});")
        .expect("script evaluates");
    assert!(
        vm.has_checkpoint_work(|_| false),
        "a queued promise job is checkpoint work"
    );
    vm.run_microtasks();
    assert!(
        !vm.has_checkpoint_work(|_| false),
        "the checkpoint drained the queue"
    );
}

/// Re-entrant checkpoint requests from inside a running microtask.
struct NestedCheckpointHost;

impl VmHost for NestedCheckpointHost {
    fn call(&mut self, _id: u16, _this_val: Value, _args: &[Value], vm: &mut Vm) -> Value {
        // `host.add()` calls this from inside microtask A: the nested
        // checkpoint must return instead of draining microtask B.
        vm.run_microtasks();
        Value::Undefined
    }
}

#[test]
fn checkpoint_guard_blocks_reentrant_drain_and_then_recovers() {
    let mut vm = Vm::new().with_host(Box::new(NestedCheckpointHost));
    vm.eval(
        "var order = ''; \
         Promise.resolve().then(function () { order += 'A1'; host.add(); order += 'A2'; }); \
         Promise.resolve().then(function () { order += 'B'; });",
    )
    .expect("script evaluates");
    vm.run_microtasks();
    assert_eq!(
        vm.eval("order").expect("order reads").format(&vm.heap),
        "A1A2B",
        "the nested checkpoint must not drain B before A finishes"
    );
    vm.eval("order += '-'; Promise.resolve().then(function () { order += 'C'; });")
        .expect("second script evaluates");
    vm.run_microtasks();
    assert_eq!(
        vm.eval("order").expect("order reads").format(&vm.heap),
        "A1A2B-C",
        "the guard must clear after the outer checkpoint"
    );
}

#[test]
fn run_microtasks_with_checkpoint_is_the_guarded_entry_point() {
    let mut vm = Vm::new();
    vm.eval("var done = false; Promise.resolve().then(function () { done = true; });")
        .expect("script evaluates");
    vm.run_microtasks_with_checkpoint();
    assert_eq!(
        vm.eval("done").expect("done reads").format(&vm.heap),
        "true"
    );
}

/// Returns the source of the first `fn {name}` item, up to its matching brace.
fn function_source<'a>(file: &'a str, name: &str) -> &'a str {
    let signature = format!("fn {name}");
    let start = file
        .find(&signature)
        .unwrap_or_else(|| panic!("{signature} not found"));
    let open = start + file[start..].find('{').expect("function body");
    let mut depth = 0_u32;
    for (offset, ch) in file[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &file[start..open + offset + 1];
                }
            }
            _ => {}
        }
    }
    panic!("{signature} is not closed");
}

#[test]
fn fast_path_cannot_be_constructed_separately_from_the_source_list() {
    let source = include_str!("../src/vm/dom_runtime.rs");
    let fast_path = function_source(source, "checkpoint_has_work");
    assert!(
        fast_path.contains("has_checkpoint_work"),
        "the fast path must go through Vm::has_checkpoint_work, which walks \
         checkpoint_sources()"
    );
    assert!(
        !fast_path.contains("is_empty") && !fast_path.contains("any_active"),
        "the fast path must not hand-list queues: {fast_path}"
    );
    let entry = function_source(source, "run_microtasks");
    assert!(
        entry.contains("checkpoint_has_work"),
        "run_microtasks must use the derived fast path"
    );
}

#[test]
fn host_mapping_classifies_every_source_without_a_wildcard() {
    let source = include_str!("../src/vm/dom_runtime.rs");
    let mapping = function_source(source, "host_has_pending");
    for source in EXPECTED_SOURCES {
        let arm = format!("CheckpointSource::{source:?}");
        assert!(mapping.contains(arm.as_str()), "missing host arm for {arm}");
    }
    assert!(
        !mapping.contains("_ =>"),
        "a wildcard arm would let a new source go unchecked"
    );
}

#[test]
fn drain_loop_wires_every_source_without_a_wildcard() {
    let source = include_str!("../src/vm/dom_runtime.rs");
    let drain = function_source(source, "drain_checkpoint_source");
    for source in EXPECTED_SOURCES {
        let arm = format!("CheckpointSource::{source:?}");
        assert!(drain.contains(arm.as_str()), "missing drain for {arm}");
    }
    assert!(
        !drain.contains("_ =>"),
        "a wildcard arm would let a new source go undrained"
    );
}
