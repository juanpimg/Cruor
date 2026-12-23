# QOI decoder (incubator)

QOI ("Quite OK Image") decoding into the engine's `Image` type
(`src/image.blood`), written in Blood 0.0.19. It is self-contained: it only
uses `Image`, `Bad`, `Vec` and the standard integer methods, and it does not
edit or depend on any private helper of the image module.

## Files

| File | Lines | Contents |
| --- | --- | --- |
| `qoi.blood` | 141 | The decoder, namespace `cruor`. |
| `qoi_tests.blood` | 99 | `test` blocks with handcrafted hex fixtures. |
| `NOTES.md` | this file | Decisions and assumptions. |

## Exported symbols

- `pub fn qoi_decode(data: [u8]) -> Image fails { Bad }` - the only public
  symbol. Everything else is `priv` and prefixed `qoi_`.

The three constants are `qoi_header_size` (14), `qoi_end_size` (8) and
`qoi_max_pixels` (16_777_216). They are lower-case so that every top-level
symbol honours the mandated `qoi_` prefix; the rest of the repo writes
constants in SCREAMING_SNAKE.

## Format coverage

- Header: `qoif` magic, width and height as big-endian u32, channels, and
  colorspace.
- Chunks: `INDEX` (0x00-0x3F), `DIFF` (0x40-0x7F), `LUMA` (0x80-0xBF),
  `RUN` (0xC0-0xFD), `RGB` (0xFE) and `RGBA` (0xFF).
- 64-entry index of previous pixels, packed as RGBA in a `u32`.
- Previous pixel starts as opaque black `(0, 0, 0, 255)`, so `RGB` inherits
  alpha 255 until an `RGBA` chunk changes it.
- Output is tight RGBA8 rows, origin top-left, matching `Image`/`Canvas`.
  `channels` is validated (3 or 4) but, as in the reference decoder, it does
  not mask alpha: `RGB` inherits alpha and `RGBA` always sets it.

## Validation and limits

- Fewer than 14 header bytes, wrong magic, zero width or height, channels
  other than 3 or 4, colorspace other than 0 or 1, or more than
  16_777_216 pixels all fail with `Bad`.
- Every byte read goes through `qoi_u8_at`, which fails with `Bad { at }`
  instead of trapping, so truncated headers, chunks and end markers are
  errors, never panics. `at` is the first missing or invalid byte offset.
- The 8-byte end marker (seven `0x00`, one `0x01`) is required after the last
  pixel. Trailing bytes after the marker are ignored. Decoding is driven by
  the pixel count, as in the reference decoder, so a marker placed too early
  is not detected as such (it would be read as ordinary chunks).
- A `RUN` that overshoots the last row is clamped to the remaining pixels.
- Dimension multiplication is done in u64: two u32 values cannot overflow it.

## Assumptions

- `Vec<u32>` and `Vec<u8>` index assignment (`v[i] = x`) are supported, as
  used by `raster.blood` and `webp_transform.blood`.
- Bitwise operations are written on u64/u32 values (`op >> 4`, `px << 24`),
  which the existing decoders use.
- Signed deltas are never computed as signed values: each delta is biased by
  256 and reduced modulo 256, so `(v + delta) % 256` is always defined.

## Tests

`qoi_tests.blood` covers a 1x1 RGB image, a 2x2 image completed by a `RUN`,
an `INDEX` reuse (the RGBA pixel hashes to slot 14), `DIFF` + `LUMA` deltas
followed by another `RUN`, invalid magic, truncated input (mid-chunk and
header-only) and zero dimensions. Fixtures and the biased-delta arithmetic
were checked against an independent implementation of the QOI spec outside
the repository.

They were **not run**: this task forbids compiling or running Blood, so the
test file is unverified by the toolchain. Run them once the module is wired
into a package (`blood test`).

## Integration (not done here)

`Image.decode` in `src/image.blood` sniffs magic bytes. QOI would be added
there with a `qoi_magic` branch (`q` `o` `i` `f`) calling `qoi_decode`, but
this task forbids editing existing files, so that hook is left for a follow-up
that also moves this module out of `incubator/`.
