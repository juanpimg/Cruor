#!/usr/bin/env python3
"""Unit tests for tools/check_native_hashes.py (#34)."""
from __future__ import annotations

import hashlib
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_native_hashes as checker


class NativeHashesTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="cruor-hash-test-"))
        self.lib = self.tmp / "blood/third_party/ui/lib"
        self.lib.mkdir(parents=True)

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write_pair(self, name: str, data: bytes, digest: str | None = None) -> None:
        (self.lib / name).write_bytes(data)
        digest = digest or hashlib.sha256(data).hexdigest()
        (self.lib / f"{name}.sha256").write_text(f"{digest}  {name}\n", encoding="utf-8")

    def test_valid_manifest_passes(self) -> None:
        self.write_pair("libexample.so", b"native-binary")
        self.assertEqual(checker.main(["--root", str(self.tmp)]), 0)

    def test_no_manifest_fails(self) -> None:
        self.assertEqual(checker.main(["--root", str(self.tmp)]), 1)

    def test_tampered_binary_fails(self) -> None:
        self.write_pair("libexample.so", b"good")
        (self.lib / "libexample.so").write_bytes(b"tampered")
        self.assertEqual(checker.main(["--root", str(self.tmp)]), 1)


if __name__ == "__main__":
    unittest.main()
