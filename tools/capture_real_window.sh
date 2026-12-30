#!/usr/bin/env bash
# Capture a real Cruor window on a private X server with a throwaway profile
# (tools/isolated_window.py). It never captures or opens anything on the user's
# screen; without Xvfb it fails and claims no image.
#
# Usage: tools/capture_real_window.sh [output.png] [url]
#        CRUOR_BIN=/path/to/cruor tools/capture_real_window.sh
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$REPO_ROOT/target/ui-captures/real-window.png}"
url="${2:-about:blank}"
bin="${CRUOR_BIN:-$REPO_ROOT/blood/out}"
if [[ ! -x "$bin" ]]; then
    echo "capture_real_window: missing binary $bin; no capture was fabricated" >&2
    exit 1
fi
mkdir -p "$(dirname "$out")"
python3 "$REPO_ROOT/tools/isolated_window.py" --screenshot "$out" -- "$bin" --ui "$url"
echo "capture_real_window: wrote $out"
sha256sum "$out"
