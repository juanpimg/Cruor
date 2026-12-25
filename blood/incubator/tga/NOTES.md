# tga: TGA decoding into `Image`

Decoder for Truevision Targa (TGA) byte streams, producing the engine's
`Image` (tight RGBA8 rows, origin top-left, the layout `Image` and `Canvas`
share).

## Files

- `tga.blood` - the module (namespace `cruor`).
- `tga_tests.blood` - `test` blocks with handcrafted hex fixtures; not run in
  this batch (no compilation).
- `NOTES.md` - this file.

## Exported symbols

- `tga_decode(data: [u8]) -> Image fails { Bad }`

Private helpers are all `tga_`-prefixed: `tga_u8_at`, `tga_le_u16`,
`tga_zero_rgba`, `tga_expand5`, `tga_dest`, `tga_store`,
`tga_opaque_if_unused_alpha`. They are self-contained (no reuse of
`image.blood`'s private helpers), matching the other incubator modules.

## Supported input

- Image types 2 and 10: uncompressed and RLE true-colour, 24- and 32-bit.
- Image types 1 and 9: uncompressed and RLE 8-bit colour-mapped, with
  15/16/24/32-bit palette entries.
- Both vertical origins (descriptor bit 5) and the right-to-left bit (bit 4).
- 32-bit alpha, with the TGA attribute-byte caveat below.

## Header validation

The 18-byte header must be complete. Width and height must be non-zero and
`width * height <= 16_777_216` (the same 16 Mi-pixel ceiling as the other
decoders, `tga_max_pixels`). The image type must be 1, 2, 9 or 10; mapped
images need a present colour map, 8-bit pixels and a non-zero map length;
true-colour images need 24- or 32-bit pixels. The image ID and colour map are
skipped by their declared sizes, and the pixel-data start must be inside the
stream. Every byte read goes through `tga_u8_at`, so truncation fails with
`Bad { at }` and never traps.

## Assumptions and limits

- 15/16-bit true-colour, grayscale (types 3/11) and interleaved TGA are
  rejected with `Bad`; they are outside the requested scope.
- A 32-bit pixel keeps its attribute byte when the descriptor's alpha-bit
  field is non-zero, or when at least one alpha byte is non-zero; otherwise
  all pixels become opaque (many writers leave the attribute byte at zero).
- 16-bit palette entries are opaque RGB555 (bits 0-4 blue, 5-9 green,
  10-14 red); the attribute bit is ignored. 24-bit entries are BGR, 32-bit
  entries are BGRA.
- Colour-map indices are validated against `[first, first + count)`, so an
  out-of-range index is `Bad`.
- RLE runs that would exceed the pixel count are `Bad`.

## Tests (not run)

Handcrafted hex fixtures: 2x2 24-bit bottom-up, 1x1 32-bit with alpha, RLE
raw + run packets top-down, 8-bit palette with 24-bit entries, 8-bit palette
with a 16-bit entry, bad ID length / truncated pixels / truncated RLE packet,
zero dimensions, palette index out of range, unsupported image type.

## Timebox

Written and reviewed in a single pass; no simplification was needed, and no
compilation or test run was performed (forbidden in this batch).
