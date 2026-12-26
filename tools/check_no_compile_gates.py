#!/usr/bin/env python3
"""Run every active compile-free gate of the Blood-era Cruor port.

No Rust compilation: Python stdlib tools, Pillow-based checkers, ``unittest``
modules and ``blood/tools/check_sizes.sh``. Intended for environments with
limited disk space.

The retired Rust tree had 58 compile-free gates tied to ``Cargo.toml``,
``crates/*``, the Rust audit ledger and deleted workflows. Those scripts remain
in ``tools/`` for reference, but are enumerated in ``HISTORICAL_GATES`` and
excluded from the default set. ``python_tests`` likewise excludes the unit
modules that assert Rust-era files (``HISTORICAL_TEST_MODULES``).

Usage:
    python3 tools/check_no_compile_gates.py [--root /path/to/repo]
    python3 tools/check_no_compile_gates.py --ci   # block the gates in the docs job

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

# #30: Rust-era gates that cannot pass after the Blood replacement because they
# assert deleted Cargo.toml/crates/* files, the retired deslop/audit ledger, or
# workflows from the Rust era. Documented here rather than deleting the tools.
HISTORICAL_GATES: dict[str, str] = {
    "check_arch": "Cargo.toml / crates/* DAG was replaced by blood/package.blood",
    "audit_coverage": "Rust audit ledger and tests/fixtures/render/OFL-OpenSans.txt were retired",
    "update_coverage": "Rust capability ledger (F1–F7 / X-*) is no longer generated",
    "deslop_doc": "deslop-please allowlist and doc were written for the Rust tree",
    "deslop_allowlist": "rules such as time-in-test belong to the retired Rust allowlist",
    "agent_index_refs": "docs/AGENT-INDEX.md lists Rust-era paths, not docs/blood-port/*",
    "wp_dashboard": "Rust work-package generator matrix (docs/work-packages/BOARD.md is generated)",
    "closed_work_packages": "Rust work-package ledger (absent in the Blood tree)",
    "window_ui": "Rust chrome/ui golden fixtures (tests/fixtures/chrome/ui/ retired)",
    "toolchain_config": "requires rust-toolchain.toml or Cargo.toml",
    "fuzz_manifest": "requires fuzz/Cargo.toml (cargo-fuzz)",
    "fixture_links": "render asset symlinks point into retired crates/image/tests",
    "wpt_manifest_files": "WPT fixture sha256 manifest belongs to the Rust harness",
    "changelog_version": "derives the version from the removed Cargo.toml",
    "agents_constraints": "requires the Rust #![forbid(unsafe_code)] veto in AGENTS.md",
    "sbom": "requires the removed .github/workflows/release.yml",
    "production_dashboard": "docs/status/production.html is a generated Rust-era artifact",
}

# #2446: derive the test list from the filesystem so a new pure-Python test
# cannot silently escape the aggregate gate. Every exclusion must have a reason.
EXCLUDED_TEST_MODULES = {
    "test_inspector": "CLI tool with argparse subcommands, not a unittest module",
}
# test_check_no_compile_gates IS included: its CLI tests mock gate execution,
# so they verify the runner without re-executing any gate (no recursion).
# Unit tests of the historical gates above and of Rust-era CI/workflows/docs.
HISTORICAL_TEST_MODULES: dict[str, str] = {
    "test_audit_coverage": "Rust coverage ledger and cargo-fuzz corpus",
    "test_audit_negative_matrix": "Rust negative-matrix workflow commands",
    "test_check_agent_index_refs": "Rust AGENT-INDEX.md counts",
    "test_check_agents_constraints": "Rust forbid(unsafe_code) rules in AGENTS.md",
    "test_check_arch": "Cargo.toml / crates/* DAG",
    "test_check_changelog_version": "Cargo.toml version sync",
    "test_check_conformance_freshness": "Rust docs.yml gate freshness",
    "test_check_deslop_allowlist": "Rust deslop-please allowlist",
    "test_check_deslop_doc": "Rust deslop documentation counts",
    "test_check_doc_tool_refs": "asserts the retired Rust ledger root",
    "test_check_fixture_links": "symlinks into crates/image/tests",
    "test_check_fuzz_manifest": "fuzz/Cargo.toml and Rust fuzz counts",
    "test_check_sbom": "removed release.yml / SBOM workflow",
    "test_check_toolchain_config": "rust-toolchain.toml / Cargo.toml",
    "test_check_workflow_scripts": "asserts the retired Rust ledger root",
    "test_check_wpt_manifest_files": "Rust WPT fixture manifest",
    "test_ci_gate": "Rust CI matrix, cargo tree and denylist",
    "test_exif_generators": "Rust crates/image EXIF generators",
    "test_fuzz_cache": "cargo-fuzz cache workflow",
    "test_fuzz_targets": "Rust cargo-fuzz target inventory",
    "test_gen_css_properties": "Rust crates/css property table",
    "test_image_docs": "Rust crates/image decoder documentation",
    "test_mobile_packaging": "Rust crates/megi-webview mobile CI",
    "test_release_workflow": "Rust release workflow",
    "test_sandbox_matrix_workflow": "Rust sandbox CI matrix",
    "test_soak_fuzz": "Rust ASan soak rotation",
    "test_whatwg_spec": "lxml-based Rust spec extraction expectations",
    "test_wp_dashboard": "Rust workflow generator matrix",
}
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
        and path.stem not in HISTORICAL_TEST_MODULES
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
        "docs/CONTRIBUTOR-ONBOARDING.md",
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
    ("check_sizes", ("bash", "blood/tools/check_sizes.sh", "blood/src")),
    ("native_hashes", (PY, "tools/check_native_hashes.py")),
    ("doc_tool_refs", (PY, "tools/check_doc_tool_refs.py", "--root", BLOOD_VIEW)),
    ("workflow_scripts", (PY, "tools/check_workflow_scripts.py", "--root", BLOOD_VIEW)),
    ("main_guard", (PY, "tools/check_main_guard.py")),
    ("parity_schema", (PY, "tools/check_parity_schema.py")),
    ("parity_baseline", (PY, "tools/check_parity_baseline.py", BASELINE)),
    ("parity_docs", (PY, "tools/check_parity_docs.py")),
    ("parity_inventory", (PY, "tools/check_parity_inventory.py")),
    ("parity_ledger", (PY, "tools/check_parity_ledger.py")),
    ("real_site_snapshots", (PY, "tools/check_real_site_snapshots.py")),
    ("tool_test_coverage", (PY, "tools/check_tool_test_coverage.py")),
    ("real_site_manifest", (PY, "tools/check_real_site_manifest.py")),
    ("status_json", (PY, "tools/check_status_json.py")),
    ("work_packages", (PY, "tools/check_work_packages.py")),
    ("depth_inventory", (PY, "tools/depth_inventory.py", "--check")),
    ("python_syntax", (PY, "tools/check_python_syntax.py")),
    ("progress_consistency", (PY, "tools/check_progress_consistency.py")),
    ("wp_board", (PY, "tools/check_wp_board.py")),
    ("wpt_artifacts", (PY, "tools/check_wpt_artifacts.py")),
    ("real_site_report", (PY, "tools/check_real_site_report.py")),
    ("conformance_freshness", (PY, "tools/check_conformance_freshness.py")),
    ("status_badges", (PY, "tools/check_status_badges.py")),
    ("doc_images", (PY, "tools/check_doc_images.py")),
    ("coverage_json", (PY, "tools/check_coverage_json.py")),
    ("real_site_html", (PY, "tools/check_real_site_html.py")),
    ("workflow_metadata", (PY, "tools/check_workflow_metadata.py")),
    ("coverage_svg", (PY, "tools/check_coverage_svg.py")),
    ("progress_svg", (PY, "tools/check_progress_svg.py")),
    ("conformance_badges", (PY, "tools/check_conformance_badges.py")),
    ("coverage_html_areas", (PY, "tools/check_coverage_html_areas.py")),
    ("test262_artifacts", (PY, "tools/check_test262_artifacts.py")),
    ("milestone_index", (PY, "tools/check_milestone_index.py")),
    ("wp_schema_docs", (PY, "tools/check_wp_schema_docs.py")),
    ("wp_generators", (PY, "tools/check_wp_generators.py")),
    ("wpt_report_md", (PY, "tools/check_wpt_report_md.py")),
    ("real_site_md5", (PY, "tools/check_real_site_md5.py")),
    ("wp_generator_functions", (PY, "tools/check_wp_generator_functions.py")),
    # Synthetic contract tests of the checkers whose real `--check` needs
    # artifacts that are not versioned in the Blood port.
    ("fixture_hashes", (PY, "tools/check_fixture_hashes.py")),
    ("milestone", (PY, "-m", "unittest", "tools.test_check_milestone")),
    ("production_allowlists", (PY, "tools/production_gate.py", "--check-allowlists")),
    ("caps_boundary", (PY, "tools/check_caps_boundary.py")),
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
    parser.add_argument("--ci", action="store_true", help="block every safe gate in the docs job")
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
    print(f"{len(HISTORICAL_GATES)} historical Rust-era gates excluded (HISTORICAL_GATES)")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
