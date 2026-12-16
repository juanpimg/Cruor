//! Runtime feature preferences for the JavaScript engine.
//!
//! Servo keeps startup configuration in two layers: `opts` (immutable once the
//! browser starts) and `prefs` (mutable at runtime, addressable by name), and it
//! publishes the experimental features in a public table
//! (`design-documentation/experimental-features.html`). Megi mirrors the runtime
//! half here: [`Prefs`] is the name → flag map carried by
//! `megi_render::RenderOptions`, and [`EXPERIMENTAL_FEATURES`] is the public
//! table switched on by `--enable-experimental-web-platform-features`.
//!
//! // Servo Book: config/prefs

use std::collections::HashMap;

/// Experimental web-platform features as `(feature, tracking issue)` pairs.
///
/// This is Megi's counterpart of Servo's experimental-features table. Every
/// entry is **off by default** (the [`Default`] impl reads `false` for all of
/// them), so enabling the flag can never change the conformance gate or the
/// published numbers (AGENTS.md §0, spec §2).
///
/// The second element is the GitHub tracking issue. When the work is owned by
/// an accepted ADR instead of a filed issue, the entry names that document;
/// `"unassigned"` marks a pref reserved for a feature that has no issue yet.
pub const EXPERIMENTAL_FEATURES: &[(&str, &str)] = &[
    // Implemented behind an opt-in execution profile / device adapter (M10).
    ("webgpu", "docs/adr/2026-11-24-webgpu-xr.md"),
    ("webxr", "docs/adr/2026-11-24-webgpu-xr.md"),
    // Reserved prefs: the APIs are not implemented yet, so they stay off.
    ("webtransport", "unassigned"),
    ("file-system-access", "unassigned"),
];

/// Runtime feature preferences: a feature name → enabled map.
///
/// Absent keys read as `false`, so an empty map (the derived [`Default`])
/// disables everything and [`Prefs::get`] never fails for an unknown name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    enabled: HashMap<String, bool>,
}

impl Prefs {
    /// Whether `key` is enabled; unknown keys are `false`.
    #[must_use]
    pub fn get(&self, key: &str) -> bool {
        self.enabled.get(key).copied().unwrap_or(false)
    }

    /// Enables or disables `key`.
    ///
    /// Disabling removes the entry: absence already means `false`, so the map
    /// only ever holds enabled prefs.
    pub fn set(&mut self, key: &str, value: bool) {
        if value {
            self.enabled.insert(key.to_owned(), true);
        } else {
            self.enabled.remove(key);
        }
    }

    /// Enables every feature listed in [`EXPERIMENTAL_FEATURES`].
    ///
    /// This is what `--enable-experimental-web-platform-features` does.
    pub fn enable_experimental_all(&mut self) {
        for &(feature, _tracking) in EXPERIMENTAL_FEATURES {
            self.set(feature, true);
        }
    }
}
