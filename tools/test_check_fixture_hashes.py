"""Tests for tools/check_fixture_hashes.py."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tools import check_fixture_hashes as checker


class DuplicateTests(unittest.TestCase):
    def test_duplicate_bytes_fail_and_distinct_bytes_pass(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "a").write_bytes(b"1")
            (root / "b").write_bytes(b"2")
            with mock.patch.object(checker, "ROOT", root), mock.patch.object(checker, "SCAN_DIRS", (root,)):
                self.assertEqual(checker.main(), 0)
                (root / "b").write_bytes(b"1")
                self.assertEqual(checker.main(), 1)


if __name__ == "__main__":
    unittest.main()
