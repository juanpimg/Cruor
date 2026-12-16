//! Boa-free Web-standard DOM runtime on [`super::Vm`] + [`megi_core::Document`]:
//! real ECMAScript accessors (`textContent`, `innerHTML`, `id`, ...) backed by
//! `Value::Accessor`, unlike the legacy callback-style `DomHost` in `host.rs`.

use std::sync::{Arc, Mutex, PoisonError};

use megi_core::Document;

use super::dom_events::{UiDispatch, UiEventFields, dispatch_ui_event_from_state};
use super::dom_host_state::{ListenerTarget, NativeHostState};
use super::exec_async::CheckpointSource;
use super::value::Value;
use super::{Vm, VmError};

mod node_prototype;

/// Checkpoint rounds per call: a round that drained nothing stops the loop,
/// so a source that keeps requeueing work cannot hang the page.
const MAX_CHECKPOINT_ROUNDS: usize = 100;

/// Gap APIs prelude parts (URL, streams, fetch, Intl subsets), shared
/// verbatim with the former Boa realm install path. The late part (fetch,
/// Headers, Response, ...) is concatenated inside a host-defined installer
/// function in the early part so the VM's lazy function-body parsing skips
/// it until a page first touches one of those globals; the after part
/// installs the lazy accessor globals and carries the remaining sections.
const GAP_PRELUDE_EARLY: &str = include_str!("preludes/prelude_early.js");
const GAP_PRELUDE_LATE: &str = include_str!("preludes/prelude_late.js");
const GAP_PRELUDE_AFTER: &str = include_str!("preludes/prelude_after.js");
const MEDIA_PRELUDE: &str = include_str!("preludes/media_prelude.js");
const MSE_PRELUDE: &str = include_str!("preludes/mse_prelude.js");

/// Self-contained, `boa_engine`-free JS runtime bound to a `megi_core::Document`.
pub struct DomRuntime {
    pub vm: Vm,
    doc: Arc<Mutex<Document>>,
    host_state: Arc<Mutex<NativeHostState>>,
}

