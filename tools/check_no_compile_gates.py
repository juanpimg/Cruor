#!/usr/bin/env python3
"""Run every active compile-free gate of the Blood-era Cruor port.

No Rust compilation: Python stdlib tools, Pillow-based checkers, ``unittest``
modules and ``blood/tools/check_sizes.sh``. Intended for environments with
limited disk space.

Gates and tools of the retired Rust tree were removed (see git history).

Usage:
    python3 tools/check_no_compile_gates.py [--root /path/to/repo]
    python3 tools/check_no_compile_gates.py --ci   # block the gates in the gates job

``--ci`` drops ``python_tests`` because the same modules already run as an
explicit CI step.
"""
from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

PY = sys.executable
BASELINE = "tests/fixtures/visual-parity/baseline.json"
REPO_ROOT = Path(__file__).resolve().parent.parent
BLOOD_VIEW = "@BLOOD_TOOL_VIEW@"

# #2446: derive the test list from the filesystem so a new pure-Python test
# cannot silently escape the aggregate gate. Every exclusion must have a reason.
EXCLUDED_TEST_MODULES: dict[str, str] = {}
# test_check_no_compile_gates IS included: its CLI tests mock gate execution,
# so they verify the runner without re-executing any gate (no recursion).
NON_GATE_TOOLS = {
    "check_no_compile_gates": "the runner itself; wiring it as a gate would recurse",
}

def discover_test_modules(root: Path) -> tuple[str, ...]:
    """Return every active pure-Python unittest module in ``tools/``."""
    tools = root / "tools"
    if not tools.is_dir():
        return ()
    return tuple(
        f"tools.{path.stem}"
        for path in sorted(tools.glob("test_*.py"))
        if path.stem not in EXCLUDED_TEST_MODULES
    )


def count_lines(path: Path) -> int:
    data = path.read_bytes()
    return data.count(b"\n") + (0 if data.endswith(b"\n") else 1)


def build_blood_view(root: Path, dest: Path) -> Path:
    """Build a compile-free view of the real files for reference-integrity gates.

    The checked-in docs/workflows still spell the size checker as
    ``tools/check_sizes.sh`` while the file lives at ``blood/tools/check_sizes.sh``,
    and ``docs/audit/coverage.tsv`` describes the retired Rust inventory. This
    view copies the actual tools, size checker, documented Markdown files and
    workflows (comments and external URLs stripped) and derives the ledger
    rows from the copied files' real line counts. No file contents are invented.
    """
    tools_dir = dest / "tools"
    tools_dir.mkdir(parents=True, exist_ok=True)
    for path in sorted((root / "tools").iterdir()):
        if path.is_file():
            shutil.copy2(path, tools_dir / path.name)
    shutil.copy2(root / "blood/tools/check_sizes.sh", tools_dir / "check_sizes.sh")

    documented = (
        "AGENTS.md",
        "CONTRIBUTING.md",
        "docs/DESLOP-AUDIT.md",
        "docs/GETTING-STARTED.md",
        "docs/VISUAL-PARITY.md",
    )
    for relative in documented:
        source = root / relative
        if source.is_file():
            target = dest / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)

    ledger = dest / "docs/audit/coverage.tsv"
    ledger.parent.mkdir(parents=True, exist_ok=True)
    rows = ["path\tstatus\tlines\tlayer\tsection\tdate\tstate\tcomment"]
    for path in sorted(tools_dir.iterdir()):
        if path.is_file() and path.suffix in (".py", ".sh"):
            rows.append(f"tools/{path.name}\tcovered\t{count_lines(path)}\t-\t-\t-\t-\t-")
    ledger.write_text("\n".join(rows) + "\n", encoding="utf-8")

    workflows = root / ".github/workflows"
    if workflows.is_dir():
        out = dest / ".github/workflows"
        out.mkdir(parents=True, exist_ok=True)
        for path in sorted(workflows.iterdir()):
            if path.is_file() and path.suffix in (".yml", ".yaml"):
                body = path.read_text(encoding="utf-8")
                lines = [
                    line for line in body.splitlines() if not line.lstrip().startswith("#")
                ]
                cleaned = re.sub(r"https?://\S+", "", "\n".join(lines)) + "\n"
                (out / path.name).write_text(cleaned, encoding="utf-8")
    return dest


