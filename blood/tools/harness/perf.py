#!/usr/bin/env python3
"""Timing harness for the Blood browser engine.

Runs a command once per fixture, N times, and prints wall-clock milliseconds
per run. The command receives the fixture path through the ``{fixture}``
placeholder, or as its last argument when the placeholder is absent.

Examples
--------
    python3 perf.py --runs 5 -- blood run {fixture} out.png
    python3 perf.py -n 20 --warmup 2 -- blood run {fixture}
    python3 perf.py -n 3 -- true          # smoke test the harness itself
    python3 perf.py -n 5 --json -- blood run {fixture}
"""

from __future__ import annotations

import argparse
import json
import shlex
import statistics
import subprocess
import sys
import time
from pathlib import Path

PLACEHOLDER = "{fixture}"
DEFAULT_FIXTURES = Path(__file__).resolve().parents[2] / "fixtures"


class CommandFailed(RuntimeError):
    def __init__(self, argv: list[str], message: str):
        self.argv = argv
        self.message = message
        super().__init__(message)

    def __str__(self) -> str:
        return f"{self.message}\n  command: {shlex.join(self.argv)}"


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Time a command over every fixture, N runs each.",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument("-n", "--runs", type=int, default=5,
                        help="measured runs per fixture")
    parser.add_argument("--warmup", type=int, default=1,
                        help="untimed runs per fixture before measuring")
    parser.add_argument("-d", "--fixtures", type=Path, default=DEFAULT_FIXTURES,
                        help="directory holding the fixtures")
    parser.add_argument("--pattern", default="*.html",
                        help="glob used to pick fixtures")
    parser.add_argument("--json", action="store_true",
                        help="print the timings as JSON")
    parser.add_argument("command", nargs=argparse.REMAINDER,
                        metavar="-- COMMAND ...",
                        help="command to time; {fixture} is substituted")
    args = parser.parse_args(argv)

    if args.command and args.command[0] == "--":
        args.command = args.command[1:]
    if not args.command:
        parser.error("no command given (try: perf.py -n 3 -- true)")
    if args.runs < 1:
        parser.error("--runs must be at least 1")
    if args.warmup < 0:
        parser.error("--warmup must not be negative")
    return args


def discover(fixtures_dir: Path, pattern: str) -> list[Path]:
    if not fixtures_dir.is_dir():
        raise SystemExit(f"perf: fixture directory not found: {fixtures_dir}")
    files = sorted(path for path in fixtures_dir.glob(pattern) if path.is_file())
    if not files:
        raise SystemExit(f"perf: no fixtures matching {pattern!r} in {fixtures_dir}")
    return files


def build_argv(template: list[str], fixture: Path) -> list[str]:
    used = False
    argv = []
    for arg in template:
        if PLACEHOLDER in arg:
            used = True
            arg = arg.replace(PLACEHOLDER, str(fixture))
        argv.append(arg)
    if not used:
        argv.append(str(fixture))
    return argv


def run_once(argv: list[str]) -> float:
    started = time.perf_counter()
    try:
        proc = subprocess.run(
            argv,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
        )
    except OSError as exc:
        raise CommandFailed(argv, f"could not execute command: {exc}") from exc
    elapsed_ms = (time.perf_counter() - started) * 1000.0
    if proc.returncode != 0:
        detail = f"exited with code {proc.returncode}"
        stderr = proc.stderr.strip()
        if stderr:
            detail += f"\n{stderr}"
        raise CommandFailed(argv, detail)
    return elapsed_ms


def summarize(samples: list[float]) -> dict:
    return {
        "runs": len(samples),
        "min_ms": round(min(samples), 3),
        "median_ms": round(statistics.median(samples), 3),
        "mean_ms": round(statistics.fmean(samples), 3),
        "total_ms": round(sum(samples), 3),
    }


def print_table(rows: list[dict], total: dict, args: argparse.Namespace) -> None:
    name_width = max(len("fixture"), *(len(row["fixture"]) for row in rows))
    header = (
        f"{'fixture':<{name_width}}  {'runs':>5}  {'min(ms)':>9}  "
        f"{'median(ms)':>10}  {'mean(ms)':>9}  {'total(ms)':>10}"
    )
    print(f"command : {shlex.join(args.command)}")
    print(f"runs    : {args.runs} per fixture ({args.warmup} warmup)")
    print(header)
    print("-" * len(header))
    for row in rows:
        print(
            f"{row['fixture']:<{name_width}}  {row['runs']:>5}  "
            f"{row['min_ms']:>9.3f}  {row['median_ms']:>10.3f}  "
            f"{row['mean_ms']:>9.3f}  {row['total_ms']:>10.3f}"
        )
    print("-" * len(header))
    print(
        f"{'TOTAL':<{name_width}}  {total['runs']:>5}  "
        f"{total['min_ms']:>9.3f}  {total['median_ms']:>10.3f}  "
        f"{total['mean_ms']:>9.3f}  {total['total_ms']:>10.3f}"
    )


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    fixtures = discover(args.fixtures, args.pattern)

    rows = []
    all_samples: list[float] = []
    try:
        for fixture in fixtures:
            command = build_argv(args.command, fixture)
            for _ in range(args.warmup):
                run_once(command)
            samples = [run_once(command) for _ in range(args.runs)]
            all_samples.extend(samples)
            rows.append(
                {
                    "fixture": fixture.name,
                    "command": command,
                    "samples_ms": [round(sample, 3) for sample in samples],
                    **summarize(samples),
                }
            )
    except CommandFailed as exc:
        print(f"perf: {exc}", file=sys.stderr)
        return 1

    total = summarize(all_samples)
    payload = {
        "command": args.command,
        "runs": args.runs,
        "warmup": args.warmup,
        "fixtures": rows,
        "total": total,
    }
    if args.json:
        print(json.dumps(payload, indent=2))
    else:
        print_table(rows, total, args)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
