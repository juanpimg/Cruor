#!/usr/bin/env python3
"""Tests for tools/measure_h5.py (pure helpers and CLI)."""
from __future__ import annotations

import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

import measure_h5


class TestMeasureH5Helpers(unittest.TestCase):
    def test_aggregate_empty(self):
        self.assertIsNone(measure_h5.aggregate([]))

    def test_aggregate_values(self):
        entries = [
            {"parity": 99.29, "changed_pct": 0.71, "mean_abs_diff": 0.48},
            {"parity": 87.53, "changed_pct": 12.47, "mean_abs_diff": 12.41},
        ]
        result = measure_h5.aggregate(entries)
        self.assertEqual(result["count"], 2)
        self.assertEqual(result["mean_parity"], 93.41)
        self.assertEqual(result["mean_changed_pct"], 6.59)
        self.assertEqual(result["mean_abs_diff"], 6.445)

    def test_resolve_binary_prefers_existing_candidate(self):
        temp = ROOT / "blood" / "cruor"
        self.assertEqual(measure_h5.resolve_binary(None), temp)

    def test_resolve_binary_absolute_missing_stays(self):
        path = Path("/no/such/binary")
        self.assertEqual(measure_h5.resolve_binary(str(path)), path)

    def test_resolve_chrome_fallback_string(self):
        self.assertEqual(measure_h5.resolve_chrome("definitely-not-chrome"), "definitely-not-chrome")

    def test_availability_errors_binary(self):
        errors = measure_h5.availability_errors(
            Path("/no/such/binary"), "google-chrome-stable", []
        )
        self.assertTrue(any("Cruor binary not found" in e for e in errors))

    def test_curated_counts(self):
        self.assertEqual(len(measure_h5.FIXTURES), 8)
        self.assertEqual(len(measure_h5.SITES), 3)
        self.assertEqual(len(measure_h5.EXTENDED_SITES), 20)


class TestMeasureH5CLI(unittest.TestCase):
    def test_help(self):
        result = subprocess.run(
            [sys.executable, str(ROOT / "tools" / "measure_h5.py"), "--help"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0)
        self.assertIn("measure_h5", result.stdout + result.stderr)

    def test_missing_binary_fails(self):
        result = subprocess.run(
            [
                sys.executable,
                str(ROOT / "tools" / "measure_h5.py"),
                "--bin",
                "/no/such/cruor",
                "--fixtures-only",
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)


if __name__ == "__main__":
    unittest.main()
