# Blood verification harness

Small, dependency-light tools for checking the Blood engine's output against a
reference browser and for keeping an eye on rendering speed. They are not part
of the engine build: plain Python 3 plus [Pillow](https://python-pillow.org/).

## Fixtures

`blood/fixtures/` holds eight self-contained HTML pages of increasing
complexity:

| # | File | Focus |
|---|------|-------|
| 1 | `01-simple-article.html` | article, paragraphs, quote |
| 2 | `02-colored-boxes.html` | margins, padding, borders, backgrounds |
| 3 | `03-nested-lists.html` | `ul`/`ol` nesting, `dl` |
| 4 | `04-links-and-headings.html` | `h1`-`h6`, internal anchors |
| 5 | `05-nested-divs.html` | deep nesting, id selectors |
| 6 | `06-simple-table.html` | table, `colspan`, `rowspan` |
| 7 | `07-inline-formatting.html` | `b`/`em`/`code`/`mark`/... |
| 8 | `08-blog-page.html` | realistic mixed page |

No network access, no JavaScript, no external assets: every page renders from
its own markup and stylesheet. They mix inline `style` attributes with a
`<style>` sheet using tag, class and id selectors.

## compare.py - screenshot diff

Compares a reference screenshot (Chrome) with our engine's PNG.

```sh
python3 compare.py reference.png ours.png
python3 compare.py reference.png ours.png -o sheet.png --tolerance 8
python3 compare.py reference.png ours.png --size 1280x720 --json
python3 compare.py reference.png ours.png --fail-under 95   # CI gate
```

- Both images are resized (LANCZOS) to a common size: the reference size by
  default, or `--size WIDTHxHEIGHT`. Different dimensions are fine.
- A sheet is written next to `ours.png` as `ours.compare.png` (override with
  `-o`): `reference | ours | difference heat strip`.
- Transparency is composited over white; any input mode is converted to RGB.

Report fields:

- **matching pixels** - share of pixels whose largest per-channel delta is
  `<= --tolerance` (default 10).
- **mean absolute error** - average per-channel difference, 0-255.
- **score** - `100 * (0.8 * match_ratio + 0.2 * (1 - mae/255))`, 0-100.
  Identical images score 100; a mostly different pair scores low.

`--fail-under` makes the tool exit with status 1 when the score is too low.

Quick self-check with synthetic images:

```sh
python3 - <<'PY'
from PIL import Image, ImageChops, ImageDraw
img = Image.new("RGB", (320, 240), "white")
ImageDraw.Draw(img).rectangle((40, 40, 200, 160), fill="#c81e28")
img.save("/tmp/ref.png")
img.save("/tmp/same.png")
ImageChops.invert(img).save("/tmp/diff.png")
PY
python3 compare.py /tmp/ref.png /tmp/same.png   # score 100
python3 compare.py /tmp/ref.png /tmp/diff.png   # low score
```

## perf.py - timing

Times a command once per fixture, `N` times, and prints milliseconds per run.

```sh
python3 perf.py --runs 5 -- blood run {fixture} out.png
python3 perf.py -n 20 --warmup 2 -- blood run {fixture}
python3 perf.py -n 3 -- true          # smoke test the harness itself
```

- `{fixture}` inside any argument is replaced by the fixture path. Without the
  placeholder the fixture path is appended as the last argument.
- Fixtures come from `blood/fixtures/*.html` (`-d DIR` and `--pattern` to
  change that).
- The table shows min / median / mean per fixture plus a `TOTAL` row; `--json`
  emits the raw samples too.
- A non-zero exit from the command aborts with its stderr and exit status 1.
