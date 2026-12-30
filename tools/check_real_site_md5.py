#!/usr/bin/env python3
"""Fail when a real-site snapshot drifts from tests/fixtures/real-sites/MD5SUMS.

The parity and compatibility measurements render these files, so a silent edit
would change the published numbers. After a deliberate change, run with --write.

Usage:
    python3 tools/check_real_site_md5.py [--root /path/to/repo] [--write]
"""
from __future__ import annotations

import argparse
import hashlib
import sys
from pathlib import Path

SNAPSHOTS = Path("tests/fixtures/real-sites")
SUMS = "MD5SUMS"


def digests(root: Path) -> dict[str, str]:
    directory = root / SNAPSHOTS
    return {
        path.relative_to(directory).as_posix(): hashlib.md5(path.read_bytes()).hexdigest()
        for path in sorted(directory.rglob("*"))
        if path.is_file() and path.name not in (SUMS, "real_sites.toml")
    }


def render(sums: dict[str, str]) -> str:
    return "".join(f"{value}  {name}\n" for name, value in sorted(sums.items()))


def validate(root: Path) -> list[str]:
    path = root / SNAPSHOTS / SUMS
    if not path.is_file():
        return [f"missing {SNAPSHOTS / SUMS}"]
    recorded = dict(
        reversed(line.split("  ", 1)) for line in path.read_text(encoding="utf-8").splitlines()
    )
    actual = digests(root)
    return [
        f"{name}: {'changed' if name in recorded and name in actual else 'added or removed'}"
        for name in sorted(recorded.keys() | actual.keys())
        if recorded.get(name) != actual.get(name)
    ]


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    if args.write:
        (root / SNAPSHOTS / SUMS).write_text(render(digests(root)), encoding="utf-8")
        return 0
    problems = validate(root)
    for problem in problems:
        print(f"REAL SITE MD5: {problem}", file=sys.stderr)
    if problems:
        return 1
    print(f"real-site snapshots match {SUMS} ({len(digests(root))} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
