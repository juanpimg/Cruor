#!/usr/bin/env python3
"""Measure H5 visual parity between Cruor and Google Chrome (versioned)."""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

try:
    from PIL import Image
except ModuleNotFoundError:
    print("measure_h5: Pillow is required (python3-pil)", file=sys.stderr)
    sys.exit(2)

ROOT = Path(__file__).resolve().parent.parent

try:
    from visual_parity import compare_images
except ModuleNotFoundError:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from visual_parity import compare_images

FIXTURES = [
    ("10-flex", "blood/fixtures/10-flex.html", 800),
    ("02-colored-boxes", "blood/fixtures/02-colored-boxes.html", 800),
    ("03-nested-lists", "blood/fixtures/03-nested-lists.html", 800),
    ("06-simple-table", "blood/fixtures/06-simple-table.html", 800),
    ("04-links-and-headings", "blood/fixtures/04-links-and-headings.html", 800),
    ("08-blog-page", "blood/fixtures/08-blog-page.html", 800),
    ("01-simple-article", "blood/fixtures/01-simple-article.html", 800),
    ("showcase", "tests/fixtures/render/showcase/index.html", 1024),
]

SITES = [
    ("arch_wiki", "tests/fixtures/real-sites/arch_wiki.html", 1024),
    ("debian_intro", "tests/fixtures/real-sites/debian_intro.html", 1024),
    ("curl_se", "tests/fixtures/real-sites/curl_se.html", 1024),
]

# Fixed held-out sample chosen 2026-12-29 before measuring: all
# tests/fixtures/real-sites/*.html sorted alphabetically, minus the 3 legacy
# sites, then every 5th entry (indices 0,5,...,95), capped at 20.
EXTENDED_SITES = [
    ("68k_news", "tests/fixtures/real-sites/68k_news.html", 1024),
    ("fedora_docs", "tests/fixtures/real-sites/fedora_docs.html", 1024),
    ("libsdl_org", "tests/fixtures/real-sites/libsdl_org.html", 1024),
    ("nginx_docs", "tests/fixtures/real-sites/nginx_docs.html", 1024),
    ("openbsd_org", "tests/fixtures/real-sites/openbsd_org.html", 1024),
    ("postgres_docs", "tests/fixtures/real-sites/postgres_docs.html", 1024),
    ("rust_async", "tests/fixtures/real-sites/rust_async.html", 1024),
    ("rust_miri", "tests/fixtures/real-sites/rust_miri.html", 1024),
    ("rust_std", "tests/fixtures/real-sites/rust_std.html", 1024),
    ("sqlite_atomic", "tests/fixtures/real-sites/sqlite_atomic.html", 1024),
    ("sqlite_faq", "tests/fixtures/real-sites/sqlite_faq.html", 1024),
    ("sqlite_locking", "tests/fixtures/real-sites/sqlite_locking.html", 1024),
    ("sqlite_testing", "tests/fixtures/real-sites/sqlite_testing.html", 1024),
    ("torproject", "tests/fixtures/real-sites/torproject.html", 1024),
    ("wiki_git", "tests/fixtures/real-sites/wiki_git.html", 1024),
    ("wiki_jpeg", "tests/fixtures/real-sites/wiki_jpeg.html", 1024),
    ("wiki_quic_en", "tests/fixtures/real-sites/wiki_quic_en.html", 1024),
    ("wiki_tls", "tests/fixtures/real-sites/wiki_tls.html", 1024),
    ("wiki_webassembly", "tests/fixtures/real-sites/wiki_webassembly.html", 1024),
    ("zig_learn", "tests/fixtures/real-sites/zig_learn.html", 1024),
]

CHROME_FLAGS_BASE = [
    "--headless=new",
    "--no-sandbox",
    "--disable-gpu",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
]

VIRTUAL_TIME_BUDGET = 2000
THRESHOLD = 16
SUBPROCESS_TIMEOUT = 300


