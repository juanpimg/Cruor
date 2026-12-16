//! Task 8 (wave 2): WebXR discovery objects.
//!
//! `navigator.xr` iterates discovery objects instead of probing the host
//! adapter directly. Production registers only the host backend, so no
//! adapter still means "every mode unsupported" (`WebXR Device API` §3.4).
//! The deterministic headless backend is not part of the public surface: it
//! is exercised by the `dom_xr` unit test
//! `headless_discovery_serves_a_deterministic_session_without_an_adapter`.
//!
//! PENDING_VERIFY: cargo test -p megi-js --features js --test xr_discovery_tests

// PENDING_VERIFY: cargo test -p megi-js --features js --test xr_discovery_tests
#![cfg(feature = "js")]

use std::sync::Arc;

use megi_js::runtime::JsRuntime;
use megi_js::{XrDeviceAdapter, XrFrameData, XrPose, XrSessionMode};

/// Deterministic host adapter: serves `inline` only, 60 Hz identity frames.
struct InlineOnlyAdapter;

impl XrDeviceAdapter for InlineOnlyAdapter {
    fn device_name(&self) -> &str {
        "MegiDeterministicInline/1.0"
    }

    fn supports_mode(&self, mode: XrSessionMode) -> bool {
        matches!(mode, XrSessionMode::Inline)
    }

    fn next_frame(&self, mode: XrSessionMode, frame_index: u64) -> Option<XrFrameData> {
        if !self.supports_mode(mode) {
            return None;
        }
        Some(XrFrameData {
            time_ms: 16.0 * (frame_index as f64 + 1.0),
            viewer_pose: XrPose::default(),
            views: Vec::new(),
        })
    }
}

#[test]
fn no_adapter_registers_no_discovery_objects() {
    let mut rt = JsRuntime::new().expect("runtime");
    let _ = rt
        .eval(
            "
            var supported = null;
            var sessionError = '';
            navigator.xr.isSessionSupported('inline').then(function(ok) {
                supported = ok;
            });
            navigator.xr.requestSession('inline').then(function() {
                sessionError = 'unexpected';
            }, function(err) {
                sessionError = err.name;
            });
            ",
            "xr_no_discovery.js",
        )
        .expect("eval xr without discovery");
    let _ = rt.run_microtasks();
    assert_eq!(rt.eval("String(supported)", "read.js").unwrap(), "false");
    assert_eq!(
        rt.eval("sessionError", "read.js").unwrap(),
        "NotSupportedError"
    );
}

#[test]
fn host_adapter_is_discovered_and_serves_the_session() {
    let mut rt = JsRuntime::new().expect("runtime");
    rt.set_xr_device_adapter(Arc::new(InlineOnlyAdapter));
    let _ = rt
        .eval(
            "
            var vr = null;
            var inline = null;
            var mode = '';
            var frameTime = -1;
            navigator.xr.isSessionSupported('immersive-vr').then(function(ok) {
                vr = ok;
            });
            navigator.xr.isSessionSupported('inline').then(function(ok) {
                inline = ok;
            });
            navigator.xr.requestSession('inline').then(function(session) {
                mode = session.mode;
                session.requestAnimationFrame(function(time, frame) {
                    frameTime = time;
                    session.end();
                });
            });
            ",
            "xr_host_discovery.js",
        )
        .expect("eval xr host discovery");
    let _ = rt.run_microtasks();
    assert_eq!(rt.eval("String(vr)", "read.js").unwrap(), "false");
    assert_eq!(rt.eval("String(inline)", "read.js").unwrap(), "true");
    assert_eq!(rt.eval("mode", "read.js").unwrap(), "inline");
    assert_eq!(rt.eval("frameTime", "read.js").unwrap(), "16");
}
