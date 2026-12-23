# round: rounded-rectangle fills and borders on a Canvas

Blood 0.0.19 module for `Canvas` from `src/raster.blood`.

## Files

- `round.blood` - the module (`namespace cruor`).
- `round_tests.blood` - `test` blocks. **Not run** here: this workspace has no
  compiler and the task forbids compiling or running tests.

## Exported symbols

- `pub fn round_fill(mut c, x, y, w, h, radius, color)` - fill a rounded rect.
- `pub fn round_border(mut c, x, y, w, h, radius, border, color)` - draw a
  `border`-thick rounded outline inset from the same rounded rect.

Every other top-level symbol is private and prefixed `round_`/`Round` per the
lane naming rule: `round_min`, `round_clamp`, `round_abs_diff`,
`round_channel`, `round_circle_inside`, `round_coverage`, `round_blend`,
`round_x_end`, `round_y_end`, `round_inner_coverage`.

## Algorithm

- The radius is clamped to `min(w, h) / 2`, so the four corner circles never
  overlap and `x + r <= x + w - r` (same vertically).
- A pixel is covered by the rounded rect when its sample is inside the
  bounding box and within `r` of the inner *core* rectangle
  `[x+r, x+w-r] x [y+r, y+h-r]` (clamp the sample to the core, compare the
  squared distance to `r^2`). This is the exact rounded-rect distance field.
- Pixels fully inside the core are short-circuited at coverage 16. Corner
  pixels are supersampled on a 4x4 grid (sample offsets 1,3,5,7 in eighths of a
  pixel); coverage is the count of inside samples, `0..=16`.
- Coverage scales the colour alpha: `a = color.a * cov / 16`. The pixel is then
  composited source-over onto the destination, and the result is written with
  `Canvas.set`. The destination stays opaque (alpha 255), matching
  `Canvas.fill_rect`'s alpha path.
- `round_border` computes outer coverage minus inner coverage, where the inner
  hole is the rect inset by `border` with radius `max(r - border, 0)` (also
  clamped). The ring is clamped at 0. If `w <= 2*border` or `h <= 2*border`
  there is no hole and the whole rounded rect is filled.

## Assumptions and limitations

- `Canvas` exposes no direct pixel read, so the destination colour is read one
  channel at a time via `Canvas.view` (`round_channel`). Each view borrow ends
  before `Canvas.set`, so no borrow is held across a write.
- Radius 0 is bit-identical to `Canvas.fill_rect`: rectangle edges are integer
  coordinates, so every 4x4 sample is strictly inside or outside a pixel and
  coverage is exactly 0 or 16. The blend math is the same source-over formula.
- The loop range is clipped to the canvas before scanning, so an off-canvas or
  oversized rectangle costs at most one pass over the visible pixels and never
  indexes out of bounds (`Canvas.set` also clips).
- Arithmetic assumes coordinates that do not overflow `u64` when scaled by 8
  or when `x + w` is formed; real canvas sizes are far below that. Callers that
  can pass `w`/`h` near `u64::MAX` should clip first.
- Anti-aliasing is only at the corners. Straight edges are hard, exactly like
  `Canvas.fill_rect`. A soft edge on straight sides was out of scope.
- For a very thick border (`border > radius`) the ideal inner offset curve is
  not strictly contained in the outer shape; the `max(outer - inner, 0)` guard
  keeps the result non-negative instead of underflowing. This matches the
  clamped-radius convention of CSS-style inner curves.

## Tests (`round_tests.blood`)

1. Four extreme corner pixels stay untouched and the centre is filled.
2. Radius 0 equals `Canvas.fill_rect` (alpha and opaque cases).
3. A radius larger than half the short side equals the clamped radius.
4. A border leaves the centre empty and paints the straight edges.
5. Off-canvas and oversized rectangles do not trap.
