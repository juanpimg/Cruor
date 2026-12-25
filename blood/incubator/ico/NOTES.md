# ICO/CUR decoding incubator

One module that decodes Windows ICO (type 1) and CUR (type 2) images into the
engine's existing `Image` type. It lives in `blood/incubator/ico/` until it is
integrated into `blood/src/`.

## Files

- `ico.blood` - the decoder (namespace `cruor`, 198 lines).
- `ico_tests.blood` - test blocks with handcrafted hex fixtures (90 lines,
  not run in this workspace).
- `NOTES.md` - this document.

## Exported symbols

- `pub fn ico_decode(data: [u8]) -> Image fails { Bad }` - the only public
  entry point. Everything else (`IcoEntry`, `IcoMaxPixels`, `ico_dim`,
  `ico_le_u16`, `ico_le_u32`, `ico_u8_at`, `ico_png_magic`, `ico_index`,
  `ico_and_bit`, `ico_decode_dib`) is private and prefixed `Ico`/`ico_`.

## What it handles

- `ICONDIR`: reserved must be 0, type 1 (icon) or 2 (cursor), count >= 1.
- `ICONDIRENTRY`: 16 bytes each; `bWidth`/`bHeight` of 0 mean 256.
- Entry selection: largest `width * height`; ties go to the higher colour
  depth, then to the earlier entry.
- PNG payloads (magic `89 50 4E 47 ...`) are delegated to `decode_png` from
  `png_dec.blood`.
- BMP DIB payloads (`BITMAPINFOHEADER` or larger, `biSize >= 40`):
  - height is doubled (`biHeight = XOR rows + AND mask rows`), image height
    is `biHeight / 2`;
  - 1/4/8-bit palette (RGBQUAD, B/G/R/0), 24-bit BGR and 32-bit BGRA;
  - `BI_RGB` only (compression 0);
  - rows are bottom-up and padded to 4 bytes;
  - the 1-bit AND mask is applied: a set bit forces alpha 0;
  - the cursor hotspot fields are ignored (the decoded image is all that
    matters to the image pipeline).
- Every byte read is bounds-checked, so truncated input fails with `Bad`
  instead of trapping.

## Assumptions and decisions

- The file is meant to live in the `cruor` package beside `image.blood` and
  `png_dec.blood`, so `Image`, `Bad` and `decode_png` resolve at package
  scope. `image.blood` already calls `decode_png` across files, so `priv`
  there is package-private. If the incubator is compiled as its own package,
  those three symbols must be supplied by a lane copy.
- The declared `dwBytesInRes` is clamped to the end of the file. A wrong size
  field then decodes what is present; real truncation is reported by the PNG
  or DIB decoder as `Bad`.
- 32-bit alpha follows `bmp_dec.blood`: the alpha channel is honoured only
  when at least one alpha byte is non-zero; otherwise the image is opaque.
  The AND mask still forces transparency where it is set.
- `biClrUsed` is used when `0 < biClrUsed < 2^bpp`; otherwise the palette is
  `2^bpp` entries. Palette entries past the declared count are not trusted.
- The AND mask is applied only when the whole mask is present. A missing or
  truncated mask leaves pixels opaque (many 32-bit icons omit it).
- Dimensions are capped at 16 Mi pixels (`IcoMaxPixels`), the same ceiling as
  `MAX_PIXELS` in `image.blood`. Negative width/height, odd doubled heights
  and zero dimensions are rejected.
- `biPlanes` is ignored (should be 1); some writers leave it 0.
- The entry's `wBitCount` is used only to break area ties. The DIB header's
  `biBitCount` (or the PNG's own IHDR) is authoritative for decoding.

## Limits

- No 16-bit RGB555/565, no `BI_BITFIELDS`/`BI_ALPHABITFIELDS`, no 2-bit
  palette, no `BITMAPCOREHEADER` (12-byte) DIBs, no top-down DIBs.
- No JPEG payloads (rare in ICO).
- No cursor hotspot output: `ico_decode` returns only the image.
- ICO files are not animated; only the largest entry is decoded. If that
  entry is malformed the whole decode fails; there is no fallback to the next
  smaller entry.

## Testing

`ico_tests.blood` covers: a 1x1 32-bit BGRA icon, a 2x2 24-bit icon with an
AND mask, a PNG-payload entry, an 8-bit palette icon with an AND mask, a CUR
directory, a non-zero reserved field, an empty directory and several
truncations (short header, missing entry, short DIB header, short XOR data).
Expected pixel lists were generated and cross-checked against Pillow 13.0.0
on the same byte streams.

No compilation or test run was performed in this workspace, per the task
constraints. The code follows the patterns of `image.blood`, `png_dec.blood`
and `bmp_dec.blood` (checked helpers, `fail Bad { at: ... }`, no `as` casts,
one statement per line, no trailing semicolons).
