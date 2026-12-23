#!/usr/bin/env bash
# Launch the Rune shell (default Cruor UI).
# For headless screenshots/PDF/WebDriver, use the `cruor-native` CLI instead.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# Forward every argument to the Rune shell. CRUOR_RELEASE=1 builds/uses the
# release profile (slower first build, faster frames afterwards).
if [[ "${CRUOR_RELEASE:-0}" == "1" ]]; then
    exec cargo run --locked --release -q -p cruor-rune -- "$@"
else
    exec cargo run --locked -q -p cruor-rune -- "$@"
fi
