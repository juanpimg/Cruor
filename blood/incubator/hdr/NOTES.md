# Radiance HDR decoder (incubator)

Radiance HDR (`.hdr`, `.pic`) decoding into the engine's `Image` type
(`src/image.blood`), written in Blood 0.0.19. It is self-contained: it only
uses `Image`, `Bad`, `Vec` and the standard integer methods, and it does not
edit or depend on any private helper of the image module.

## Files

| File | Lines | Contents |
| --- | --- | --- |
| `hdr.blood` | 323 | The decoder, namespace `cruor`. |
| `hdr_tests.blood` | 167 | `test` blocks with handcrafted header + RGBE fixtures. |
| `NOTES.md` | this file | Decisions and assumptions. |

## Exported symbols

- `pub fn hdr_decode(data: [u8]) -> Image fails { Bad }` - the only public
  symbol. Everything else is `priv` and prefixed `hdr_`; the two structs are
  `HdrAxis` and `HdrSize`.

Constants are lower-case (`hdr_max_pixels`, `hdr_min_rle`, `hdr_max_rle`) so
that every top-level symbol honours the mandated `hdr_` prefix; the rest of
the repo writes constants in SCREAMING_SNAKE.

## Format coverage

- Magic: `#?RADIANCE` or `#?RGBE`, terminated by `\n` (a trailing `\r` is
  accepted and stripped).
- Header: `KEY=VALUE` lines until an empty line. `FORMAT` is validated when
  present and must be `32-bit_rle_rgbe`; other keys (`EXPOSURE`, `GAMMA`,
  `PRIMARIES`, `SOFTWARE`, ...) and `#` comment lines are ignored.
- Resolution: two `[+|-]AXIS <number>` tokens in any order, e.g.
  `-Y 512 +X 1024`. `-Y` means top-down rows, `+Y` bottom-up, `+X`
  left-to-right and `-X` right-to-left; both flips are applied when writing
  the output.
- Scanlines:
  - flat RGBE (4 bytes per pixel),
  - old-style RLE: a pixel `(1,1,1,n)` repeats the previous pixel
    `n << shift` times, with `shift` growing by 8 for each consecutive repeat
    marker (Radiance `color.c` `oldreadcolrs`),
  - new-style RLE for widths 8..32767: the scanline starts `2 2 hi lo`
    (`hi<<8|lo` = width) and then has four channel passes of runs
    (`code > 128`: `code-128` copies of the next byte) and literals
    (`code < 128`: that many bytes).
- Output is tight RGBA8 rows, origin top-left, matching `Image`/`Canvas`.

The task brief described old-style RLE as `(2,2, hi,lo)`. In the Radiance
reference that encoding is the *new-style* header; the old-style repeat
marker is `(1,1,1,count)`. This module follows the reference (`oldreadcolrs`).

## Tone map

The linear radiance of a channel is `m * 2^(e-136)` (`m` = RGBE mantissa,
`e` = shared exponent). At unit exposure, with 8-bit output, that is
`out = min(m * 2^(e-128), 255)`, computed with integer shifts:

- `e >= 128`: `out = m << (e-128)`, clamped to 255 (any shift of 8 or more
  saturates);
- `e < 128`: `out = m >> (128-e)` (truncating), and 0 for shifts of 8 or more.

So `e = 128` keeps the mantissa, each extra exponent step doubles it, and
`e = 0` is black. No gamma is applied and highlights clip; alpha is always
255. This is deliberately simple and deterministic, as the task allows.

## Validation and limits

- Dimensions must be non-zero and at most 16_777_216 pixels in total (the
  same cap as the other decoders, 64 MiB as RGBA8). Both dimensions are
  capped individually before multiplying, so the product cannot overflow.
- Every byte read goes through `hdr_u8_at`, which fails with `Bad { at }`
  instead of trapping: truncated headers, resolution lines, scanline headers,
  runs and pixels are errors, never panics. `at` is the first missing or
  invalid byte offset.
- A header `2 2 hi lo` with `hi < 128` but a length different from the width
  is `Bad` (the reference decoder also errors). A `2 2` prefix with
  out-of-range width falls back to old-style decoding, as in the reference.
- New-style codes `0` (a literal of length zero) and a run or literal that
  would overrun the row are `Bad`; the reference decoder would loop or write
  past the row on code 0.
- Old-style runs are clamped to the remaining row (libvips does the same)
  instead of writing into the next row; `shift >= 64` is `Bad`; a repeat
  marker as the first pixel is `Bad`.
- `FORMAT=32-bit_rle_xyze` is rejected: no XYZ-to-RGB transform is done.
  A missing `FORMAT` line is accepted and assumed to be RGBE.
- `EXPOSURE` and the other header metadata are ignored: the tone map is a
  fixed unit exposure.

## Assumptions

- `Vec<u8>` index assignment (`v[i] = x`) and `Vec.new<u8>()` are supported,
  as used by `image.blood`, `tga.blood` and the other incubator decoders.
- Structs, bool fields, `!` on bool, tuple returns `(Vec<u8>, u64)` and the
  `try`/`catch` test pattern follow `ppm.blood`, `tga.blood` and `qoi.blood`.
- Bitwise operations are written on `u8`/`u64` values (`d[i] & 128`,
  `code & 127`), which `tga.blood` and `qoi.blood` already do.

## Tests

`hdr_tests.blood` covers a 1x1 flat pixel, a 2x1 flat pair (including an
exponent step), a new-style RLE row with both runs and a literal, an
old-style repeat, a bottom-up (`+Y`) row flip, a malformed header (wrong
magic, missing header terminator, unsupported FORMAT), truncated pixel data
and truncated RLE, zero dimensions, and malformed RLE (overlong run, repeat
with no previous pixel).

They were **not run**: this task forbids compiling or running Blood, so the
test file is unverified by the toolchain. Run them once the module is wired
into a package (`blood test`).

## Integration (not done here)

`Image.decode` in `src/image.blood` sniffs magic bytes. HDR would be added
there with a `#?RADIANCE`/`#?RGBE` branch calling `hdr_decode`, but this task
forbids editing existing files, so that hook is left for a follow-up that
also moves this module out of `incubator/`.
