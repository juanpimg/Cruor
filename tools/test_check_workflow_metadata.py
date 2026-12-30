#!/usr/bin/env python3
"""Unit tests for tools/check_workflow_metadata.py (Python only)."""
from __future__ import annotations

import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).with_name("check_workflow_metadata.py")
_spec = importlib.util.spec_from_file_location("check_workflow_metadata", MODULE_PATH)
checker = importlib.util.module_from_spec(_spec)
sys.modules["check_workflow_metadata"] = checker
_spec.loader.exec_module(checker)

VALID = """name: CI
on: [push]
jobs:
  build:
    runs-on: ubuntu-latest
  test:
    runs-on: ubuntu-latest
"""


class CheckFileTests(unittest.TestCase):
    def test_valid_workflow_passes(self) -> None:
        self.assertEqual(checker.check_file(VALID), [])

    def test_missing_name_is_reported(self) -> None:
        self.assertTrue(any("name:" in p for p in checker.check_file(VALID.replace("name: CI\n", ""))))

    def test_missing_on_is_reported(self) -> None:
        self.assertTrue(any("on:" in p for p in checker.check_file(VALID.replace("on: [push]\n", ""))))

    def test_missing_jobs_is_reported(self) -> None:
        self.assertTrue(any("no jobs" in p for p in checker.check_file("name: CI\non: push\n")))

    def test_duplicate_jobs_are_reported(self) -> None:
        self.assertTrue(any("duplicate job ids" in p for p in checker.check_file(VALID + "  build:\n")))

    def test_tab_indentation_is_reported(self) -> None:
        self.assertTrue(any("tab indentation" in p for p in checker.check_file(VALID + "\tstep: x\n")))


class ValidateTests(unittest.TestCase):
    def test_real_workflows_pass(self) -> None:
        root = Path(__file__).resolve().parent.parent
        self.assertEqual(checker.validate(root), [])

    def test_missing_directory_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self.assertTrue(checker.validate(Path(tmp))[0].startswith("missing"))

    def test_empty_directory_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / ".github/workflows").mkdir(parents=True)
            self.assertEqual(checker.validate(Path(tmp)), ["no workflows found"])


class WorkflowPolicyTests(unittest.TestCase):
    def setUp(self) -> None:
        directory = Path(__file__).resolve().parent.parent / ".github/workflows"
        self.workflows = {p.name: p.read_text() for p in directory.glob("*.yml")}

    def test_no_workflow_uses_pull_request_target(self) -> None:
        for name, text in self.workflows.items():
            self.assertNotRegex(text, r"(?m)^\s+pull_request_target:", name)

    def test_ci_keeps_the_required_check_names(self) -> None:
        ci = self.workflows["ci.yml"]
        self.assertRegex(ci, r"(?m)^name: CI$")
        self.assertRegex(ci, r"(?m)^  gates:$")
        self.assertRegex(ci, r"(?m)^  blood:$")

    def test_packages_publish_only_through_the_release_gates(self) -> None:
        self.assertIn("needs: [check, test, build]", self.workflows["release.yml"])
        for name in ("aur.yml", "flatpak.yml"):
            self.assertNotRegex(self.workflows[name], r"(?m)^  (workflow_dispatch|release|push):", name)


    def test_blood_output_is_used_as_a_file(self) -> None:
        # `blood build -o out` writes the binary blood/out, not a directory.
        root = Path(__file__).resolve().parent.parent
        texts = dict(self.workflows)
        for path in [*root.glob("packaging/**/*"), *root.glob("docs/*.md"), root / "tools/install.sh"]:
            if path.is_file():
                texts[str(path.relative_to(root))] = path.read_text(errors="replace")
        for name, text in texts.items():
            self.assertNotRegex(text, r"\bout/cruor\b", name)
        self.assertIn("./out --isolation-probe", self.workflows["ci.yml"])
        self.assertIn('blood/out "${stage}/cruor"', self.workflows["release.yml"])


    def test_ci_runs_on_phase_branches_without_duplicating_next(self) -> None:
        ci = self.workflows["ci.yml"]
        self.assertIn('branches: [main, next, "phase3/**", "phase4/**"]', ci)
        self.assertIn("group: ci-${{ github.event_name }}-${{ github.ref }}", ci)
        self.assertIn("cancel-in-progress: true", ci)
        self.assertEqual(ci.count("github.head_ref == 'next'"), 4)
        self.assertIn("'gates (run by push)' || 'gates'", ci)
        self.assertIn("'blood (run by push)' || 'blood'", ci)

    def test_ci_keeps_logs_and_binary_for_five_days_read_only(self) -> None:
        ci = self.workflows["ci.yml"]
        self.assertRegex(ci, r"(?m)^permissions:\n  contents: read\n\n")
        self.assertNotRegex(ci, r": write\b")
        for log in ("check", "test", "build"):
            self.assertIn(f'2>&1 | tee "$RUNNER_TEMP/ci-logs/{log}.log"', ci)
        self.assertEqual(ci.count("shell: bash # pipefail"), 3)
        self.assertEqual(ci.count("retention-days: 5"), 2)


class CliTests(unittest.TestCase):
    def test_cli_accepts_the_real_workflows(self) -> None:
        result = subprocess.run([sys.executable, str(MODULE_PATH)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("workflow metadata OK", result.stdout)


if __name__ == "__main__":
    unittest.main()