impl DomRuntime {
    /// Creates a native-VM runtime over `doc` and installs `document`/`window` globals.
    #[must_use]
    pub fn new(doc: Document, url: impl Into<String>) -> Self {
        let doc = Arc::new(Mutex::new(doc));
        let mut vm = Vm::new();
        super::dom_builtins::install_array_extras(&mut vm.heap, vm.global_obj);
        let node_proto = node_prototype::install_node_prototype(&mut vm.heap, vm.global_obj);
        let interfaces =
            super::dom_interfaces::install_interfaces(&mut vm.heap, vm.global_obj, node_proto);
        let url_str = url.into();
        let (web_apis, doc_obj) = super::dom_web_apis::install_web_apis(
            &mut vm.heap,
            vm.global_obj,
            node_proto,
            &url_str,
        );
        // WHATWG DOM §4.5: the global `document` object is the Node wrapper
        // for the Document's root node, so tree identity, Node methods and
        // MutationObserver targets all resolve to that same object.
        let root = doc.lock().unwrap_or_else(PoisonError::into_inner).root();
        super::dom_events::register_wrapper(root, doc_obj, node_proto, &mut vm.heap);
        vm.heap.set_proto(doc_obj, interfaces.document);
        for (name, id) in [
            ("createProcessingInstruction", 985_u16),
            ("importNode", 986),
            ("createElementNS", 990),
        ] {
            let key = vm.heap.intern(name);
            vm.heap.set_prop(doc_obj, key, Value::NativeFunc(id));
        }
        let dom_parser_key = vm.heap.intern("DOMParser");
        vm.heap
            .set_prop(vm.global_obj, dom_parser_key, Value::NativeFunc(993));
        super::dom_custom_elements::install_custom_elements(
            &mut vm.heap,
            vm.global_obj,
            interfaces.custom_element_registry,
        );
        let mut state = NativeHostState::new(url_str, doc_obj, vm.global_obj, node_proto);
        super::dom_providers::install_provider_apis(
            &mut vm.heap,
            vm.global_obj,
            node_proto,
            doc_obj,
            &mut state,
        );
        super::dom_browser_apis::install_browser_apis(&mut vm.heap, vm.global_obj, doc_obj);
        // Document.prototype carries the document's callable surface so
        // wrappers obtained via getRootNode()/parentNode (whose prototype
        // is the Document interface proto) expose the same methods and
        // accessors as the `document` object itself.
        {
            let entries: Vec<(super::value::StrId, Value)> =
                vm.heap.object(doc_obj).map_or_else(Vec::new, |obj| {
                    let shape = vm.heap.shape(obj.shape);
                    shape
                        .props
                        .iter()
                        .filter_map(|&(key, slot)| {
                            obj.slots
                                .get(slot as usize)
                                .copied()
                                .map(|value| (key, value))
                        })
                        .collect()
                });
            for (key, value) in entries {
                if matches!(
                    value,
                    Value::Func(_) | Value::NativeFunc(_) | Value::Accessor(_)
                ) {
                    vm.heap.set_prop(interfaces.document, key, value);
                }
            }
        }
        super::dom_media_api::install_media_hooks(&mut vm.heap, vm.global_obj);
        let host_state = Arc::new(Mutex::new(state));
        vm.dom_state = Some((Arc::clone(&host_state), Arc::clone(&doc)));
        vm = vm.with_host(Box::new(super::dom_vm_host::WebDomHost::new(
            Arc::clone(&doc),
            node_proto,
            Arc::clone(&host_state),
            web_apis,
        )));
        // Gap-API prelude (URL, fetch/Response, streams, Intl subsets):
        // pure-JS surface the Boa realm installed at startup, now evaluated
        // into every VM realm (guarded per file so one bad section cannot
        // starve the defines that follow it).
        {
            // Snapshot native globals: prelude define() calls replace some
            // constructors (Node, FocusEvent, ...) with JS stubs that would
            // break instanceof behaviour; new prelude globals are kept.
            let native_globals: Vec<(String, Value)> = {
                let mut saved = Vec::new();
                if let Some(global) = vm.heap.object(vm.global_obj) {
                    let shape = vm.heap.shape(global.shape);
                    for &(key, slot) in &shape.props {
                        if let Some(value) = global.slots.get(slot as usize).copied() {
                            saved.push((vm.heap.get_str(key), value));
                        }
                    }
                }
                saved
            };
            // The early part ends inside the prelude IIFE and the after part
            // closes it; the late part is concatenated between them inside
            // the installer's function body (lazy-parsed, runs on first use).
            let wrapped = format!(
                "try {{\n{GAP_PRELUDE_EARLY}{GAP_PRELUDE_LATE}{GAP_PRELUDE_AFTER}\n}} catch (e) {{}}"
            );
            let _ = vm.eval(&wrapped);
            for (name, value) in native_globals {
                // The prelude fetch wrapper (Request/Response normalization,
                // streams, abort) wins over the native 401 for the global;
                // the native bridge stays available as __megi_fetch_native.
                if name == "fetch" {
                    continue;
                }
                let key = vm.heap.intern(&name);
                // Raw own-slot read instead of get_prop: get_prop on a
                // lazy accessor global would invoke its getter (firing
                // __megiInstallLateGap, which runs the whole late body)
                // just to compare values. The shape read compares the
                // stored slot directly and fires nothing.
                let unchanged = vm.heap.object(vm.global_obj).is_some_and(|global| {
                    let shape = vm.heap.shape(global.shape);
                    shape
                        .slot_of(key)
                        .and_then(|slot| global.slots.get(slot as usize).copied())
                        .is_some_and(|current| current == value)
                });
                if !unchanged {
                    vm.heap.set_prop(vm.global_obj, key, value);
                }
            }
            // Stash the restored native AbortController for the lazy
            // gap-API installer: when the late prelude body eventually runs
            // on first access, its define() would otherwise replace the
            // native with the prelude class (the eager install restored the
            // native here instead).
            let abort_key = vm.heap.intern("AbortController");
            if let Some((value, _)) = vm.heap.get_prop(vm.global_obj, abort_key) {
                let hidden_key = vm.heap.intern("__megi_native_AbortController");
                vm.heap.set_prop(vm.global_obj, hidden_key, value);
            }
        }
        // The native FormData (multipart boundary shared with the fetch
        // bridge) wins over the prelude class: the bridge serializes it.
        let form_data_key = vm.heap.intern("FormData");
        vm.heap
            .set_prop(vm.global_obj, form_data_key, Value::NativeFunc(626));
        // Same stash for FormData, for the lazy installer's restore.
        let hidden_form_data_key = vm.heap.intern("__megi_native_FormData");
        vm.heap
            .set_prop(vm.global_obj, hidden_form_data_key, Value::NativeFunc(626));
        // The prelude fetch wrapper is the global `fetch` (see the snapshot
        // restore skip above): it normalizes Request/headers/bodies and
        // aborts, then delegates transport to the native bridge (664),
        // which validates headers and runs the provider synchronously.
        // Native Latin-1 atob/btoa win over the prelude helpers.
        for (name, mid) in [("atob", 350_u16), ("btoa", 351)] {
            let key = vm.heap.intern(name);
            vm.heap.set_prop(vm.global_obj, key, Value::NativeFunc(mid));
        }
        // Minimal DOMException for media/MSE prelude error paths.
        let _ = vm.eval(
            "try { if (typeof DOMException === 'undefined') { \
             globalThis.DOMException = function (message, name) { \
               this.message = message ? String(message) : ''; \
               this.name = name ? String(name) : 'Error'; }; } } catch (e) {}",
        );
        // Media element + MSE surfaces, lazy: each prelude is a function
        // body behind `__megiInstallMedia`/`__megiInstallMse` (accessors on
        // their globals and on the host objects they patch), so pages with
        // no media skip their parse entirely. The installers wire the
        // <video>/<audio> tag prototypes from JS once the media body runs.
        let _ = vm.eval(&format!(
            "try {{\n{MEDIA_PRELUDE}\n{MSE_PRELUDE}\n}} catch (e) {{}}"
        ));
        // Pages that already contain media elements need the installer up
        // front: scripts read videoWidth/duration through the media
        // prelude's getters without ever touching its lazy globals.
        let has_media = {
            let guard = doc.lock().unwrap_or_else(PoisonError::into_inner);
            guard.descendants(guard.root()).any(|nid| {
                guard
                    .try_node(nid)
                    .and_then(|n| n.as_element())
                    .is_some_and(|el| {
                        el.namespace == megi_core::Namespace::Html
                            && matches!(guard.name_str(el.local_name), "video" | "audio")
                    })
            })
        };
        if has_media {
            super::dom_media_api::ensure_media_installed(&mut vm, &host_state);
        }
        // Prelude installation parses above must not pollute the embedder-
        // visible script-cache accounting (parses/hits/len start at the
        // first user script).
        vm.stats.script_parses = 0;
        vm.stats.script_cache_hits = 0;
        vm.clear_script_cache();
        Self {
            vm,
            doc,
            host_state,
        }
    }

