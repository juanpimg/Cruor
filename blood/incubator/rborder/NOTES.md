# rborder: rounded-corner borders on a Canvas

Blood 0.0.19 module for `Canvas` and `Color` from `src/raster.blood`.  It
reuses the coverage idea of `src/round.blood` but has its own helpers.

## Files

- `rborder.blood` - the module (`namespace cruor`).
- `rborder_tests.blood` - `test` blocks. **Not run** here: this workspace has
  no compiler and the task forbids compiling or running tests.

## Exported symbols

- `pub fn rborder_draw(mut c, x, y, w, h, radius, border, color)` - draw a
  `border`-thick ring inside the rounded rect `[x, x+w) x [y, y+h)`.
- `pub fn rborder_side(mut c, x, y, w, h, radius, side, border, color)` - the
  same ring restricted to one side: `0` all, `1` top, `2` right, `3` bottom,
  `4` left.  Any other value paints nothing.

Every other top-level symbol is private and prefixed `rborder_`:
`rborder_min`, `rborder_clamp`, `rborder_abs_diff`, `rborder_channel`,
`rborder_inside`, `rborder_pixel_in_band`, `rborder_sample_in_side`,
`rborder_count`, `rborder_blend`, `rborder_x_end`, `rborder_y_end`,
`rborder_paint`.

## Algorithm

- `radius` is clamped to `min(w, h) / 2` (the four corner circles never
  overlap) and `border` to `min(w, h)` (a thicker border fills the shape).
- The ring is the outer rounded rect minus the rect inset by `border`, whose
  radius is `max(radius - border, 0)` clamped to half its shorter side.  When
  the inset rect is empty there is no hole and the whole rounded rect is
  filled.
- A sample is inside a rounded rect when the distance from the sample to the
  inner *core* rectangle `[x+r, x+w-r] x [y+r, y+h-r]` is at most `r`.  Corner
  pixels are supersampled on a 4x4 grid (offsets 1,3,5,7 in eighths of a
  pixel); coverage is the number of samples in the ring, `0..=16`.
- Fast paths skip supersampling for pixels fully inside the outer core and
  fully outside the hole (coverage 16), and pixels fully inside the hole
  (coverage 0).
- Coverage scales the colour alpha (`a = color.a * cov / 16`) and the pixel is
  composited source-over through `Canvas.set`; the destination stays opaque
  (alpha 255), matching `Canvas.fill_rect`'s alpha path.
- Sides: a side owns its straight band (`border` wide).  In a corner square
  `[x, x+r] x [y, y+r]` (and the three mirrors) the two adjacent sides split
  along the 45 degree diagonal: top and bottom own the diagonal
  (`<=`), left and right do not (`<`).  With `border <= radius` the four sides
  tile the ring exactly; drawing them separately gives the same support as
  `side 0`, though shared corner coverage blends in two steps.

## Assumptions and limitations

- `Canvas` exposes no direct pixel read, so the destination is read channel
  by channel through `Canvas.view` (`rborder_channel`); each view borrow ends
  before `Canvas.set`.
- Radius 0 is bit-identical to four `Canvas.fill_rect` strips (the ring is
  exactly the four disjoint strips of the border).
- Coordinates are assumed sane: `x + w` and `y + h` must not overflow `u64`
  when formed or scaled by 8 (the same assumption as `round.blood`).  The
  scan range itself is clipped to the canvas first, so off-canvas and
  oversized rectangles cost one pass over visible pixels and never index out
  of bounds.
- Anti-aliasing is only at the corners; straight edges are hard, exactly like
  `Canvas.fill_rect`.
- When `border > radius` (including radius 0) the straight bands of adjacent
  sides overlap in the corner squares, so drawing several sides separately
  can blend a corner twice.  Use `side 0` for the complete border.  The 45
  degree split only applies inside the corner squares, so single sides keep
  their full band.
- For a very thick border the ideal inner curve is not strictly contained in
  the outer shape; coverage is counted per sample against both shapes, so it
  can never go negative.

## Tests (`rborder_tests.blood`)

1. Radius 0 equals four `fill_rect` strips (opaque and translucent).
2. Extreme corner pixels stay untouched.
3. The centre stays empty and the straight edges are painted.
4. Corner coverage is a partial blend that keeps the destination opaque.
5. Each single side paints exactly its band (radius 0, sides 1..4).
6. The top side skips the other sides when rounded.
7. The four sides have the same support as the full border.
8. A radius above half the short side equals the clamped radius.
9. Off-canvas, huge-rect and huge-border calls do not trap.
10. An unknown side value draws nothing.