def resolve_binary(candidate):
    if candidate:
        path = Path(candidate)
        if not path.is_absolute() and not path.is_file():
            alternate = ROOT / path
            if alternate.is_file():
                path = alternate
        return path
    for relative in ("blood/cruor", "blood/out", "blood/out/cruor"):
        path = ROOT / relative
        if path.is_file():
            return path
    for name in ("cruor", "out"):
        path = Path(name)
        if path.is_file():
            return path
    return ROOT / "blood/cruor"


def resolve_chrome(candidate):
    if candidate:
        path = Path(candidate)
        if path.is_file():
            return str(path)
        found = shutil.which(candidate)
        if found:
            return found
        return candidate
    for name in (
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "/opt/google/chrome/chrome",
    ):
        if Path(name).is_absolute():
            if Path(name).is_file():
                return name
        else:
            found = shutil.which(name)
            if found:
                return found
    return "google-chrome-stable"


def availability_errors(binary, chrome, items):
    problems = []
    if not binary.is_file():
        problems.append("Cruor binary not found: %s" % binary)
    chrome_path = Path(chrome)
    chrome_ok = chrome_path.is_file() or shutil.which(chrome) is not None
    if not chrome_ok:
        problems.append("Chrome not found: %s" % chrome)
    for item_id, relative, _width in items:
        if not (ROOT / relative).is_file():
            problems.append("missing input file for %s: %s" % (item_id, relative))
    return problems


def cruor_capture(binary, source, destination, width):
    destination.parent.mkdir(parents=True, exist_ok=True)
    command = [str(binary), str(source), str(destination), str(width)]
    completed = subprocess.run(
        command,
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=SUBPROCESS_TIMEOUT,
        check=False,
    )
    if not destination.is_file():
        detail = (completed.stderr or completed.stdout).strip()[:400]
        raise RuntimeError(
            "cruor render produced no PNG (exit %s): %s"
            % (completed.returncode, detail)
        )


def chrome_capture(chrome, source_url, destination, width, height):
    destination.parent.mkdir(parents=True, exist_ok=True)
    command = [
        chrome,
        *CHROME_FLAGS_BASE,
        "--window-size=%d,%d" % (width, height),
        "--virtual-time-budget=%d" % VIRTUAL_TIME_BUDGET,
        "--screenshot=%s" % destination,
        source_url,
    ]
    completed = subprocess.run(
        command,
        cwd=ROOT,
        capture_output=True,
        text=True,
        timeout=SUBPROCESS_TIMEOUT,
        check=False,
    )
    if not destination.is_file():
        detail = (completed.stderr or completed.stdout).strip()[:400]
        raise RuntimeError(
            "chrome screenshot failed (exit %s): %s"
            % (completed.returncode, detail)
        )


def measure_one(binary, chrome, item_id, relative, width, out_dir):
    source = ROOT / relative
    source_url = source.resolve().as_uri()
    cruor_png = out_dir / ("%s-cruor.png" % item_id)
    chrome_png = out_dir / ("%s-chrome.png" % item_id)

    cruor_capture(binary, source, cruor_png, width)
    with Image.open(cruor_png) as image:
        height = image.height

    chrome_capture(chrome, source_url, chrome_png, width, height)

    metrics = compare_images(chrome_png, cruor_png, THRESHOLD)
    metrics["parity"] = round(100.0 - float(metrics["changed_pct"]), 2)
    return metrics


def aggregate(entries):
    if not entries:
        return None
    count = len(entries)
    return {
        "count": count,
        "mean_parity": round(
            sum(float(entry["parity"]) for entry in entries) / count, 2
        ),
        "mean_changed_pct": round(
            sum(float(entry["changed_pct"]) for entry in entries) / count, 2
        ),
        "mean_abs_diff": round(
            sum(float(entry["mean_abs_diff"]) for entry in entries) / count, 3
        ),
    }


