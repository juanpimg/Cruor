//! The subtest record shared by the WPT runner and the test session.

/// One `test()` outcome from a vendored fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WptResult {
    /// Fixture path relative to `tests/wpt/`.
    pub fixture: String,
    /// Subtest name as declared by the fixture.
    pub name: String,
    /// `PASS`, `FAIL`, `TIMEOUT`, `NOTRUN` or `harness_error`.
    pub status: String,
    /// Assertion message (empty on PASS).
    pub message: String,
}

impl WptResult {
    /// Unambiguous name used by the harness output and the generated report.
    pub fn display_name(&self) -> String {
        format!("{}::{}", self.fixture, self.name)
    }
}
