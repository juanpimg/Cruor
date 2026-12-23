# shadow: CSS box-shadow for the Blood Canvas

`shadow_box` paints an outer CSS box-shadow into a `Canvas` (raster.blood):
the border box is expanded by `spread`, offset by `(dx, dy)`, blurred by
`blur`, tinted with `color` and composited source-over.

## Model and assumptions

- **Spread box**: `(x - spread + dx, y - spread + dy)` with size
  `(w + 2*spread) x (h + 2*spread)`. `spread` is `u64`, so only outward spread
  is representable; a negative spread would need an `i64` parameter.
- **Blur**: CSS specifies a Gaussian with `sigma = blur / 2`. Three
  separable box passes approximate it. Each pass has half-width
  `r = blur / 2`, so its sigma is `sqrt(3 * ((2r+1)^2 - 1) / 12) ~= r ~=
  blur / 2`. `blur < 2` yields `r = 0`, i.e. a hard edge.
- **Mask precision**: one byte per pixel (0..255). Three passes of integer
  floor division lose a little precision but preserve monotonicity, which is
  what the edge test relies on.
- **Composite**: the canvas is assumed opaque (the `Canvas.new` surface), the
  same assumption raster.blood's `fill_alpha` makes. Full alpha uses
  `Canvas.set`; partial alpha uses a 1x1 `Canvas.fill_rect`, so the blend
  math is the engine's own and no private Canvas state is touched.
- Painting order (shadow behind the box) is the caller's job.

## Clipping and bounds

- `u64` inputs are clamped to `2^40` and `dx`/`dy` to `[-2^40, 2^40]` before
  any `i64` arithmetic, so no offset combination can overflow. Real surfaces
  are far below that limit.
- The mask covers `(spread box + blur support) intersect (canvas + blur
  support)`, where the support of three passes is `3r`. Every source that can
  reach a canvas pixel is inside it and zero padding outside is exact, while
  sources beyond it cannot influence the canvas. The composite then visits
  only the canvas pixels inside the region.
- The kernel is halved until two mask buffers fit a 16 Mi-pixel workspace.
  Only absurd blur radii trigger this; a shadow wider than the canvas is
  visually a flat wash.
- Zero blur takes a direct path: the rect is clipped to the canvas and
  painted with `Canvas.fill_rect` (exact, including partial alpha).

## Cost

O(area) time and O(region) memory: two u8 mask buffers and scalar running
sums; six passes over the mask, then one pass over the visible canvas pixels.
No allocation happens per pixel.

## Files

- `shadow.blood`: `shadow_box` plus private helpers (`shadow_*`).
- `shadow_tests.blood`: Blood `test` blocks. Written but **not run**: this
  workspace has no Blood toolchain, and the instructions forbid compiling.

## Not covered

- Inner shadows (`inset`), multiple shadows and negative spread.
- Subpixel/anti-aliased box edges: the spread box is pixel-aligned.
- Exact parity with Chrome's blur kernel; the approximation is documented
  above and monotone.
