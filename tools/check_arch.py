#!/usr/bin/env python3
"""Architecture linter for the Blood engine (``blood/src``).

Every production ``blood/src/*.blood`` file is classified into a layer by the
explicit ``[files]`` map in ``docs/architecture-deps.toml``. Qualified
references to another layer's namespace (for example ``cruor_core.Dom`` or
``js.Value``) are compared with the layer DAG in ``[edges]`` of the same
manifest. Pre-existing forbidden edges are frozen in
``docs/architecture-baseline.toml`` and reported as informational; only new
forbidden edges or unclassified production files make the gate fail.

Known limits of the detection (documented in docs/ARCHITECTURE.md):
- Only explicit qualified namespace references are detected. Unqualified calls
  and same-namespace ``cruor.*`` references are not resolved, because the flat
  ``cruor`` namespace spans many layers and needs a full Blood name resolver.
- Inline ``test`` blocks inside production files are scanned with the rest of
  the file.
- Files mapped in the manifest but not present yet (for example
  ``worker_framing.blood``) are ignored rather than reported as errors.
- Test-only files (``*_tests.blood``, ``tests_*.blood``, ``js_tests_*.blood``,
  ``html5lib_cases_*.blood``, ``core_test_helpers.blood`` and
  ``html5lib_runner.blood``) are not production files and need no mapping.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEPS_PATH = Path("docs/architecture-deps.toml")
BASELINE_PATH = Path("docs/architecture-baseline.toml")
MAX_LINES = 500  # AGENTS.md §4 hard limit, checked by the sizes gate

TEST_ONLY_EXACT = {"core_test_helpers.blood", "html5lib_runner.blood"}


def _root(root: Path | str | None = None) -> Path:
    return Path(root).resolve() if root is not None else ROOT


def _load_manifest(root: Path) -> dict:
    return tomllib.loads((root / DEPS_PATH).read_text(encoding="utf-8"))


def allowed_edges(root: Path | str | None = None) -> dict[str, set[str]]:
    """Target layer DAG from docs/architecture-deps.toml (single source)."""
    manifest = _load_manifest(_root(root))
    return {name: set(deps) for name, deps in manifest.get("edges", {}).items()}


def file_layers(root: Path | str | None = None) -> dict[str, str]:
    """Explicit ``blood/src`` file name -> layer map."""
    manifest = _load_manifest(_root(root))
    return dict(manifest.get("files", {}))


def namespace_layers(root: Path | str | None = None) -> dict[str, str]:
    """Map qualified namespace prefix (``cruor_core``, ``js``, ...) to a layer."""
    manifest = _load_manifest(_root(root))
    return dict(manifest.get("namespaces", {}))


def is_test_only(name: str) -> bool:
    stem = name[:-6] if name.endswith(".blood") else name
    return (
        name in TEST_ONLY_EXACT
        or stem.endswith("_tests")
        or stem.startswith("tests_")
        or stem.startswith("js_tests_")
        or stem.startswith("html5lib_cases_")
    )


def production_files(root: Path | str | None = None) -> list[Path]:
    """Every production ``blood/src/*.blood`` file, sorted by name."""
    src = _root(root) / "blood" / "src"
    if not src.is_dir():
        return []
    return sorted(
        path
        for path in src.rglob("*.blood")
        if path.is_file() and not is_test_only(path.name)
    )


def strip_comments(text: str) -> str:
    """Drop ``//`` and ``/* ... */`` comments while preserving newlines."""
    out: list[str] = []
    index = 0
    length = len(text)
    string: str | None = None
    block = False
    line = False
    while index < length:
        char = text[index]
        nxt = text[index + 1] if index + 1 < length else ""
        if line:
            if char == "\n":
                line = False
                out.append(char)
            index += 1
            continue
        if block:
            if char == "*" and nxt == "/":
                block = False
                index += 2
                continue
            if char == "\n":
                out.append(char)
            index += 1
            continue
        if string is not None:
            out.append(char)
            if char == "\\" and index + 1 < length:
                out.append(text[index + 1])
                index += 2
                continue
            if char == string:
                string = None
            index += 1
            continue
        if char == "/" and nxt == "/":
            line = True
            index += 2
            continue
        if char == "/" and nxt == "*":
            block = True
            index += 2
            continue
        if char in ('"', "'"):
            string = char
            out.append(char)
            index += 1
            continue
        out.append(char)
        index += 1
    return "".join(out)


def violations_for_edge(src: str, dst: str, allowed: dict[str, set[str]]) -> list[str]:
    """Return a non-empty list when ``src -> dst`` is not an allowed edge."""
    if src == dst:
        return []  # a file referring to its own layer is not an edge
    if src not in allowed:
        return [f"unknown source layer: {src}"]
    if dst in allowed[src]:
        return []
    return [f"forbidden edge: {src} -> {dst}"]


def _reference_pattern(namespaces: dict[str, str]) -> re.Pattern[str]:
    prefixes = sorted(namespaces, key=len, reverse=True)
    if not prefixes:
        return re.compile(r"(?!)")
    return re.compile(
        r"\b(" + "|".join(re.escape(prefix) for prefix in prefixes) + r")\.([A-Za-z_][A-Za-z0-9_]*)"
    )


def _baseline_edges(root: Path) -> dict[str, str]:
    path = root / BASELINE_PATH
    if not path.is_file():
        return {}
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    return {str(key): str(value) for key, value in data.get("edges", {}).items()}


def scan(root: Path | str | None = None) -> tuple[list[str], int]:
    """Return ``(new_violations, frozen_count)`` for ``blood/src``."""
    base = _root(root)
    allowed = allowed_edges(base)
    layers = file_layers(base)
    namespaces = namespace_layers(base)
    prefix_to_layer = {prefix: layer for layer, prefix in namespaces.items()}
    pattern = _reference_pattern(prefix_to_layer)
    baseline = _baseline_edges(base)
    violations: list[str] = []
    frozen_count = 0

    for path in production_files(base):
        relative = path.relative_to(base).as_posix()
        layer = layers.get(path.name)
        if layer is None:
            violations.append(
                f"{relative}: unclassified production file "
                "(add it to [files] in docs/architecture-deps.toml)"
            )
            continue
        if layer not in allowed:
            violations.append(f"{relative}: layer {layer!r} is not declared in [edges]")
            continue
        text = strip_comments(path.read_text(encoding="utf-8", errors="replace"))
        seen_edges: set[str] = set()
        for match in pattern.finditer(text):
            prefix, symbol = match.group(1), match.group(2)
            target = prefix_to_layer[prefix]
            if target == layer:
                continue
            key = f"{relative} -> {target}"
            if key in seen_edges:
                continue
            seen_edges.add(key)
            messages = violations_for_edge(layer, target, allowed)
            if not messages:
                continue
            if key in baseline:
                frozen_count += 1
                continue
            line = text.count("\n", 0, match.start()) + 1
            violations.append(
                f"{relative}:{line}: {messages[0]} (via {prefix}.{symbol})"
            )
    return violations, frozen_count


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    violations, frozen_count = scan(args.root)
    print(f"check_arch: {frozen_count} frozen legacy violation(s) (informational)")
    if violations:
        print(f"check_arch: {len(violations)} violation(s):")
        for violation in violations:
            print(f"  - {violation}")
        return 1
    print("check_arch: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
