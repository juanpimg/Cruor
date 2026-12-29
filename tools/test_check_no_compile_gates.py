#!/usr/bin/env python3
"""Unit tests for the Blood-era tools/check_no_compile_gates.py runner.

All gate executions are mocked: this module is itself discovered as a
compile-free gate test, so calling the real runner from here would recurse.
"""
from __future__ import annotations

import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

MODULE_PATH = Path(__file__).with_name("check_no_compile_gates.py")
_spec = importlib.util.spec_from_file_location("check_no_compile_gates", MODULE_PATH)
runner = importlib.util.module_from_spec(_spec)
sys.modules["check_no_compile_gates"] = runner
_spec.loader.exec_module(runner)
REAL_RUN_GATES = runner.run_gates

ACTIVE_GATES = {
    "check_docs_links", "check_arch", "check_sizes", "native_hashes", "doc_tool_refs",
    "workflow_scripts", "main_guard", "parity_schema", "parity_baseline",
    "parity_docs", "parity_inventory", "parity_ledger", "real_site_snapshots",
    "tool_test_coverage", "real_site_manifest", "status_json", "work_packages",
    "depth_inventory", "python_syntax", "progress_consistency",
    "wp_board", "wpt_artifacts", "real_site_report", "conformance_freshness",
    "status_badges", "doc_images", "coverage_json", "real_site_html",
    "workflow_metadata", "coverage_svg", "progress_svg",
    "conformance_badges", "coverage_html_areas", "test262_artifacts",
    "milestone_index", "wp_schema_docs", "wp_generators", "wpt_report_md",
    "real_site_md5", "wp_generator_functions", "fixture_hashes",
    "milestone", "production_allowlists", "python_tests", "caps_boundary",
}


def ok_run(command, **kwargs):
    """Fake subprocess.run that records nothing and always succeeds."""
    return SimpleNamespace(returncode=0, stdout="ok\n", stderr="")


class GateDefinitionTests(unittest.TestCase):
    def test_no_gate_invokes_cargo(self) -> None:
        for name, command in runner.GATES:
            self.assertNotIn("cargo", command, f"{name} must not compile")

    def test_active_gate_count_and_names(self) -> None:
        self.assertEqual(len(runner.GATES), 45)
        self.assertEqual({name for name, _ in runner.GATES}, ACTIVE_GATES)

    def test_historical_gates_are_documented_and_disjoint(self) -> None:
        self.assertEqual(len(runner.HISTORICAL_GATES), 16)
        for name, reason in runner.HISTORICAL_GATES.items():
            self.assertTrue(reason.strip(), f"{name} needs an exclusion reason")
        self.assertTrue(set(runner.HISTORICAL_GATES).isdisjoint(ACTIVE_GATES))

    def test_ci_gates_drops_only_duplicate_python_tests(self) -> None:
        ci = dict(runner.ci_gates())
        self.assertEqual(len(ci), 44)
        self.assertNotIn("python_tests", ci)
        self.assertEqual(set(ci), ACTIVE_GATES - {"python_tests"})
        for name in ("check_docs_links", "check_arch", "check_sizes", "native_hashes", "workflow_scripts"):
            self.assertIn(name, ci)
        for name, command in ci.items():
            self.assertNotIn("cargo", command, f"{name} must not compile")

    def test_self_test_module_is_discovered(self) -> None:
        self.assertNotIn("test_check_no_compile_gates", runner.EXCLUDED_TEST_MODULES)
        self.assertIn("tools.test_check_no_compile_gates", runner.discover_test_modules(runner.REPO_ROOT))

    def test_discovery_excludes_only_documented_modules(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "tools").mkdir()
            for name in (
                "test_alpha.py",
                "test_beta.py",
                "test_check_no_compile_gates.py",
                "test_inspector.py",
                "test_check_arch.py",
                "not_a_test.py",
            ):
                (root / "tools" / name).write_text("# stub\n", encoding="utf-8")
            self.assertEqual(
                runner.discover_test_modules(root),
                ("tools.test_alpha", "tools.test_beta", "tools.test_check_arch", "tools.test_check_no_compile_gates"),
            )

    def test_every_check_tool_is_represented_in_a_gate(self) -> None:
        root = runner.REPO_ROOT
        script_names = {path.stem for path in (root / "tools").glob("check_*.py")}
        script_args = {
            Path(arg).stem
            for _, command in runner.GATES
            for arg in command
            if arg.startswith("tools/") and arg.endswith(".py")
        }
        test_args = {
            arg
            for _, command in runner.GATES
            for arg in command
            if arg.startswith("tools.test_")
        }
        for name in sorted(script_names):
            with self.subTest(check=name):
                self.assertTrue(
                    name in script_args
                    or f"tools.test_{name}" in test_args
                    or name in runner.HISTORICAL_GATES
                    or name.removeprefix("check_") in runner.HISTORICAL_GATES
                    or name in runner.NON_GATE_TOOLS,
                    f"{name} has no compile-free gate and no documented exclusion",
                )

    def test_baseline_is_used_as_a_matching_report(self) -> None:
        gate = dict(runner.GATES)["parity_baseline"]
        self.assertEqual(gate[-1], runner.BASELINE)


