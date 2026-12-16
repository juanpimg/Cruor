//! Unit tests for the WPT test session lifecycle.
//!
//! Written with the implementation but not executed in this pass: the user
//! prohibited compiling. The marker stays until the gate runs them.
// PENDING_VERIFY: cargo test -p megi-test-harness --lib wpt::session_tests

use super::runner::WptResult;
use super::session::{InProcessSession, SessionPrefs, TestOutcome, TestSession};

fn subtest(name: &str, status: &str) -> WptResult {
    WptResult {
        fixture: "fixture.html".to_owned(),
        name: name.to_owned(),
        status: status.to_owned(),
        message: String::new(),
    }
}

/// Executor that passes only when the shadow-DOM pref is on.
fn echo_pref(_id: &str, prefs: &SessionPrefs) -> Result<Vec<WptResult>, String> {
    let status = if prefs.get("dom.shadow_dom.enabled") == Some("true") {
        "PASS"
    } else {
        "FAIL"
    };
    Ok(vec![subtest("probe", status)])
}

/// Executor that passes only when no preference leaked into this test.
fn pref_free(_id: &str, prefs: &SessionPrefs) -> Result<Vec<WptResult>, String> {
    let status = if prefs.is_empty() { "PASS" } else { "FAIL" };
    Ok(vec![subtest("probe", status)])
}

/// Executor that cannot run its fixture.
fn broken(_id: &str, _prefs: &SessionPrefs) -> Result<Vec<WptResult>, String> {
    Err("cannot read fixture".to_owned())
}

#[test]
fn set_pref_reaches_the_executor() {
    let mut session = InProcessSession::new(echo_pref);
    session.set_pref("dom.shadow_dom.enabled", "true");
    assert_eq!(session.prefs().get("dom.shadow_dom.enabled"), Some("true"));
    assert!(session.run_test("shadow-dom/a.html").is_pass());
}

#[test]
fn reset_drops_prefs_between_tests() {
    let mut session = InProcessSession::new(pref_free);
    session.set_pref("layout.columns.enabled", "true");
    assert!(matches!(
        session.run_test("first.html"),
        TestOutcome::Fail(_)
    ));
    session.reset();
    assert!(session.prefs().is_empty());
    assert!(matches!(
        session.run_test("second.html"),
        TestOutcome::Pass(_)
    ));
}

#[test]
fn outcomes_classify_harness_errors_apart_from_assertion_failures() {
    assert!(matches!(
        TestOutcome::from_results(vec![subtest("ok", "PASS")]),
        TestOutcome::Pass(_)
    ));
    assert!(matches!(
        TestOutcome::from_results(vec![subtest("bad", "FAIL")]),
        TestOutcome::Fail(_)
    ));
    assert!(matches!(
        TestOutcome::from_results(vec![subtest("slow", "TIMEOUT")]),
        TestOutcome::Fail(_)
    ));
    assert!(matches!(
        TestOutcome::from_results(vec![subtest("broken", "harness_error")]),
        TestOutcome::HarnessError(_)
    ));
    // No recorded subtest keeps the gate's 0/0 behaviour: it is a pass.
    assert!(TestOutcome::from_results(Vec::new()).is_pass());
}

#[test]
fn executor_errors_become_not_run() {
    let mut session = InProcessSession::new(broken);
    match session.run_test("missing.html") {
        TestOutcome::NotRun(message) => assert!(message.contains("cannot read")),
        other => panic!("expected NotRun, got {other:?}"),
    }
}
