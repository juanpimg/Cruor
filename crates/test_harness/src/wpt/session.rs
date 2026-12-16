//! Per-test session lifecycle for the WPT component runner.
//!
//! This mirrors Servo's `servodriver` executor: the executor, not the fixture
//! loader, owns the state that must be reset between tests, applies
//! preferences to the browser under test and classifies each result. The
//! in-process backend used today runs fixtures through the existing
//! `megi_js::JsRuntime` path in [`InProcessSession`]; a WebDriver BiDi backend
//! can implement [`TestSession`] later without touching the runner.
//!
//! Reference: <https://book.servo.org/design-documentation/servodriver.html>.

use std::collections::BTreeMap;

use super::result::WptResult;

/// Preference overrides applied to one test session.
///
/// Keys use the dotted form used by browser prefs (`dom.shadow_dom.enabled`);
/// values stay strings until a backend serializes them (WebDriver BiDi sends
/// JSON preference values). [`InProcessSession`] stores them without
/// forwarding yet: this crate has no runtime pref hook in its dependency
/// surface. The future BiDi backend will forward them to the browser.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SessionPrefs {
    entries: BTreeMap<String, String>,
}

impl SessionPrefs {
    /// Empty override set: the engine's defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one preference override, replacing an earlier value for `key`.
    pub fn set(&mut self, key: &str, value: &str) {
        self.entries.insert(key.to_owned(), value.to_owned());
    }

    /// Current value for `key`, if the test overrode it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Number of active overrides.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no override is active.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drop every override; the next test starts from the defaults.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Active overrides in deterministic key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> + '_ {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }
}

/// Classified outcome of one executed WPT test (one fixture).
///
/// Every variant that ran keeps the subtest records the shim produced, so the
/// report still prints them one by one; the variant only says how the fixture
/// finished as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    /// The fixture ran and every recorded subtest passed (or none was recorded).
    Pass(Vec<WptResult>),
    /// The fixture ran but at least one subtest reported FAIL, TIMEOUT or NOTRUN.
    Fail(Vec<WptResult>),
    /// The shim or a support script broke before assertions could complete.
    HarnessError(Vec<WptResult>),
    /// The fixture could not be executed at all (unreadable or invalid).
    NotRun(String),
}

impl TestOutcome {
    /// Classify a completed fixture run from its recorded subtests.
    ///
    /// A run with no recorded subtest counts as a pass, matching the gate: the
    /// denominator only grows from results the shim actually produced.
    pub fn from_results(results: Vec<WptResult>) -> Self {
        if results
            .iter()
            .any(|result| result.status == "harness_error")
        {
            Self::HarnessError(results)
        } else if results.iter().any(|result| result.status != "PASS") {
            Self::Fail(results)
        } else {
            Self::Pass(results)
        }
    }

    /// The fixture never ran; `message` is the reason reported to the gate.
    pub fn not_run(message: impl Into<String>) -> Self {
        Self::NotRun(message.into())
    }

    /// Every recorded subtest, empty when the fixture never ran.
    pub fn results(&self) -> &[WptResult] {
        match self {
            Self::Pass(results) | Self::Fail(results) | Self::HarnessError(results) => {
                results.as_slice()
            }
            Self::NotRun(_) => &[],
        }
    }

    /// Consume the outcome, keeping the recorded subtests.
    pub fn into_results(self) -> Vec<WptResult> {
        match self {
            Self::Pass(results) | Self::Fail(results) | Self::HarnessError(results) => results,
            Self::NotRun(_) => Vec::new(),
        }
    }

    /// Whether the fixture passed (every recorded subtest).
    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Pass(_))
    }
}

/// Lifecycle of one WPT executor, driven test by test.
///
/// Implementations own whatever state must not leak between tests. Object-safe
/// on purpose: a remote backend can be plugged in as `Box<dyn TestSession>`.
pub trait TestSession {
    /// Return to the engine defaults before the next test.
    fn reset(&mut self);

    /// Override one preference for the next test.
    fn set_pref(&mut self, key: &str, value: &str);

    /// Execute one fixture and classify its outcome.
    fn run_test(&mut self, id: &str) -> TestOutcome;
}

/// In-process session: runs fixtures through the existing `JsRuntime` path.
///
/// `executor` receives the fixture id and the active preferences and returns
/// the subtests the shim recorded. Nothing here opens a network connection or
/// a browser; that is the seam a future WebDriver BiDi backend fills.
pub struct InProcessSession<F> {
    prefs: SessionPrefs,
    executor: F,
}

impl<F> InProcessSession<F>
where
    F: FnMut(&str, &SessionPrefs) -> Result<Vec<WptResult>, String>,
{
    /// Build a session around a fixture executor.
    pub fn new(executor: F) -> Self {
        Self {
            prefs: SessionPrefs::new(),
            executor,
        }
    }

    /// Preferences active for the next test.
    pub fn prefs(&self) -> &SessionPrefs {
        &self.prefs
    }
}

impl<F> TestSession for InProcessSession<F>
where
    F: FnMut(&str, &SessionPrefs) -> Result<Vec<WptResult>, String>,
{
    fn reset(&mut self) {
        self.prefs.clear();
    }

    fn set_pref(&mut self, key: &str, value: &str) {
        self.prefs.set(key, value);
    }

    fn run_test(&mut self, id: &str) -> TestOutcome {
        match (self.executor)(id, &self.prefs) {
            Ok(results) => TestOutcome::from_results(results),
            Err(message) => TestOutcome::not_run(message),
        }
    }
}