class RunGatesTests(unittest.TestCase):
    def test_collects_exit_codes_and_output(self) -> None:
        calls: list[list[str]] = []

        def fake(command, **kwargs):
            calls.append(command)
            return SimpleNamespace(
                returncode=0 if len(calls) == 1 else 1, stdout="ok\n", stderr=""
            )

        gates = (("first", ("python", "a.py")), ("second", ("python", "b.py")))
        results = runner.run_gates(Path("/repo"), gates, fake)
        self.assertEqual([item["code"] for item in results], [0, 1])
        self.assertEqual([item["name"] for item in results], ["first", "second"])
        self.assertEqual(results[0]["stdout"], "ok\n")
        self.assertEqual(calls[0], ["python", "a.py"])


class CliTests(unittest.TestCase):
    def test_main_reports_active_blood_era_summary(self) -> None:
        seen: list[tuple[tuple[str, tuple[str, ...]], ...]] = []

        def fake_run_gates(root, gates, run=None):
            seen.append(gates)
            return REAL_RUN_GATES(root, gates, ok_run)

        with (
            mock.patch.object(runner, "build_blood_view"),
            mock.patch.object(runner, "run_gates", side_effect=fake_run_gates),
            mock.patch("sys.stdout", new_callable=io.StringIO) as out,
        ):
            self.assertEqual(runner.main([]), 0)
        text = out.getvalue()
        self.assertEqual(len(seen[0]), 45)
        self.assertIn("45/45 active Blood-era compile-free gates passed", text)
        self.assertIn("16 historical Rust-era gates excluded (HISTORICAL_GATES)", text)
        self.assertNotIn("FAIL", text)

    def test_ci_mode_runs_subset_without_duplicate_tests(self) -> None:
        seen: list[tuple[tuple[str, tuple[str, ...]], ...]] = []

        def fake_run_gates(root, gates, run=None):
            seen.append(gates)
            return REAL_RUN_GATES(root, gates, ok_run)

        with (
            mock.patch.object(runner, "build_blood_view"),
            mock.patch.object(runner, "run_gates", side_effect=fake_run_gates),
            mock.patch("sys.stdout", new_callable=io.StringIO) as out,
        ):
            self.assertEqual(runner.main(["--ci"]), 0)
        self.assertEqual(len(seen[0]), 44)
        self.assertNotIn("python_tests", dict(seen[0]))
        self.assertIn("44/44 active Blood-era compile-free gates passed", out.getvalue())

    def test_failing_gate_returns_nonzero(self) -> None:
        def fail_first(root, gates, run=None):
            results = REAL_RUN_GATES(root, gates, ok_run)
            results[0]["code"] = 1
            results[0]["stderr"] = "broken link\n"
            return results

        with (
            mock.patch.object(runner, "build_blood_view"),
            mock.patch.object(runner, "run_gates", side_effect=fail_first),
            mock.patch("sys.stdout", new_callable=io.StringIO) as out,
        ):
            self.assertEqual(runner.main([]), 1)
        self.assertIn("FAIL check_docs_links (exit 1)", out.getvalue())
        self.assertIn("44/45 active Blood-era compile-free gates passed", out.getvalue())

    def test_runner_has_no_cargo_in_its_own_source(self) -> None:
        source = MODULE_PATH.read_text(encoding="utf-8")
        self.assertNotIn('"cargo"', source)


if __name__ == "__main__":
    unittest.main()
