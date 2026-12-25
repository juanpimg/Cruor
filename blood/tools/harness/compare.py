#!/usr/bin/env python3
"""Visual comparison harness for the Blood browser engine.

Compares a reference screenshot (usually Chrome) with the render produced by
our engine and writes a side-by-side sheet:

    reference | ours | difference heat strip

Both inputs are resized to a common size first, so images with different
dimensions are fine. The similarity report contains the share of pixels within
a small colour delta, the mean absolute error and a single 0-100 score.

Examples
--------
    python3 compare.py chrome.png ours.png
    python3 compare.py chrome.png ours.png -o sheet.png --tolerance 8
    python3 compare.py chrome.png ours.png --size 1280x720 --json
    python3 compare.py chrome.png ours.png --fail-under 95   # CI gate
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageStat

DEFAULT_TOLERANCE = 10
MATCH_WEIGHT = 0.8
MAE_WEIGHT = 0.2
PANEL_GAP = 8
HEADER_HEIGHT = 26

# Colour ramp for the difference strip: dark -> blue -> magenta -> red -> yellow.
HEAT_STOPS = (
    (0.00, (8, 8, 16)),
    (0.15, (24, 52, 132)),
    (0.40, (122, 36, 154)),
    (0.65, (214, 68, 74)),
    (0.85, (244, 156, 48)),
    (1.00, (255, 244, 160)),
)


def die(message: str, code: int = 2) -> None:
    print(f"compare: {message}", file=sys.stderr)
    raise SystemExit(code)


def parse_size(text: str) -> tuple[int, int]:
    try:
        width, height = text.lower().replace("\u00d7", "x").split("x")
        size = (int(width), int(height))
    except ValueError:
        raise argparse.ArgumentTypeError(f"expected WIDTHxHEIGHT, got {text!r}")
    if size[0] <= 0 or size[1] <= 0:
        raise argparse.ArgumentTypeError("size must be positive")
    return size


def load_rgb(path: Path) -> Image.Image:
    """Open any PNG-ish image as RGB, compositing transparency over white."""
    if not path.is_file():
        die(f"no such file: {path}")
    try:
        with Image.open(path) as img:
            img.load()
            has_alpha = img.mode in ("RGBA", "LA") or (
                img.mode == "P" and "transparency" in img.info
            )
            if has_alpha:
                rgba = img.convert("RGBA")
                background = Image.new("RGBA", rgba.size, (255, 255, 255, 255))
                return Image.alpha_composite(background, rgba).convert("RGB")
            return img.convert("RGB")
    except OSError as exc:
        die(f"cannot read image {path}: {exc}")


def fit(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    if img.size == size:
        return img.copy()
    return img.resize(size, Image.Resampling.LANCZOS)


def measure(reference: Image.Image, ours: Image.Image, tolerance: int):
    """Compute match ratio, MAE and score; also return the max-channel diff."""
    diff = ImageChops.difference(reference, ours)
    mae = sum(ImageStat.Stat(diff).mean) / 3.0

    red, green, blue = diff.split()
    max_delta = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    mask = max_delta.point(lambda value: 255 if value > tolerance else 0)

    total = reference.width * reference.height
    mismatched = mask.histogram()[255]
    matched = total - mismatched
    match_ratio = matched / total

    score = 100.0 * (
        MATCH_WEIGHT * match_ratio + MAE_WEIGHT * (1.0 - mae / 255.0)
    )
    score = max(0.0, min(100.0, score))

    report = {
        "width": reference.width,
        "height": reference.height,
        "pixels": total,
        "matching_pixels": matched,
        "matching_pct": round(100.0 * match_ratio, 2),
        "mae": round(mae, 2),
        "mae_pct": round(100.0 * mae / 255.0, 2),
        "max_channel_error": max_delta.getextrema()[1],
        "score": round(score, 1),
    }
    return report, max_delta


def heat_lut() -> list[tuple[int, int, int]]:
    lut = []
    for value in range(256):
        # Gamma < 1 lifts small differences so they stay visible.
        t = (value / 255.0) ** 0.6
        for index in range(len(HEAT_STOPS) - 1):
            t0, c0 = HEAT_STOPS[index]
            t1, c1 = HEAT_STOPS[index + 1]
            if t <= t1:
                span = t1 - t0
                f = 0.0 if span == 0 else min(1.0, max(0.0, (t - t0) / span))
                lut.append(tuple(round(a + (b - a) * f) for a, b in zip(c0, c1)))
                break
    return lut


def heat_image(max_delta: Image.Image) -> Image.Image:
    lut = heat_lut()
    channels = [
        max_delta.point(lambda value, i=i: lut[value][i]) for i in range(3)
    ]
    return Image.merge("RGB", channels)


def label_font() -> ImageFont.ImageFont:
    try:
        return ImageFont.load_default(size=14)
    except TypeError:  # Pillow < 10.1
        return ImageFont.load_default()


def build_sheet(
    panels: list[tuple[Image.Image, str]], size: tuple[int, int]
) -> Image.Image:
    width, height = size
    sheet = Image.new(
        "RGB",
        (
            len(panels) * width + (len(panels) - 1) * PANEL_GAP,
            height + HEADER_HEIGHT,
        ),
        (22, 22, 26),
    )
    draw = ImageDraw.Draw(sheet)
    font = label_font()
    for index, (panel, label) in enumerate(panels):
        x = index * (width + PANEL_GAP)
        draw.text((x + 6, 6), label, fill=(232, 232, 236), font=font)
        sheet.paste(panel, (x, HEADER_HEIGHT))
    return sheet


def print_report(report: dict) -> None:
    ref_size = "x".join(map(str, report["reference_size"]))
    our_size = "x".join(map(str, report["ours_size"]))
    common = "x".join(map(str, report["compared_size"]))
    resized = "" if ref_size == our_size else "  (resized to common size)"

    print(f"reference      : {report['reference']} ({ref_size})")
    print(f"ours           : {report['ours']} ({our_size})")
    print(f"compared at    : {common}{resized}")
    print(
        "matching pixels (max channel delta <= "
        f"{report['tolerance']}): {report['matching_pct']:.2f}%"
    )
    print(f"mean absolute error: {report['mae']:.2f}/255 ({report['mae_pct']:.2f}%)")
    print(f"max channel error  : {report['max_channel_error']}")
    print(f"score          : {report['score']:.1f}/100")
    print(f"sheet          : {report['sheet']}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Compare a reference screenshot with our engine render.",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument("reference", type=Path, help="reference PNG (Chrome)")
    parser.add_argument("ours", type=Path, help="our engine PNG")
    parser.add_argument(
        "-o", "--out", type=Path,
        help="sheet output (default: <ours>.compare.png next to ours)",
    )
    parser.add_argument(
        "--size", type=parse_size,
        help="common size WIDTHxHEIGHT (default: reference size)",
    )
    parser.add_argument(
        "--tolerance", type=int, default=DEFAULT_TOLERANCE,
        help="max channel delta still counted as a matching pixel",
    )
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    parser.add_argument(
        "--fail-under", type=float, metavar="SCORE",
        help="exit with status 1 when the score is below SCORE",
    )
    args = parser.parse_args(argv)

    if not 0 <= args.tolerance <= 255:
        parser.error("--tolerance must be between 0 and 255")
    if args.fail_under is not None and not 0 <= args.fail_under <= 100:
        parser.error("--fail-under must be between 0 and 100")

    reference = load_rgb(args.reference)
    ours = load_rgb(args.ours)
    size = args.size or reference.size

    ref_fit = fit(reference, size)
    ours_fit = fit(ours, size)
    report, max_delta = measure(ref_fit, ours_fit, args.tolerance)

    sheet = build_sheet(
        [
            (ref_fit, f"reference {reference.width}x{reference.height}"),
            (ours_fit, f"ours {ours.width}x{ours.height}"),
            (heat_image(max_delta), f"difference (tol {args.tolerance})"),
        ],
        size,
    )
    out = args.out or args.ours.with_name(args.ours.stem + ".compare.png")
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out)

    report = {
        "reference": str(args.reference),
        "ours": str(args.ours),
        "reference_size": list(reference.size),
        "ours_size": list(ours.size),
        "compared_size": list(size),
        "tolerance": args.tolerance,
        "sheet": str(out),
        **report,
    }
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print_report(report)

    if args.fail_under is not None and report["score"] < args.fail_under:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
