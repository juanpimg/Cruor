#!/usr/bin/env python3
"""Unit tests for tools/gen_css_properties.py (Python only)."""
from __future__ import annotations

import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

MODULE_PATH = Path(__file__).with_name("gen_css_properties.py")
_spec = importlib.util.spec_from_file_location("gen_css_properties", MODULE_PATH)
generator = importlib.util.module_from_spec(_spec)
sys.modules["gen_css_properties"] = generator
_spec.loader.exec_module(generator)


class ValidateTests(unittest.TestCase):
    def test_shipped_tables_validate(self) -> None:
        generator.validate()

    def test_duplicate_js_name_is_rejected(self) -> None:
        entries = [("marginTop", "margin-top"), ("marginTop", "margin-left")]
        with mock.patch.object(generator, "NATIVE_PROPERTIES", entries):
            with self.assertRaises(SystemExit) as raised:
                generator.validate()
        self.assertIn("duplicate js_name: marginTop", str(raised.exception))

    def test_duplicate_native_dashed_name_is_rejected(self) -> None:
        entries = [("marginTop", "margin-top"), ("marginBlockStart", "margin-top")]
        with mock.patch.object(generator, "NATIVE_PROPERTIES", entries):
            with self.assertRaises(SystemExit) as raised:
                generator.validate()
        self.assertIn("duplicate native dashed name: margin-top", str(raised.exception))

    def test_more_than_max_native_accessors_is_rejected(self) -> None:
        entries = [
            (f"prop{index}", f"prop-{index}")
            for index in range(generator.MAX_NATIVE_PROPERTIES + 1)
        ]
        with mock.patch.object(generator, "NATIVE_PROPERTIES", entries):
            with self.assertRaises(SystemExit) as raised:
                generator.validate()
        self.assertIn("exceeds", str(raised.exception))
        self.assertIn(str(generator.MAX_NATIVE_PROPERTIES), str(raised.exception))


class CheckTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.target = Path(self.tmp.name) / "properties.rs"

    def write_target(self, block: str) -> None:
        self.target.write_text(
            "// surrounding code\n" + block + "\n// trailing code\n",
            encoding="utf-8",
        )

    def run_main(self, argv: list[str]) -> tuple[int, str]:
        """Run main() against a temporary copy, never the repository file."""
        output = io.StringIO()
        with (
            mock.patch.object(generator, "TARGET", self.target),
            contextlib.redirect_stdout(output),
        ):
            code = generator.main(argv)
        return code, output.getvalue()

    def test_check_accepts_a_synchronized_table(self) -> None:
        self.write_target(generator.render())
        code, output = self.run_main(["--check"])
        self.assertEqual(code, 0)
        self.assertIn("is up to date", output)

    def test_check_rejects_a_stale_table(self) -> None:
        self.write_target(
            generator.BEGIN_MARKER + "\n// stale\n" + generator.END_MARKER
        )
        code, output = self.run_main(["--check"])
        self.assertEqual(code, 1)
        self.assertIn("is stale", output)

    def test_missing_markers_are_rejected(self) -> None:
        self.target.write_text("// no markers\n", encoding="utf-8")
        with self.assertRaises(SystemExit) as raised:
            self.run_main(["--check"])
        self.assertIn("markers not found", str(raised.exception))

    def test_write_refreshes_a_stale_table(self) -> None:
        self.write_target(
            generator.BEGIN_MARKER + "\n// stale\n" + generator.END_MARKER
        )
        code, _ = self.run_main([])
        self.assertEqual(code, 0)
        code, _ = self.run_main(["--check"])
        self.assertEqual(code, 0)

    def test_repository_table_is_in_sync(self) -> None:
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = generator.main(["--check"])
        self.assertEqual(code, 0, output.getvalue())


if __name__ == "__main__":
    unittest.main()
