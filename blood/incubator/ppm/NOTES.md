# Netpbm decoder (incubator)

Netpbm (PBM/PGM/PPM) decoding into the engine's `Image` type
(`src/image.blood`), written in Blood 0.0.19. It is self-contained: it only
uses `Image`, `Bad`, `Vec` and the standard integer methods, and it does not
edit or depend on any private helper of the image module.

## Files

| File | Lines | Contents |
| --- | --- | --- |
| `ppm.blood` | 261 | The decoder, namespace `cruor`. |
| `ppm_tests.blood` | 139 | `test` blocks with handcrafted ASCII and hex fixtures. |
| `NOTES.md` | this file | Decisions and assumptions. |

## Exported symbols

- `pub fn ppm_decode(data: [u8]) -> Image fails { Bad }` - the only public
  symbol. Everything else is `priv` and prefixed `ppm_`.

The two constants are `ppm_max_pixels` (16_777_216) and `ppm_max_val`
(65_535). They are lower-case so that every top-level symbol honours the
mandated `ppm_` prefix; the rest of the repo writes constants in
SCREAMING_SNAKE.

## Format coverage

- **P1** PBM ASCII: one `0`/`1` character per pixel; bits may be separated by
  whitespace or run together (`0` is white, `1` is black).
- **P4** PBM binary: rows packed MSB first and padded to a byte boundary; the
  padding bits are ignored.
- **P2** PGM ASCII and **P5** PGM binary: one gray sample per pixel,
  replicated into R, G and B.
- **P3** PPM ASCII and **P6** PPM binary: three samples (R, G, B) per pixel.
- Binary samples are one byte when `maxval <= 255` and two bytes
  (big-endian) when `maxval > 255`, as the Netpbm spec allows.
- Output is tight RGBA8 rows, origin top-left, alpha always 255 - the layout
  `Image` and `Canvas` share.
- Comments (`#` to the end of the line) and any of the six whitespace bytes
  (space, tab, LF, CR, VT, FF) are accepted wherever a header token starts,
  and between ASCII raster samples.

## Scaling

Every non-PBM sample is scaled from `0..maxval` to `0..255` as
`(v * 255 + maxval / 2) / maxval`, i.e. rounded to nearest. `v <= maxval` is
checked first, so the result always fits a byte. For the common exact cases
(`maxval` 255, 15, 3, 1) this matches the exact ratio.

## Validation and limits

- Magic must be `P` followed by `1`-`6`.
- Width and height must be non-zero and the image at most 16 Mi pixels
  (`ppm_max_pixels`); both dimensions are checked before multiplying, so the
  product cannot wrap u64.
- `maxval` must be in `1..=65535`.
- Every ASCII sample must be `<= maxval`; every binary sample is checked
  against `maxval` before scaling.
- Header tokens are parsed digit by digit; a token larger than 16 Mi is
  rejected before the running value could overflow u64.
- Every byte read is guarded by a length check, so truncated headers, ASCII
  rasters and binary rasters fail with `Bad { at }` instead of trapping. For
  truncation `at` is `data.len()`: the first missing byte. For invalid values
  it is the offset of the offending token (or the pixel/triple start for
  samples).
- Trailing bytes after a complete raster are ignored, as are extra ASCII
  tokens.

## Decisions

- **Binary raster start**: exactly one whitespace byte terminates a binary
  header; a CRLF pair counts as one line ending. Skipping all whitespace
  would corrupt rasters whose first sample byte happens to be whitespace
  (e.g. `0x0A`), so comments are only honoured before that byte. A `#`
  immediately after `maxval` is therefore rejected for P4/P5/P6.
- **Two-byte samples** are read big-endian, matching the spec.
- **P4 padding bits** in the last byte of each row are ignored.
- **Rounding** is to nearest rather than truncation (see above).

## Assumptions

- `Image` fields (`width`, `height`, `pixels`) are visible package-wide, as
  used by the other decoders (`png_dec.blood`, `bmp_dec.blood`, ...).
- `Vec.with_capacity`, slice indexing, tuple returns and `mut` parameter
  passing (`ppm_push(mut out, ...)`) work as used by `gif_dec.blood` and
  `raster.blood`.
- `u8` values compare with character literals (`data[0] == 'P'`), as in
  `qoi.blood`.
- `let` bindings are mutable, so loop indices and header fields are reassigned
  without `let mut`.

## Tests

`ppm_tests.blood` covers: P6 2x1 RGB, P5 grayscale, P3 ASCII, P2 ASCII, P1
bitmap bits (including bits run together), P4 binary bits with row padding,
comments in the header and raster, `maxval` 15 scaling, a 16-bit P5 sample,
bad magic, truncated input (header only, half a pixel, missing height, short
ASCII rasters, short P4 row) and invalid header values (zero dimension, zero
maxval, over the pixel cap, sample above maxval, missing binary separator).

They were **not run**: this task forbids compiling or running Blood, so the
test file is unverified by the toolchain. Run them once the module is wired
into a package (`blood test`). The fixtures were checked by decoding the hex
streams with an independent script outside the repository.

## Integration (not done here)

`Image.decode` in `src/image.blood` sniffs magic bytes; a `ppm_magic` branch
(`P1`-`P6`) calling `ppm_decode` would hook this in. This task forbids editing
existing files, so that hook is left for a follow-up that also moves the
module out of `incubator/`.
