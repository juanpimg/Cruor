# dither: Floyd-Steinberg dithering for Canvas

Incubator module that dithers and quantizes an engine `Canvas`
(`src/raster.blood`, RGBA8, origin top-left).

## Files

- `dither.blood`: the module (`namespace cruor`).
- `dither_tests.blood`: `test` blocks for the public API. **Not run**: this
  incubator directory has no `package.blood` and the task forbids compiling.
- `NOTES.md`: this file.

## Exported symbols

| symbol | result |
| --- | --- |
| `dither_quantize(v: u8, levels: u64) -> u8` | nearest of `levels` evenly spaced steps over 0..255 |
| `dither_fs(mut c: Canvas, levels: u64)` | Floyd-Steinberg error diffusion, per colour channel |
| `dither_threshold(mut c: Canvas, threshold: u8)` | 1-bit per channel: 255 if above `threshold`, else 0 |

Private helpers: `dither_clamp`, `dither_threshold_channel`,
`dither_fs_channel`. Constant: `dither_max_levels` (256).

## Algorithm

Quantization places the `levels` steps at `k * 255 / (n - 1)`, `k` in
`0..n-1`, and picks the nearest one with integer arithmetic only:

    index = (v * (n - 1) + 127) / 255
    q     = index * 255 / (n - 1)

`levels` is clamped to `2..256`: fewer than two steps leaves `v` unchanged,
and 256 steps (or more) is the identity. With two levels the split is at 128
(127 goes to 0, 128 to 255).

`dither_fs` runs each colour channel independently through the classic
Floyd-Steinberg kernel:

         *     7/16
    3/16  5/16  1/16

Two `i64` error rows of `width + 2` entries are kept per channel: the current
row (row-above error plus the 7/16 already spread right) and the next row
(3/16, 5/16, 1/16). Buffer index `x + 1` is column `x`, so slots 0 and
`width + 1` absorb weights that fall off-canvas and are simply never read.
Every adjusted sample is clamped to 0..255 before quantization, so the code
never traps on any canvas size, including 0x0, 1x1 and single rows/columns.

`dither_threshold` maps each colour channel to 0 or 255 with a strict
comparison (`v > threshold`).

## Assumptions: where Color and Canvas come from

`Color { r, g, b, a }` and `Canvas { width, height, pixels }` are the engine
types from `src/raster.blood`. The module does not redefine them and has no
imports: when integrated it must live in the same `cruor` package as
`raster.blood`. It reads and writes `c.pixels` directly (the same package-level
access that `raster.blood` itself uses); the pixel buffer is a `Vec` handle, so
mutations made through the by-value `Canvas` parameter are visible to the
caller, exactly like `Canvas.set`.

## Decisions and limitations

- **Alpha is preserved**: only channels 0, 1 and 2 are read or written.
  Dithering assumes opaque storage; translucent pixels are quantized by their
  stored colour, not composited.
- **No gamma correction**: quantization happens in sRGB byte space, which is
  what a byte-level filter can do cheaply. A perceptually linear variant would
  linearize first and is out of scope.
- **Scan order is left-to-right on every row** (not serpentine). Serpentine
  reduces directional worm artifacts but makes the result depend on row
  parity; the simpler scan is deterministic and documented.
- **Truncating division** (`err * k / 16`) rounds negative errors toward
  zero, the same behaviour as the usual C implementations. The bias is a
  fraction of one level per pixel and is absorbed by the diffusion.
- **Per-channel independence**: the error of one channel is never shared with
  another, matching the Cartesian quantization.
- The tests assert only robust properties (both extremes appear on mid grey,
  the mean of a flat colour is preserved within a small tolerance, quantize
  boundaries, threshold split, 1x1/empty/single-line canvases) because exact
  dither patterns are an implementation detail.