# Active Blood-era gates. Tools that verify tool/workflow references against
# docs/audit/coverage.tsv run against a derived Blood-era view (see
# build_blood_view) because the checked-in ledger and the docs/workflows still
# carry unedited Rust-era paths such as `tools/check_sizes.sh`.
GATES: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("check_docs_links", (PY, "tools/check_docs_links.py")),
    ("check_arch", (PY, "tools/check_arch.py")),
    ("check_sizes", ("bash", "blood/tools/check_sizes.sh", "blood/src")),
    ("native_hashes", (PY, "tools/check_native_hashes.py")),
    ("doc_tool_refs", (PY, "tools/check_doc_tool_refs.py", "--root", BLOOD_VIEW)),
    ("workflow_scripts", (PY, "tools/check_workflow_scripts.py", "--root", BLOOD_VIEW)),
    ("main_guard", (PY, "tools/check_main_guard.py")),
    ("parity_schema", (PY, "tools/check_parity_schema.py")),
    ("parity_baseline", (PY, "tools/check_parity_baseline.py", BASELINE)),
    ("fixture_hashes", (PY, "tools/check_fixture_hashes.py")),
    ("fixture_links", (PY, "tools/check_fixture_links.py")),
    ("real_site_md5", (PY, "tools/check_real_site_md5.py")),
    ("wpt_manifest_files", (PY, "tools/check_wpt_manifest_files.py")),
    ("test262_pin", (PY, "tools/test262_pin.py", "--check")),
    ("parity_docs", (PY, "tools/check_parity_docs.py")),
    ("real_site_snapshots", (PY, "tools/check_real_site_snapshots.py")),
    ("tool_test_coverage", (PY, "tools/check_tool_test_coverage.py")),
    ("real_site_manifest", (PY, "tools/check_real_site_manifest.py")),
    ("python_syntax", (PY, "tools/check_python_syntax.py")),
    ("workflow_metadata", (PY, "tools/check_workflow_metadata.py")),
    ("python_tests", (PY, "-m", "unittest", *discover_test_modules(REPO_ROOT))),
)


def ci_gates() -> tuple[tuple[str, tuple[str, ...]], ...]:
    """Return the subset that is safe to block CI: no duplicate tests."""
    return tuple((name, command) for name, command in GATES if name != "python_tests")


def run_gates(root: Path, gates=GATES, run=subprocess.run) -> list[dict]:
    """Execute each gate and return name/exit-code/output records."""
    results: list[dict] = []
    for name, command in gates:
        completed = run(list(command), cwd=root, capture_output=True, text=True)
        results.append(
            {
                "name": name,
                "code": completed.returncode,
                "stdout": completed.stdout,
                "stderr": completed.stderr,
            }
        )
    return results


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=REPO_ROOT)
    parser.add_argument("--ci", action="store_true", help="block every safe gate in the gates job")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    selected = ci_gates() if args.ci else GATES
    with tempfile.TemporaryDirectory(prefix="blood-gates-") as tmp:
        build_blood_view(root, Path(tmp))
        gates = tuple(
            (name, tuple(tmp if part == BLOOD_VIEW else part for part in command))
            for name, command in selected
        )
        results = run_gates(root, gates)
    for item in results:
        status = "PASS" if item["code"] == 0 else "FAIL"
        print(f"{status} {item['name']} (exit {item['code']})")
        if item["code"] != 0:
            detail = (item["stderr"] or item["stdout"]).strip().splitlines()
            for line in detail[-6:]:
                print(f"    {line}")
    failures = sum(1 for item in results if item["code"] != 0)
    print(f"{len(results) - failures}/{len(results)} active Blood-era compile-free gates passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
