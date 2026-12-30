#!/usr/bin/env python3
"""Tests for the Blood-era architecture linter.

The linter reads the layer DAG and the explicit ``blood/src`` file -> layer
map from ``docs/architecture-deps.toml``, scans production Blood files for
qualified cross-namespace references, and compares them with the DAG. Existing
violations are frozen in ``docs/architecture-baseline.toml``; only new
violations or unclassified production files fail.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

try:
    from tools import check_arch
except ImportError:  # direct invocation: tools/ is sys.path[0], the repo root is not
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    from tools import check_arch

ROOT = Path(__file__).resolve().parent.parent


def write_manifest(root: Path, files: dict[str, str], edges: dict[str, list[str]]) -> None:
    lines = ["[edges]"]
    for layer, deps in edges.items():
        rendered = ", ".join(f'"{dep}"' for dep in deps)
        lines.append(f"{layer} = [{rendered}]")
    lines.append("")
    lines.append("[namespaces]")
    lines.append('core = "cruor_core"')
    lines.append('css = "cruor_css"')
    lines.append('html = "cruor_html"')
    lines.append("")
    lines.append("[files]")
    for name, layer in files.items():
        lines.append(f'"{name}" = "{layer}"')
    (root / "docs").mkdir(parents=True, exist_ok=True)
    (root / "docs" / "architecture-deps.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_baseline(root: Path, edges: dict[str, str] | None = None) -> None:
    lines = ["version = 1", "", "[edges]"]
    for key, note in (edges or {}).items():
        lines.append(f'"{key}" = "{note}"')
    (root / "docs" / "architecture-baseline.toml").write_text(
        "\n".join(lines) + "\n", encoding="utf-8"
    )


def make_root(
    files: dict[str, str],
    sources: dict[str, str],
    edges: dict[str, list[str]] | None = None,
    baseline: dict[str, str] | None = None,
) -> tempfile.TemporaryDirectory:
    td = tempfile.TemporaryDirectory()
    root = Path(td.name)
    write_manifest(
        root,
        files,
        edges
        if edges is not None
        else {"core": [], "css": ["core"], "html": ["core"], "paint": ["core", "css"]},
    )
    write_baseline(root, baseline)
    (root / "blood" / "src").mkdir(parents=True)
    for name, body in sources.items():
        target = root / "blood" / "src" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(body, encoding="utf-8")
    return td


class ManifestTests(unittest.TestCase):
    def test_allowed_edges_come_from_manifest(self) -> None:
        allowed = check_arch.allowed_edges()
        self.assertEqual(check_arch.violations_for_edge("html", "core", allowed), [])
        self.assertTrue(check_arch.violations_for_edge("paint", "render", allowed))

    def test_manifest_maps_worker_framing_before_the_file_exists(self) -> None:
        files = check_arch.file_layers()
        self.assertEqual(files.get("worker_framing.blood"), "worker")
        self.assertIn("worker", check_arch.allowed_edges())

    def test_missing_mapped_file_does_not_fail(self) -> None:
        td = make_root(
            {"ghost.blood": "core", "real.blood": "html"},
            {"real.blood": "namespace cruor_html\n"},
        )
        with td:
            violations, legacy = check_arch.scan(Path(td.name))
        self.assertEqual(violations, [])
        self.assertEqual(legacy, 0)

    def test_real_tree_has_no_new_violations_and_covers_production_files(self) -> None:
        violations, frozen = check_arch.scan(ROOT)
        self.assertEqual(violations, [])
        self.assertGreater(frozen, 0)
        files = check_arch.file_layers(ROOT)
        production = {path.name for path in check_arch.production_files(ROOT)}
        self.assertEqual(sorted(production - set(files)), [])


class DetectionTests(unittest.TestCase):
    def test_new_forbidden_edge_is_reported(self) -> None:
        td = make_root(
            {"page.blood": "html"},
            {"page.blood": "namespace cruor_html\nlet x = cruor_css.token\n"},
        )
        with td:
            violations, legacy = check_arch.scan(Path(td.name))
        self.assertEqual(legacy, 0)
        self.assertTrue(
            any("forbidden edge: html -> css" in item for item in violations),
            violations,
        )

    def test_frozen_violation_is_not_reported_as_new(self) -> None:
        td = make_root(
            {"page.blood": "html"},
            {"page.blood": "namespace cruor_html\nlet x = cruor_css.token\n"},
            baseline={"blood/src/page.blood -> css": "line 2: cruor_css.token"},
        )
        with td:
            violations, legacy = check_arch.scan(Path(td.name))
        self.assertEqual(violations, [])
        self.assertEqual(legacy, 1)

    def test_unclassified_production_file_is_reported(self) -> None:
        td = make_root(
            {"page.blood": "html"},
            {"page.blood": "namespace cruor_html\n", "mystery.blood": "namespace cruor\n"},
        )
        with td:
            violations, _ = check_arch.scan(Path(td.name))
        self.assertTrue(
            any("unclassified production file" in item and "mystery.blood" in item for item in violations),
            violations,
        )

    def test_test_only_files_do_not_need_a_mapping(self) -> None:
        td = make_root(
            {"page.blood": "html"},
            {
                "page.blood": "namespace cruor_html\n",
                "page_tests.blood": "namespace cruor_html\n",
                "tests_page.blood": "namespace cruor_html\n",
                "js_tests_extra.blood": "namespace js\n",
                "html5lib_cases_x_1.blood": "namespace cruor_html\n",
            },
        )
        with td:
            violations, _ = check_arch.scan(Path(td.name))
        self.assertEqual(violations, [])

    def test_files_in_layer_folders_are_scanned(self) -> None:
        td = make_root({}, {"html/page.blood": "namespace cruor_html\n"})
        with td:
            violations, _ = check_arch.scan(Path(td.name))
        self.assertIn("blood/src/html/page.blood: unclassified", " ".join(violations))

    def test_allowed_edge_and_comments_are_ignored(self) -> None:
        td = make_root(
            {"page.blood": "html"},
            {
                "page.blood": (
                    "namespace cruor_html\n"
                    "// cruor_css.token in a comment is not an edge\n"
                    "let x = cruor_core.NodeId\n"
                    "let y = cruor_html.fragment\n"
                )
            },
        )
        with td:
            violations, _ = check_arch.scan(Path(td.name))
        self.assertEqual(violations, [])


class CliTests(unittest.TestCase):
    def test_cli_runs_on_the_real_tree(self) -> None:
        import subprocess

        result = subprocess.run(
            [sys.executable, str(ROOT / "tools" / "check_arch.py")],
            capture_output=True,
            text=True,
            cwd=ROOT,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("check_arch: OK", result.stdout)


if __name__ == "__main__":
    unittest.main()
