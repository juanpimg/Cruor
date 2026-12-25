# Path filling (`path.blood`)

Vector paths flattened and scanline-filled on a `Canvas`, even-odd rule.
The module depends only on `Canvas`, `Color` and `Vec` from the `cruor`
namespace; it uses no imports.

## Exported symbols

| Symbol | Purpose |
| ------ | ------- |
| `RasterPath` | Path value: flat `Vec<i64>` of line segments plus current/subpath-start points. |
| `RasterPath.new` / `path_new` | Empty path. |
| `RasterPath.move_to` / `path_move_to` | Start a subpath at `(x, y)`. |
| `RasterPath.line_to` / `path_line_to` | Line to `(x, y)`. |
| `RasterPath.quad_to` / `path_quad_to` | Quadratic curve, flattened to 16 segments. |
| `RasterPath.cubic_to` / `path_cubic_to` | Cubic curve, flattened to 16 segments. |
| `RasterPath.close` / `path_close` | Segment back to the subpath start. |
| `path_fill` | Even-odd fill of the path on a canvas with a colour. |

Every top-level symbol is prefixed `RasterPath`/`path_`; private helpers are
`path_clamp` and `path_ceil_half`, and the private methods hang off
`RasterPath`.

## Representation and algorithm

- Segments are stored flat as `x0, y0, x1, y1` quadruples. `move_to` stores no
  segment; `line_to`/curves append from the current point; `close` appends back
  to the subpath start and leaves the current point there (SVG semantics).
- Zero-length segments are dropped, so an empty path really has `segs.len() == 0`.
- Quadratics and cubics are evaluated in integer fixed point (denominators 256
  and 4096, 16 steps) and each step is a `line_to`.
- `path_fill` samples pixel centres (`y + 0.5`, in doubled integer space),
  collects edge crossings per row with a half-open rule (an edge owns its
  lower endpoint, not its upper), sorts them by insertion sort (rows cross few
  edges), and fills pairs 0-1, 2-3, ... (even-odd).
- Spans are clipped to the canvas and painted with `Canvas.fill_rect`, so
  clipping and alpha compositing are exactly the rasteriser's own behaviour.

## Assumptions and decisions

- **No compiler was run.** This was authored in a lane without a Blood build
  (per the task instructions); `path_tests.blood` is written to be run later
  with `tools/blood1 test`, not proven green.
- **Coordinates are clamped to +/-100000** on entry (`path_clamp`). This keeps
  the curve numerators (`4096 * coord`) and the intersection products far from
  i64 overflow, including for deliberately off-canvas input. Real canvases are
  much smaller.
- **`line_to` without `move_to` starts at `(0, 0)`** (the SVG default).
- **Pixel-centre sampling.** Boundary pixels are decided by the half-open
  rule, so a pixel whose centre lies exactly on an edge may be included; the
  tests assert only unambiguous pixels.
- **Division truncates toward zero** (Blood follows the usual integer rule);
  `path_ceil_half` compensates so pixel indices are correct for negative
  coordinates too.
- Intersection x values are truncated to integer doubled coordinates, so
  span ends can be off by at most half a pixel; irrelevant for filling.
- Row bounds are conservative (endpoint bounding box clipped to the canvas);
  the exact edge test decides each row. No path is skipped wrongly.
- The fill is a hard-edged, non-antialiased coverage decision: one span fill
  per pixel row, no partial-coverage alpha.
