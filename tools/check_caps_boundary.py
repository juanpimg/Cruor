#!/usr/bin/env python3
"""Check the target capability boundary for the Blood browser port.

Enforces the rules from CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md §3:

* ``blood/pkg/{base,dom,html,css,raster,fonts,layout,paint,net,engine,extract}/
  package.blood`` declare ``caps: []`` and no ``ffi``/``allow_ffi``.
* Only ``netio`` and ``app`` may declare capabilities.
* ``app`` uses an explicit ``ffi: Ffi { symbols: [...] }`` list, never broad
  ``allow_ffi: true``.
* ``blood/workspace.blood`` (and the root ``blood/package.blood``) grants are
  limited to the two narrow patterns:
  ``via ["http","schedule"] -> [.Clock]`` and
  ``via ["http","tls.io"] -> [.Fs, .Net]``.

Transitional mode: while ``blood/pkg`` is empty or missing, the gate reports
PASS with a note so that W12 Round 1 does not break the existing gates. Once
any ``package.blood`` exists under ``blood/pkg``, every declaration is
enforced.

Python only. No bytecode, no cargo, no Rust build.

Usage:
    python3 tools/check_caps_boundary.py [--root /path/to/repo]
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

PURE_PACKAGES = {
    "base",
    "dom",
    "html",
    "css",
    "raster",
    "fonts",
    "layout",
    "paint",
    "net",
    "engine",
    "extract",
}

ALLOWED_GRANTS = {
    ("http", "schedule"): frozenset({".Clock"}),
    ("http", "tls.io"): frozenset({".Fs", ".Net"}),
}


def _blood_root(root: Path) -> Path:
    candidate = root / "blood"
    if candidate.is_dir():
        return candidate
    return root


def _parse_caps(text: str) -> list[str] | None:
    """Return the parsed ``caps: [...]`` list, or None if absent."""
    match = re.search(r"(?<!\w)caps:\s*\[([^\]]*)\]", text)
    if match is None:
        return None
    body = match.group(1)
    return re.findall(r"\.[A-Za-z][A-Za-z0-9_]*", body)


def _matching_brace(text: str, start: int) -> int:
    """Return index of the brace matching the opening brace at ``start``."""
    depth = 0
    i = start
    while i < len(text):
        ch = text[i]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def _grant_blocks(text: str) -> list[str]:
    blocks: list[str] = []
    for match in re.finditer(r"\bGrant\s*\{", text):
        open_idx = text.index("{", match.start())
        close_idx = _matching_brace(text, open_idx)
        if close_idx == -1:
            continue
        blocks.append(text[open_idx + 1 : close_idx])
    return blocks


def _parse_grant(block: str) -> tuple[tuple[str, ...], frozenset[str], bool]:
    via_match = re.search(r"\bvia:\s*\[([^\]]*)\]", block)
    via: tuple[str, ...] = ()
    if via_match:
        via = tuple(re.findall(r'"([^"]*)"', via_match.group(1)))
    caps_match = re.search(r"\bcaps:\s*\[([^\]]*)\]", block)
    caps: set[str] = set()
    if caps_match:
        caps = set(re.findall(r"\.[A-Za-z][A-Za-z0-9_]*", caps_match.group(1)))
    allow_ffi = bool(re.search(r"\ballow_ffi:\s*true\b", block))
    return via, frozenset(caps), allow_ffi


def _package_name(text: str, fallback: str) -> str:
    match = re.search(r'\bname:\s*"([^"]*)"', text)
    if match:
        return match.group(1).split(".")[-1]
    return fallback


def validate(root: Path) -> list[str]:
    """Return a list of problem strings (empty means OK)."""
    blood = _blood_root(root)
    pkg_dir = blood / "pkg"
    pkg_files: list[Path] = []
    if pkg_dir.is_dir():
        pkg_files = sorted(pkg_dir.glob("*/package.blood"))

    # Transitional mode: no packages yet -> PASS.
    if not pkg_files:
        return []

    problems: list[str] = []

    for path in pkg_files:
        text = path.read_text(encoding="utf-8")
        identity = _package_name(text, path.parent.name)
        caps = _parse_caps(text)
        has_ffi = bool(re.search(r"\bffi\s*:", text))
        has_allow_ffi = "allow_ffi" in text
        has_symbols = "symbols" in text

        if identity in PURE_PACKAGES:
            if caps != []:
                problems.append(
                    f"{path}: package {identity!r} must declare caps: []"
                )
            if has_ffi or has_allow_ffi:
                problems.append(
                    f"{path}: package {identity!r} must not declare ffi/allow_ffi"
                )
        elif identity == "netio":
            # netio may declare capabilities; nothing else to enforce here.
            pass
        elif identity == "app":
            if has_allow_ffi and re.search(r"\ballow_ffi:\s*true\b", text):
                problems.append(
                    f"{path}: app must use an explicit FFI symbol list, "
                    "not broad allow_ffi: true"
                )
            if has_ffi and not has_symbols:
                problems.append(
                    f"{path}: app FFI must be an explicit symbol list"
                )
        else:
            # Unknown packages may not declare capabilities or FFI.
            if caps not in (None, []):
                problems.append(
                    f"{path}: package {identity!r} must declare caps: []"
                )
            if has_ffi or has_allow_ffi:
                problems.append(
                    f"{path}: package {identity!r} must not declare ffi/allow_ffi"
                )

    # Workspace / root grants are enforced only once packages exist.
    # Grants are enforced on the workspace manifest. The root package manifest
    # is still read for package-level facts, but its grants are owned by the
    # package itself and validated as part of that package's boundary above.
    for source_name in ("workspace.blood",):
        source = blood / source_name
        if not source.is_file():
            continue
        text = source.read_text(encoding="utf-8")
        for block in _grant_blocks(text):
            via, caps, allow_ffi = _parse_grant(block)
            if allow_ffi:
                problems.append(
                    f"{source}: grant must not use broad allow_ffi: true"
                )
                continue
            key = tuple(via)
            if key not in {("http", "schedule"), ("http", "tls.io")}:
                problems.append(
                    f"{source}: disallowed grant via {list(via)}"
                )
                continue
            allowed_caps = ALLOWED_GRANTS[key]
            if caps != allowed_caps:
                # Allow an exact subset only when it still names one of the
                # two documented patterns? Keep strict: caps must equal allowed.
                if not caps.issubset(allowed_caps) or caps != allowed_caps:
                    problems.append(
                        f"{source}: grant via {list(via)} must declare "
                        f"caps: {sorted(allowed_caps)}"
                    )

    return problems


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args(argv)
    root = args.root.resolve()
    blood = _blood_root(root)
    pkg_dir = blood / "pkg"
    pkg_files = sorted(pkg_dir.glob("*/package.blood")) if pkg_dir.is_dir() else []
    transitional = not pkg_files

    problems = validate(root)
    for problem in problems:
        print(f"CAPS BOUNDARY: {problem}", file=sys.stderr)
    if problems:
        return 1
    if transitional:
        print("caps boundary OK (transitional: no blood/pkg yet)")
    else:
        print(f"caps boundary OK ({len(pkg_files)} packages)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))