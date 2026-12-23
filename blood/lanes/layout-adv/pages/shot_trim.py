#!/usr/bin/env python3
"""Chrome headless screenshot at 800x1400, trimmed to the content rows."""
import subprocess
import sys
from pathlib import Path

from PIL import Image

CHROME = "/usr/bin/google-chrome-stable"


def trim(path: Path) -> None:
    img = Image.open(path).convert("RGB")
    w, h = img.size
    px = img.load()
    bg = px[w - 1, h - 1]
    row = h - 1
    while row > 0:
        different = False
        for x in range(0, w, 4):
            p = px[x, row]
            if abs(p[0] - bg[0]) + abs(p[1] - bg[1]) + abs(p[2] - bg[2]) > 6:
                different = True
                break
        if different:
            break
        row -= 1
    img.crop((0, 0, w, min(h, row + 2))).save(path)


def main() -> int:
    page, out = sys.argv[1], sys.argv[2]
    subprocess.run(
        [
            CHROME,
            "--headless=new",
            "--disable-gpu",
            "--no-sandbox",
            "--hide-scrollbars",
            "--window-size=800,1400",
            f"--screenshot={out}",
            Path(page).resolve().as_uri(),
        ],
        check=True,
        capture_output=True,
    )
    trim(Path(out))
    print(f"{out}: {Image.open(out).size}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
