# palette: median-cut colour quantization

Incubator module for reducing an RGBA8 image to a small palette and mapping
every pixel to a palette index - the usual step before indexed-colour image
encoding (PNG-8, GIF, BMP-8, QOI with a palette, ...).

## Files

| File | Contents |
| --- | --- |
| `palette.blood` | The module, `namespace cruor`. |
| `palette_tests.blood` | `test` blocks covering the required cases. **Not run.** |
| `NOTES.md` | This file. |

## Exported symbols

- `pub fn pal_median_cut(rgba: [u8], max_colors: u64) -> Vec<Color>`
- `pub fn pal_nearest(palette: Vec<Color>, c: Color) -> u64`
- `pub fn pal_map_index(rgba: [u8], palette: Vec<Color>, mut out: Vec<u8>) -> Vec<u8>`

Everything else is private and prefixed `pal_` (`PalBox`, `pal_color_cap`,
`pal_abs_diff`, `pal_channel`, `pal_box_of`, `pal_sort_range`,
`pal_average`). Test helpers are `pal_test_px` and `pal_test_has`.

## Algorithm

- **Pixel set.** Opaque pixels only: tight RGBA8 is walked four bytes at a
  time and pixels with alpha 0 are skipped. Colour is the RGB triple; alpha is
  not part of quantization (the palette is fully opaque, alpha 255).
- **Boxes.** A box is a half-open range `[lo, hi)` of the collected pixels,
  plus its widest channel range (`span`) and that channel (`0` red, `1`
  green, `2` blue), cached at creation. Ties keep the lower channel.
- **Split.** The splittable box with the largest span is chosen (first box
  wins ties). Its range is stably sorted on that channel with a 256-bucket
  counting sort, then cut at `lo + (hi - lo) / 2`, so both halves are
  non-empty. Stops at `max_colors` boxes or when every box has span 0.
- **Palette.** Rounded RGB average of each box, `(sum + n / 2) / n`.
- **Nearest.** Minimum squared RGB distance; alpha ignored; strict `<` keeps
  the first entry on ties.
- **Mapping.** One `pal_nearest` per pixel, appended to `out` as a `u8`.

Complexity: O(n) to collect, then each split costs O(size of the box + 256);
the whole run is O(n log k) on average and O(n k) worst case for `k` boxes.

## Decisions and assumptions

- `Color` is the engine type from `src/raster.blood` (`Color { r, g, b, a }`,
  `Color.rgb`, `Color.rgba`). Like `color2`, this module does not redefine
  it: it must live in the same `cruor` package as `raster.blood` when
  integrated. The isolated incubator directory has no package file, so the
  module is intentionally not self-contained.
- `max_colors == 0` returns the empty palette; a non-empty image does not
  force one colour. Values above 256 are capped to 256 (one byte per index).
- Empty image, or every pixel transparent: empty palette. No trap.
- Input length is honoured as tight RGBA8; trailing bytes that do not form a
  whole pixel are ignored, and indexing is guarded by `i + 3 < len`.
- `pal_nearest` on an empty palette returns 0: an index must be returned, and
  callers only use it with a non-empty palette.
- `pal_map_index` maps every pixel, including transparent ones (their RGB is
  still defined); it appends to `out` and returns it. Indices are written as
  `u8`, so a palette longer than 256 would truncate - `pal_median_cut` never
  produces one, and that limit is documented on the function.
- `mut out: Vec<u8>` follows the task's mandated signature; inside the
  function it is pushed to and returned by value.
- The counting sort avoids comparator closures (and their header
  parenthesization rules); it is stable, so equal channel values keep input
  order and splits are reproducible.

## Tests

`palette_tests.blood` covers: a two-colour image (two colours, no further
split), a grayscale ramp (grey averages 16/80/144/208), nearest by squared
distance (plus alpha ignored, a midpoint tie and the empty palette), mapping
matching `pal_nearest` per pixel (with pre-existing bytes in `out`),
`max_colors == 1` (whole-image average) and `0`, the 256 cap, and empty /
all-transparent input.

They were **not run**: this task forbids invoking the Blood compiler, and the
directory has no `package.blood`. Run `blood test` once the module is wired
into the package.

## Size

`palette.blood` is under the 400-line target; `palette_tests.blood` is
likewise short.
