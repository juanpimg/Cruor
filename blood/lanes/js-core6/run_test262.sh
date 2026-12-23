#!/usr/bin/env bash
# Run the test262 conformance subset as a Blood test.
#
#   ./run_test262.sh            # full lane test suite, showing the report
#   BLOOD_DB=... ./run_test262.sh
#
# The runner itself lives in test262_runner_tests.blood: it walks
# tests/test262/tree/test, parses each file's metadata, loads the harness and
# classifies the result. Counts and failures are printed by the test.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.blood/bin:$PATH"
export BLOOD_DB="${BLOOD_DB:-$HOME/.cache/blood/db-js-core6}"
export BLOOD_JOBS="${BLOOD_JOBS:-1}"
exec blood test -k test262 --show-output
