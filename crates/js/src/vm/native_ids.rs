//! Central registry of native ids routed through the DOM host bridge.
//!
//! Servo keeps the DOM bindings (`script_bindings`) separate from the script
//! engine (`script`) and guards the boundary with invariant lints ("Crown").
//! Megi's native ids are plain `u16` values shared by every dispatcher, so the
//! same guard starts here: one const table names the owner of each host-routed
//! id block and `tools/check_native_ids.py` audits it against the match arms of
//! [`super::dom_vm_host`]. [`route_owner`] is the linear lookup used by tests
//! and tooling; the runtime keeps dispatching directly.
//!
//! Scope: ids `350..=1157` that reach [`super::dom_vm_host::WebDomHost`].
//! Ids handled before the host bridge (`563..=580`, `1072`, `1141..=1157`) are
//! documented in their dispatchers and intentionally absent here.
//!
//! Entry shape: a sparse id space needs both bounds per block, so an entry is
//! `(first, last, owner, description)` with inclusive bounds. One entry per id
//! would be ~450 lines and exceed the 400-line budget (AGENTS.md §4).

/// One host-routed id block: inclusive bounds, owner module and description.
pub type NativeIdRange = (u16, u16, &'static str, &'static str);

/// Immutable table of native id blocks.
#[derive(Clone, Copy, Debug)]
pub struct NativeIdRegistry {
    ranges: &'static [NativeIdRange],
}

impl NativeIdRegistry {
    const fn new(ranges: &'static [NativeIdRange]) -> Self {
        Self { ranges }
    }

    /// All registered blocks, sorted by first id and non-overlapping.
    pub fn ranges(&self) -> &'static [NativeIdRange] {
        self.ranges
    }

    /// Owner of `id`, or `None` when the host bridge does not route it.
    ///
    /// Linear search: the table is short and immutable.
    pub fn owner(&self, id: u16) -> Option<&'static str> {
        self.ranges
            .iter()
            .find(|(first, last, _, _)| (*first..=*last).contains(&id))
            .map(|(_, _, owner, _)| *owner)
    }
}

/// Host-routed native id blocks.
///
/// Servo Book: `script_bindings` / invariant lint. Keep sorted by first id.
#[rustfmt::skip]
pub const NATIVE_IDS: NativeIdRegistry = NativeIdRegistry::new(&[
    (350, 351, "dom_web_apis", "atob/btoa (HTML §8.3)"),
    (352, 361, "dom_web_apis", "localStorage/sessionStorage (HTML §12.2)"),
    (362, 375, "dom_web_apis", "print helpers, classList and style accessors"),
    (380, 400, "dom_providers", "computed style, viewport, scroll, matchMedia, history"),
    (401, 419, "dom_net_canvas", "fetch, XHR, WebSocket and canvas context"),
    (420, 420, "dom_vm_host", "window.allow_eval getter"),
    (421, 426, "dom_providers", "location actions, cookies, readyState"),
    (427, 430, "dom_net_canvas", "canvas drawing ops"),
    (431, 432, "dom_vm_host", "Event preventDefault/stopPropagation flags"),
    (433, 444, "dom_browser_apis", "print, Notification, Worker, document accessors"),
    (450, 450, "dom_timers", "window.postMessage (HTML §9.4)"),
    (451, 451, "dom_shadow", "attachShadow"),
    (470, 470, "dom_providers", "location.href getter"),
    (501, 512, "dom_web_apis", "legacy CSSStyleDeclaration accessors"),
    (540, 544, "dom_net_canvas", "canvas ops"),
    (560, 562, "dom_node_extras", "getClientRects/DOMRectList"),
    (581, 601, "dom_net_canvas", "canvas ops"),
    (613, 613, "dom_web_apis", "style declaration helper"),
    (614, 616, "dom_observers", "MutationObserver observe/disconnect/takeRecords"),
    (621, 632, "dom_net_canvas", "canvas ops"),
    (634, 638, "dom_intersection_poll", "IntersectionObserver ctor and methods"),
    (645, 645, "dom_net_canvas", "canvas op"),
    (646, 661, "dom_frame_bridge", "iframe accessors, proxies, postMessage"),
    (663, 669, "dom_net_canvas", "canvas ops"),
    (672, 672, "dom_vm_host", "performance.now()"),
    (680, 695, "dom_media_api", "media/MSE hooks"),
    (700, 721, "dom_webgpu", "WebGPU device/encoder/buffer surface"),
    (800, 861, "dom_web_apis", "style getters (800 + index)"),
    (960, 974, "dom_interface_api", "interface constructors and members"),
    (975, 978, "dom_custom_elements", "custom element reactions"),
    (979, 984, "dom_interface_api", "interface members"),
    (987, 989, "dom_interface_api", "prefix getter, MutationObserver ctor"),
    (991, 991, "dom_builtins", "Array.from"),
    (992, 992, "dom_canvas_ops", "getImageData"),
    (1000, 1061, "dom_web_apis", "style setters (1000 + index)"),
    (1070, 1070, "dom_vm_host", "Event stopImmediatePropagation"),
    (1071, 1071, "dom_interface_api", "interface member"),
    (1073, 1074, "dom_interface_api", "interface members"),
    (1075, 1075, "dom_vm_host", "AbortSignal abort hook"),
    (1076, 1076, "dom_event_ctor", "Event constructor init"),
    (1077, 1080, "dom_validity", "ValidityState reflections"),
    (1081, 1081, "dom_net_canvas", "XMLHttpRequest.abort"),
    (1082, 1082, "dom_abort", "AbortController.abort"),
    (1088, 1095, "dom_net_canvas", "XHR open/send/headers/form data"),
    (1096, 1103, "dom_validity", "form validity reflections"),
    (1110, 1111, "dom_web_apis", "style accessors"),
    (1112, 1129, "dom_cssom", "adoptedStyleSheets, CSSStyleSheet and MediaList"),
    (1130, 1140, "wasm_api", "WebAssembly API"),
]);

/// Owner of a host-routed native id.
pub fn route_owner(id: u16) -> Option<&'static str> {
    NATIVE_IDS.owner(id)
}
