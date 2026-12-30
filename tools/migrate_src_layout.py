#!/usr/bin/env python3
"""Move the flat ``blood/src`` into one folder per layer (docs/STRUCTURE-PLAN.md).

Blood compiles subfolders into the same namespace, so only paths change.
Without flags, print the file -> folder map as TSV; ``--apply`` runs ``git mv``
and rewrites ``blood/src/<file>`` paths in live documentation.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Layer (docs/architecture-deps.toml) -> folder; identity when not listed.
LAYER_FOLDER = {
    "display": "paint",
    "render": "paint",
    "sandbox": "isolation",
    "worker": "isolation",
    "webview": "browser",
}
# Name prefixes that are finer than the DAG layer (first match wins).
NAME_FOLDER = (
    (("agent_", "capture", "extract", "driver_bidi"), "agent"),
    (("ui", "shell_", "omnibox"), "ui"),
    (("font_loader",), "fonts"),
)
# Test files that do not mirror a production file name (first match wins).
TEST_FOLDER = (
    (("html5lib_", "tests_parse", "tests_tb", "tests_scripting", "tests_serializer",
      "tests_preload", "tests_robustness", "html_", "p0_parser", "w5_html"), "html"),
    (("js_", "test262_", "w5_js", "w5_script", "w10_js", "w7_timers"), "js"),
    (("core_", "tests_deep_tree", "tests_properties", "hostile_child", "w6_limits"), "core"),
    (("css_", "selector_", "w4_css", "w10_css", "phase3_css"), "css"),
    (("layout_", "float_", "grid_", "borders", "modern_css_layout", "hostile_layout",
      "phase3_layout", "w10_layout"), "layout"),
    (("jpeg_",), "image"),
    (("font_",), "fonts"),
    (("background", "display_", "effects", "paint_effects", "render_visibility", "parity_fix"), "paint"),
    (("net_", "p0_", "p3_", "nav_tls", "charset_header", "gzip_", "resource_", "w3_cache",
      "w7_disk"), "net"),
    (("w1_security",), "isolation"),
    (("shell_", "w3_shell", "w10_shell"), "ui"),
    (("tests_", "polish", "phase7", "h6_"), "browser"),
)
SKIP_DOCS = ("docs/archive/", "CHANGELOG.md", "docs/STRUCTURE-PLAN.md")


def by_prefix(name: str, table) -> str | None:
    return next((folder for prefixes, folder in table if name.startswith(prefixes)), None)


def owner_folder(owner: str, files: dict[str, str]) -> str:
    return by_prefix(owner, NAME_FOLDER) or LAYER_FOLDER.get(files[owner], files[owner])


def nearest_owner(stem: str, files: dict[str, str]) -> str | None:
    """Production file sharing the longest ``_``-separated prefix with a test."""
    parts = stem.removesuffix("_tests").split("_")
    for end in range(len(parts), 0, -1):
        owner = "_".join(parts[:end]) + ".blood"
        if owner in files:
            return owner
    return None


def folder_of(name: str, files: dict[str, str]) -> str | None:
    """Folder for one ``blood/src`` file name, or None when unclassified."""
    stem = name.removesuffix(".blood")
    owner = stem.removesuffix("_tests") + ".blood"
    if owner in files:
        return owner_folder(owner, files)
    is_test = stem.endswith("_tests") or stem.startswith(("tests_", "js_tests_", "html5lib_"))
    if is_test or stem == "core_test_helpers":
        folder = by_prefix(stem, TEST_FOLDER)
        if folder is not None:
            return folder
        near = nearest_owner(stem, files)
        return None if near is None else owner_folder(near, files)
    return None


def plan(root: Path) -> tuple[dict[str, str], list[str]]:
    """Return ``(file -> folder, unclassified files)`` for the flat sources."""
    manifest = tomllib.loads((root / "docs/architecture-deps.toml").read_text(encoding="utf-8"))
    moves, unknown = {}, []
    for path in sorted((root / "blood/src").glob("*.blood")):
        folder = folder_of(path.name, manifest["files"])
        if folder is None:
            unknown.append(path.name)
        else:
            moves[path.name] = folder
    return moves, unknown


def rewrite(text: str, moves: dict[str, str]) -> str:
    """Point ``blood/src/<file>`` references at their new folder."""
    return re.sub(
        r"blood/src/([\w-]+\.blood)",
        lambda m: f"blood/src/{moves[m[1]]}/{m[1]}" if m[1] in moves else m[0],
        text,
    )


def apply(root: Path, moves: dict[str, str]) -> None:
    def git(*args: str) -> str:
        return subprocess.run(["git", *args], cwd=root, check=True,
                              capture_output=True, text=True).stdout

    if git("status", "--porcelain").strip():
        raise SystemExit("working tree is not clean; commit or stash first")
    for folder in sorted(set(moves.values())):
        (root / "blood/src" / folder).mkdir(exist_ok=True)
    for name, folder in moves.items():
        git("mv", f"blood/src/{name}", f"blood/src/{folder}/{name}")
    # The architecture baseline keys frozen violations by path.
    for doc in git("ls-files", "*.md", "docs/architecture-baseline.toml").splitlines():
        if doc.startswith(SKIP_DOCS):
            continue
        path = root / doc
        text = path.read_text(encoding="utf-8")
        if (new := rewrite(text, moves)) != text:
            path.write_text(new, encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args(argv)
    moves, unknown = plan(args.root)
    if unknown:
        print("unclassified (add to [files] or TEST_FOLDER): " + " ".join(unknown), file=sys.stderr)
        return 1
    if args.apply:
        apply(args.root, moves)
    else:
        for name, folder in moves.items():
            print(f"{name}\t{folder}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
