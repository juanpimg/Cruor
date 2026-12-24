#!/usr/bin/env python3
"""Verify SHA-256 manifests of vendored native binaries (#34).

Usage: python3 tools/check_native_hashes.py [--root REPO_ROOT]
"""
from __future__ import annotations

import argparse
import hashlib
import re
import sys
from pathlib import Path

SHA256_HEX = re.compile(r"^[0-9a-f]{64}$")


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = p.parse_args(argv)
    lib = args.root / "blood/third_party/ui/lib"
    manifests = sorted(lib.glob("*.so.sha256"))
    if not manifests:
        print("native hashes: ERROR - no .so.sha256 manifest found", file=sys.stderr)
        return 1
    bad = 0
    for manifest in manifests:
        target = lib / manifest.name[: -len(".sha256")]
        try:
            fields = manifest.read_text(encoding="utf-8").split()
        except OSError as error:
            print(f"native hashes: ERROR - cannot read {manifest}: {error}", file=sys.stderr)
            bad += 1
            continue
        expected = fields[0].lower() if fields else ""
        if not SHA256_HEX.fullmatch(expected):
            print(
                f"native hashes: ERROR - {manifest.name} has no 64-hex SHA-256 digest",
                file=sys.stderr,
            )
            bad += 1
            continue
        if not target.is_file():
            print(f"native hashes: ERROR - missing {target}", file=sys.stderr)
            bad += 1
            continue
        actual = hashlib.sha256(target.read_bytes()).hexdigest()
        if actual != expected:
            print(f"native hashes: ERROR - {target.name} expected {expected}, got {actual}", file=sys.stderr)
            bad += 1
        else:
            print(f"native hashes: OK {target.name} {actual[:16]}...")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
