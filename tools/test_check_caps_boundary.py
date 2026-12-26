#!/usr/bin/env python3
"""Unit tests for tools/check_caps_boundary.py (Python only)."""
from __future__ import annotations

import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).with_name("check_caps_boundary.py")
_spec = importlib.util.spec_from_file_location("check_caps_boundary", MODULE_PATH)
checker = importlib.util.module_from_spec(_spec)
sys.modules["check_caps_boundary"] = checker
_spec.loader.exec_module(checker)


def make_repo(tmp: Path) -> Path:
    root = Path(tmp)
    (root / "blood").mkdir(exist_ok=True)
    return root


class ValidateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def _pkg(self, name: str, body: str) -> None:
        d = self.root / "blood" / "pkg" / name
        d.mkdir(parents=True, exist_ok=True)
        (d / "package.blood").write_text(body, encoding="utf-8")

    def test_transitional_without_pkg_passes(self) -> None:
        (self.root / "blood").mkdir()
        self.assertEqual(checker.validate(self.root), [])

    def test_pure_package_ok(self) -> None:
        self._pkg("base", 'Package { name: "base" caps: [] }\n')
        self.assertEqual(checker.validate(self.root), [])

    def test_pure_package_with_caps_fails(self) -> None:
        self._pkg("html", 'Package { name: "html" caps: [.Fs] }\n')
        problems = checker.validate(self.root)
        self.assertTrue(any("must declare caps: []" in p for p in problems))

    def test_netio_with_caps_ok(self) -> None:
        self._pkg(
            "netio",
            "Package { name: \"netio\" caps: [.Clock, .Fs, .Net, .Process, "
            ".Env, .Random, .Scheduler] }\n",
        )
        self.assertEqual(checker.validate(self.root), [])

    def test_app_broadcast_allow_ffi_fails(self) -> None:
        self._pkg("app", 'Package { name: "app" caps: [] allow_ffi: true }\n')
        problems = checker.validate(self.root)
        self.assertTrue(
            any("explicit FFI symbol list" in p or "allow_ffi" in p for p in problems)
        )

    def test_workspace_extra_grant_fails(self) -> None:
        self._pkg("base", 'Package { name: "base" caps: [] }\n')
        (self.root / "blood" / "workspace.blood").write_text(
            "Workspace {\n"
            "    members: [\".\"]\n"
            "    grants: [\n"
            "        Grant { via: [\"http\", \"schedule\"], caps: [.Clock] }\n"
            "        Grant { via: [\"http\", \"extra\"], caps: [.Fs] }\n"
            "    ]\n"
            "}\n",
            encoding="utf-8",
        )
        problems = checker.validate(self.root)
        self.assertTrue(any("disallowed grant" in p for p in problems))

    def test_app_explicit_symbols_ok(self) -> None:
        self._pkg(
            "app",
            'Package { name: "app" caps: [] ffi: Ffi { symbols: ["x"] } }\n',
        )
        self.assertEqual(checker.validate(self.root), [])


class CliTests(unittest.TestCase):
    def test_cli_accepts_real_tree(self) -> None:
        result = subprocess.run(
            [sys.executable, str(MODULE_PATH)], capture_output=True, text=True
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_cli_rejects_violating_tree(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "blood" / "pkg" / "base").mkdir(parents=True)
            (root / "blood" / "pkg" / "base" / "package.blood").write_text(
                'Package { name: "base" caps: [.Fs] }\n', encoding="utf-8"
            )
            result = subprocess.run(
                [sys.executable, str(MODULE_PATH), "--root", str(root)],
                capture_output=True,
                text=True,
            )
        self.assertEqual(result.returncode, 1)
        self.assertIn("CAPS BOUNDARY:", result.stderr)


if __name__ == "__main__":
    unittest.main()
