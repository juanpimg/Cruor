# grad - assumptions and decisions

Blood port of a gradient fill for the software raster surface. `grad.blood`
uses `Canvas` and `Color` from `src/raster.blood` (same `namespace cruor`), so
it is meant to be integrated into the main package later. Nothing was
compiled or run here: no `blood`/`cargo` invocation, per the task rules.

## Contracts

- `GradStop { offset: u64, color: Color }`, constructed with
  `GradStop.new(offset, color)`. Fields stay private like `Color`'s; the
  constructor is the public surface.
- `offset` is a percentage 0..100. Values above 100 clamp to 100. Offsets may
  be unsorted and may repeat: the sampler scans for the nearest stop below
  and above the pixel position, so any order yields the same ramp.
- One stop paints a solid colour. Empty stops is a no-op for both fills.
- Interpolation is per channel in straight RGBA with an 8-bit fraction
  (`f` in 0..255, `inv = 256 - f`); endpoints return the exact stop colour.
  No gamma-correct interpolation (same as the rest of the raster surface).

## Geometry

- Angle convention: degrees clockwise from the +x axis, y growing down.
  0 = left to right, 90 = top to bottom, 180 = right to left. `angle_deg`
  wraps modulo 360.
- Trig is integer-only: a 91-entry table of `cos(d) * 1e6` for 0..90 degrees,
  mirrored across quadrants. No floats, no libm.
- Linear: the rect is clipped to the canvas first, and the gradient geometry
  runs over the visible part. The gradient line passes through that rect's
  centre along the angle and spans the rect's projection on the direction
  (`w*|cos| + h*|sin|`), so offset 0 touches one side and 100 the other.
  Pixel centres are at `(i + 0.5, j + 0.5)`, in half-pixel integer units.
- Radial: `(cx, cy)` is a pixel coordinate and `r` is in pixels. The distance
  ramp is `t = dist * 10000 / r`. The whole canvas is painted and distance is
  clamped at `r` (CSS-like), so pixels beyond the radius get the last stop.
  `r == 0` paints the first stop at the exact centre pixel and the last stop
  everywhere else on the canvas.

## Compositing

- Every sampled colour is source-over blended with straight alpha and
  written with `Canvas.set` (the requested write path). Opaque sources skip
  the destination read; fully transparent ones are skipped entirely.
- The canvas is normally opaque (white from `Canvas.new`), but the blend
  keeps a correct destination alpha if a translucent pixel was stored
  earlier.

## Bounds and overflow

- Both fills clip against `Canvas.width`/`Canvas.height`; zero-sized rects
  and origins at or past the edge return before any subtraction that could
  underflow.
- Radial deltas are capped at `floor(sqrt(max u64 / 2))` before squaring so
  `dx*dx + dy*dy` cannot overflow for absurd centre coordinates. Integer
  square root is Newton's method.
- Linear projection products assume realistic canvas dimensions
  (`(w + h) * 1e6 * 10000` fits in u64 for any canvas the raster surface can
  actually allocate).

## Tests

`grad_tests.blood` covers the requested cases: horizontal endpoints and
midpoint, radial centre, alpha over a blue background, empty stops, and
off-canvas rects. They are written but not executed.

## Naming

All top-level symbols are prefixed (`GradStop`, `grad_fill_*`, `grad_*`,
`GradCos90`) so they can coexist with the other modules in a single package.