    /// Returns shared host state (providers, cookies, readyState, canvas store, listeners).
    #[must_use]
    pub fn host_state(&self) -> Arc<Mutex<NativeHostState>> {
        Arc::clone(&self.host_state)
    }

    /// Evaluates a script string and returns its formatted completion value.
    pub fn eval(&mut self, script: &str) -> Result<String, VmError> {
        let value = self.vm.eval(script)?;
        Ok(value.format(&self.vm.heap))
    }

    pub fn run_timers(&mut self) {
        self.vm.run_timers();
        // Deferred (AbortSignal) fetches settle at this checkpoint too.
        if super::dom_fetch::drain_pending_fetches(&mut self.vm, &self.host_state) > 0 {
            self.vm.run_microtasks();
        }
        if super::dom_xhr_lifecycle::drain_pending_xhrs(&mut self.vm, &self.doc, &self.host_state)
            > 0
        {
            self.vm.run_microtasks();
        }
        if super::dom_xr::drain_xr_frames(&mut self.vm, &self.doc, &self.host_state) > 0 {
            self.vm.run_microtasks();
        }
        // Playing media clocks advance to the virtual now here.
        if super::dom_media_api::advance_and_queue(&mut self.vm, &self.doc, &self.host_state) > 0 {
            self.vm.run_microtasks();
        }
    }

    /// Runs queued microtasks without advancing macrotask timers;
    /// MutationObserver delivery rides the same checkpoint (DOM §4.4.1),
    /// repeating until a full round produces nothing (bounded).
    pub fn run_microtasks(&mut self) {
        // Fast path: nothing queued anywhere (the common case after a
        // classic script with no promise/microtask work). The condition is
        // derived from `checkpoint_sources()`, never hand-listed, so no
        // queue can be omitted (regression 879c3eb4: `pending_callbacks`
        // and XR frames were skipped and iframe messaging broke).
        {
            let st = self
                .host_state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !self.checkpoint_has_work(&st) {
                return;
            }
        }
        for _ in 0..MAX_CHECKPOINT_ROUNDS {
            let mut drained = 0;
            let sources = self.vm.checkpoint_sources();
            for &source in sources {
                drained += self.drain_checkpoint_source(source);
            }
            if drained == 0 {
                break;
            }
        }
    }

    /// Fast-path condition, derived from [`Vm::checkpoint_sources`].
    fn checkpoint_has_work(&self, st: &NativeHostState) -> bool {
        self.vm
            .has_checkpoint_work(|source| host_has_pending(st, source))
    }

