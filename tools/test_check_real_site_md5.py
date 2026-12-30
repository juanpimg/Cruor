"""Tests for tools/check_real_site_md5.py."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from tools import check_real_site_md5 as checker


class ValidateTests(unittest.TestCase):
    def test_recorded_snapshot_passes_and_an_edit_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            page = root / checker.SNAPSHOTS / "a.html"
            page.parent.mkdir(parents=True)
            page.write_text("<p>a</p>", encoding="utf-8")
            self.assertEqual(checker.main(["--root", tmp, "--write"]), 0)
            self.assertEqual(checker.validate(root), [])
            page.write_text("<p>b</p>", encoding="utf-8")
            self.assertEqual(checker.validate(root), ["a.html: changed"])

    def test_missing_sums_file_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self.assertTrue(checker.validate(Path(tmp)))


if __name__ == "__main__":
    unittest.main()
