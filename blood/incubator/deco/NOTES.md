# deco: text decoration painting

Paints underline, overline and line-through bands onto a `Canvas` from
`raster.blood`. Blood 0.0.19, namespace `cruor`.

## Files

- `deco.blood`: the painter and the three public entry points.
- `deco_tests.blood`: `test` blocks covering the required cases. **Not run**:
  this task forbids compiling or running the Blood toolchain, so the tests
  are written but unverified by execution.
- `NOTES.md`: this file.

## Exported symbols

All public symbols are in `deco.blood`:

```blood
pub fn deco_underline(mut c: Canvas, x: u64, y: u64, w: u64, color: Color, style: u64)
pub fn deco_overline(mut c: Canvas, x: u64, y: u64, w: u64, color: Color, style: u64)
pub fn deco_line_through(mut c: Canvas, x: u64, y: u64, w: u64, color: Color, style: u64)
```

Everything else is private (`deco_span`, `deco_row`, `deco_dashed`,
`deco_dotted`, `deco_wave_offset`, `deco_wavy`, `deco_double`, `deco_paint`),
prefix-named `Deco`/`deco_` as required.

## Style table

| style | rendering |
|-------|-----------|
| 0 or other | solid: one full row at `y` |
| 1 | dashed: 3 px on, 2 px off (period 5) |
| 2 | dotted: 1 px on, 1 px off |
| 3 | wavy: two rows, period-4 offsets `[0, 1, 1, 0]` |
| 4 | double: solid row at `y` and at `y + 2` (one-row gap) |

## Assumptions and decisions

- **Same namespace, no imports.** The module is compiled inside the `cruor`
  namespace next to `raster.blood`, so it uses `Canvas`, `Color` and their
  methods directly. It needs no `std` types.
- **`y` is the top row for every style and every entry point.** The three
  functions are intentionally identical in behaviour: the caller decides
  which row an underline, overline or strike occupies. The distinct names
  document intent at the call site. No font metrics are consulted.
- **Decoration thickness is one pixel** (except wavy, which occupies two
  rows, and double, which occupies three rows counting the gap).
- **Clipping and overflow.** `deco_span` clips the run to the canvas width
  *before* looping, so `x + i` stays below the canvas width and cannot wrap
  `u64` even with a huge `w`. `y >= Canvas.height(c)` returns early, so
  `y + 1` (wavy) and `y + 2` (double) cannot wrap either. Vertical clipping of
  the lower rows is left to `Canvas.fill_rect`, which already bounds-checks.
- **Alpha and colour.** Pixels are written with `Canvas.fill_rect`, so alpha
  blending matches the rest of the raster module. A zero-alpha colour paints
  nothing (handled by `fill_rect`).
- **Pattern phase is relative to `x`** (`i` starts at 0 at the left edge of
  the band), so a decoration always begins with a dash/dot/crest regardless
  of where it sits.
- **Off-canvas never traps.** Every write goes through `fill_rect`, which is
  a no-op outside the canvas.

## Constraints followed

- `let` is used without `mut`; `mut` is repeated at free-function call sites.
- No `as` casts, no imports, `//` comments only, one statement per line, no
  trailing `;`.
- `deco.blood` is well under the 400-line target; no file exceeds 500 lines.

## Timebox

Completed in the first attempt (1 of 3), so no simplification was needed.
