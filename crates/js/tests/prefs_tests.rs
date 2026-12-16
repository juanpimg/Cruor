//! Experimental feature preferences (`Prefs`).
//!
//! Written for the servo-pattern transfer work package; not executed there.
//! PENDING_VERIFY: cargo test -p megi-js --test prefs_tests

use std::collections::HashSet;

use megi_js::{EXPERIMENTAL_FEATURES, Prefs};

#[test]
fn default_disables_every_experimental_feature() {
    let prefs = Prefs::default();
    for &(feature, tracking) in EXPERIMENTAL_FEATURES {
        assert!(
            !prefs.get(feature),
            "`{feature}` ({tracking}) must be off by default"
        );
    }
}

#[test]
fn enable_experimental_all_turns_every_feature_on() {
    let mut prefs = Prefs::default();
    prefs.enable_experimental_all();
    for &(feature, tracking) in EXPERIMENTAL_FEATURES {
        assert!(
            prefs.get(feature),
            "`{feature}` ({tracking}) must be enabled by the flag"
        );
    }
    assert!(
        !prefs.get("megi.not-a-feature"),
        "the flag only enables features listed in EXPERIMENTAL_FEATURES"
    );
}

#[test]
fn unknown_feature_reads_false() {
    let prefs = Prefs::default();
    assert!(!prefs.get("megi.not-a-feature"));
    let mut prefs = Prefs::default();
    prefs.set("megi.not-a-feature", false);
    assert!(!prefs.get("megi.not-a-feature"));
}

#[test]
fn set_round_trips_without_touching_other_features() {
    let mut prefs = Prefs::default();
    prefs.set("webgpu", true);
    assert!(prefs.get("webgpu"));
    assert!(!prefs.get("webxr"), "only the named pref changes");
    prefs.set("webgpu", false);
    assert!(!prefs.get("webgpu"), "set(false) disables again");
}

#[test]
fn experimental_feature_names_are_unique() {
    let mut seen = HashSet::new();
    for &(feature, _tracking) in EXPERIMENTAL_FEATURES {
        assert!(
            seen.insert(feature),
            "duplicate experimental feature `{feature}`"
        );
    }
}