    /// Drains one source and returns how many host jobs it took.
    ///
    /// Exhaustive on purpose: a new [`CheckpointSource`] fails to compile
    /// until its drain is wired here and its queue in `host_has_pending`.
    fn drain_checkpoint_source(&mut self, source: CheckpointSource) -> usize {
        match source {
            CheckpointSource::VmMicrotasks => {
                self.vm.run_microtasks();
                0
            }
            // The checkpoint above drains deferred host callbacks too.
            CheckpointSource::HostCallbacks => 0,
            CheckpointSource::PendingFetch => {
                super::dom_fetch::drain_pending_fetches(&mut self.vm, &self.host_state)
            }
            CheckpointSource::PendingXhr => super::dom_xhr_lifecycle::drain_pending_xhrs(
                &mut self.vm,
                &self.doc,
                &self.host_state,
            ),
            CheckpointSource::XrFrames => {
                super::dom_xr::drain_xr_frames(&mut self.vm, &self.doc, &self.host_state)
            }
            CheckpointSource::MutationObserver => {
                super::dom_observers::poll_and_queue(&mut self.vm, &self.doc, &self.host_state)
            }
            CheckpointSource::CustomReactions => {
                super::dom_upgrade::drain_reactions(&mut self.vm, &self.doc, &self.host_state)
            }
            CheckpointSource::Intersection => {
                super::dom_intersection_poll::poll_and_queue_intersection(
                    &mut self.vm,
                    &self.doc,
                    &self.host_state,
                )
            }
            CheckpointSource::Dialog => {
                super::dom_events::drain_dialog_events(&mut self.vm, &self.doc, &self.host_state)
            }
            CheckpointSource::Media => {
                super::dom_media_api::advance_and_queue(&mut self.vm, &self.doc, &self.host_state)
            }
        }
    }

    /// Borrows the live document guard (ADR-002: Boa-free runtime).
    #[cfg_attr(not(feature = "native-vm"), allow(dead_code))]
    pub(crate) fn document_guard(&self) -> std::sync::MutexGuard<'_, Document> {
        self.doc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Shared handle to the live DOM document.
    #[must_use]
    pub fn document(&self) -> Arc<Mutex<Document>> {
        Arc::clone(&self.doc)
    }

    /// Replaces the backing document, returning the previous one.
    pub fn replace_document(&mut self, new_doc: Document) -> Document {
        let mut guard = self.doc.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *guard, new_doc)
    }

    /// Dispatches a structured UI event from Rust to JS listeners.
    pub fn dispatch_ui_event_from_host(
        &mut self,
        target: ListenerTarget,
        event_type: &str,
        bubbles: bool,
        cancelable: bool,
        fields: &UiEventFields,
    ) -> Result<bool, VmError> {
        dispatch_ui_event_from_state(
            &mut self.vm,
            &self.doc,
            &self.host_state,
            UiDispatch {
                target,
                event_type,
                bubbles,
                cancelable,
                extra: fields,
            },
        )
    }
}

/// Host-backed checkpoint queues: whether `source` has pending work.
///
/// One arm per source, no wildcard: a new [`CheckpointSource`] fails to
/// compile until it is classified here.
fn host_has_pending(st: &NativeHostState, source: CheckpointSource) -> bool {
    match source {
        // VM-local queues are inspected by `Vm::has_checkpoint_work`.
        CheckpointSource::VmMicrotasks | CheckpointSource::HostCallbacks => false,
        CheckpointSource::PendingFetch => !st.pending_fetches.is_empty(),
        CheckpointSource::PendingXhr => !st.pending_xhrs.is_empty(),
        CheckpointSource::XrFrames => !st.xr_pending_frames.is_empty(),
        CheckpointSource::MutationObserver => !st.mutation_registrations.is_empty(),
        CheckpointSource::CustomReactions => !st.custom_reactions.is_empty(),
        CheckpointSource::Intersection => !st.intersection_registrations.is_empty(),
        CheckpointSource::Dialog => !st.pending_dialog_events.is_empty(),
        CheckpointSource::Media => st.media_store.any_active(),
    }
}

impl Vm {
    /// Fast-path predicate: true when any checkpoint source has pending work.
    ///
    /// `host_pending` answers for the DOM-host queues; VM-local sources are
    /// read here. The match is exhaustive on purpose: a new source forces a
    /// decision instead of being silently skipped.
    pub fn has_checkpoint_work(
        &self,
        mut host_pending: impl FnMut(CheckpointSource) -> bool,
    ) -> bool {
        self.checkpoint_sources()
            .iter()
            .any(|&source| match source {
                CheckpointSource::VmMicrotasks => !self.microtasks.is_empty(),
                CheckpointSource::HostCallbacks => !self.pending_callbacks.is_empty(),
                CheckpointSource::PendingFetch
                | CheckpointSource::PendingXhr
                | CheckpointSource::XrFrames
                | CheckpointSource::MutationObserver
                | CheckpointSource::CustomReactions
                | CheckpointSource::Intersection
                | CheckpointSource::Dialog
                | CheckpointSource::Media => host_pending(source),
            })
    }
}