def human_summary(report):
    lines = ["H5 parity measurement (threshold 16)", ""]
    for section in ("fixtures", "sites", "extended_sites"):
        entries = report.get(section, {})
        agg = (report.get("aggregates") or {}).get(section)
        if not entries:
            continue
        label = "Fixtures" if section == "fixtures" else ("Sites" if section == "sites" else "Extended sites")
        if agg is not None:
            lines.append(
                "%s (%d): %s%% mean parity (%s%% changed)"
                % (label, agg["count"], agg["mean_parity"], agg["mean_changed_pct"])
            )
        for item_id in entries:
            entry = entries[item_id]
            size = entry.get("size", [0, 0])
            lines.append(
                "  %s: %s%% (changed %s%%, mean %s, %dx%d)"
                % (
                    item_id,
                    entry["parity"],
                    entry["changed_pct"],
                    entry["mean_abs_diff"],
                    size[0],
                    size[1],
                )
            )
        lines.append("")
    return "\n".join(lines).rstrip() + "\n"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument(
        "--fixtures-only", action="store_true", help="measure only the curated fixtures"
    )
    group.add_argument(
        "--sites-only", action="store_true", help="measure only the real-site snapshots"
    )
    group.add_argument(
        "--extended-only", action="store_true", help="measure only the 20 held-out real sites"
    )
    parser.add_argument(
        "--out", type=Path, default=None, help="directory for the PNG captures"
    )
    parser.add_argument(
        "--bin", dest="binary", default=None, help="path to the Cruor binary"
    )
    parser.add_argument(
        "--chrome", default=None, help="path or name of the Chrome executable"
    )
    parser.add_argument(
        "--json",
        nargs="?",
        const=True,
        default=False,
        metavar="PATH",
        help="print JSON to stdout, or write it to PATH",
    )
    args = parser.parse_args(argv)

    measure_fixtures = not args.sites_only and not args.extended_only
    measure_sites = not args.fixtures_only and not args.extended_only
    measure_extended = args.extended_only

    items = []
    if measure_fixtures:
        for item_id, relative, width in FIXTURES:
            items.append((item_id, relative, width, "fixtures"))
    if measure_sites:
        for item_id, relative, width in SITES:
            items.append((item_id, relative, width, "sites"))
    if measure_extended:
        for item_id, relative, width in EXTENDED_SITES:
            items.append((item_id, relative, width, "extended_sites"))

    binary = resolve_binary(args.binary)
    chrome = resolve_chrome(args.chrome)

    errors = availability_errors(
        binary, chrome, [(i[0], i[1], i[2]) for i in items]
    )
    if errors:
        for problem in errors:
            print("measure_h5: %s" % problem, file=sys.stderr)
        return 2

    if args.out is None:
        temp_dir = tempfile.TemporaryDirectory(prefix="measure_h5-")
        out_dir = Path(temp_dir.name)
    else:
        temp_dir = None
        out_dir = args.out
        out_dir.mkdir(parents=True, exist_ok=True)

    report = {"fixtures": {}, "sites": {}, "extended_sites": {}, "aggregates": {}}
    failures = 0
    try:
        for item_id, relative, width, section in items:
            try:
                entry = measure_one(binary, chrome, item_id, relative, width, out_dir)
            except (RuntimeError, ValueError, OSError, subprocess.TimeoutExpired) as error:
                failures += 1
                print("measure_h5: %s: %s" % (item_id, error), file=sys.stderr)
                continue
            report[section][item_id] = entry
            print(
                "%s: %s%% parity (changed %s%%, mean %s)"
                % (item_id, entry["parity"], entry["changed_pct"], entry["mean_abs_diff"]),
                file=sys.stderr,
                flush=True,
            )
    finally:
        if temp_dir is not None:
            temp_dir.cleanup()

    for section in ("fixtures", "sites", "extended_sites"):
        if report[section]:
            report["aggregates"][section] = aggregate(list(report[section].values()))
        else:
            report["aggregates"][section] = None

    if failures:
        print("measure_h5: %d measurement(s) failed" % failures, file=sys.stderr)
        return 1
    if not report["fixtures"] and not report["sites"] and not report["extended_sites"]:
        print("measure_h5: no measurements produced", file=sys.stderr)
        return 1

    if args.json is True:
        print(json.dumps(report, indent=2))
    elif args.json:
        Path(args.json).write_text(
            json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        print(human_summary(report), end="")
    else:
        print(human_summary(report), end="")

    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
