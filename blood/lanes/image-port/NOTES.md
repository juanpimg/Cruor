# image-port: Rust `cruor-image` -> Blood

Namespace: **`cruor_image`** (the oracle crate is `cruor-image`; the lane package
is `cruor_image_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

This lane is a **partial** port of `crates/image` (20,026 Rust lines across
`src/` and `tests/`). It was written without compiling or running Blood (an
explicit constraint of the task), so the code is reviewed by hand only; the
final "does it compile" pass is still pending.

## What was ported

The decode-side core: the typed error surface, defensive limits, the decoded
image contract and EXIF orientation, format detection, CRC-32/Adler-32, EXIF
metadata, BMP, ICO/CUR, first-frame GIF, PNG, baseline JPEG, JPEG XL, WebP
(VP8L lossless, ALPH and the first animation frame), scaled decoding and the
`decode` dispatch.

| Blood file | Ports |
|---|---|
| `error.blood` | `error.rs` (`ImageError`, Display -> `describe` + `std.Show`) |
| `inflate_error.blood` | `inflate/constants.rs` (`InflateError`, `InflateLimits`, `adler32`) |
| `limits.blood` | `png/limits.rs` (`PngLimits`) |
| `format.blood` | `lib.rs` (`PNG_SIGNATURE`, `ImageFormat`, `detect_format`) |
| `rgba.blood` | `lib.rs` (`RgbaImage`, `rgba_len`, `apply_orientation`) |
| `crc32.blood` | `crc32.rs` |
| `exif.blood` | `exif.rs` (orientation, IFD1 thumbnail, TIFF readers) |
| `webp_container.blood` | `webp/container.rs` (chunk walk, `find_exif_chunk`) |
| `webp_bits.blood`, `webp_transform.blood`, `webp_pixels.blood`, `webp_lossless.blood`, `webp_alpha.blood`, `webp.blood` | `webp/{bitreader,transform,pixels,groups,animation,container}.rs` (VP8L lossless, ALPH, first animation frame), carried over from the engine's proven port |
| `webp_legacy.blood` | Internal bridge types for the carried-over WebP code (`Image`, `Bad`, `le_u32`, `tag_is`, `abs_i64`, `MAX_PIXELS`) |
| `bmp.blood`, `bmp_pixels.blood` | `bmp/mod.rs` (all header sizes, 1/4/8/16/24/32 bpp, bit fields, ICO DIB + AND mask) |
| `ico.blood` | `ico.rs` |
| `gif.blood`, `gif_frame.blood` | `gif.rs` (first frame, LZW, interlace, transparency) |
| `png.blood` | `png/{types,chunks,helpers}.rs` (header, palette, tRNS, geometry) |
| `png_decode.blood` | `png/decode.rs` (chunk walk, CRC, inflate, pass driver) |
| `png_render.blood` | `png/{context,passes}.rs` (pixel conversion, unfilter, Paeth) |
| `jpeg.blood` | `jpeg/{mod,frame,markers,decode}.rs` (baseline markers, SOF, DQT, DRI) |
| `jpeg_huffman.blood` | `jpeg/{huffman,constants}.rs` (bit reader, DHT, symbol decode) |
| `jpeg_scan.blood` | `jpeg/scan.rs` (MCUs, restarts, block decode, YCbCr output) |
| `jpeg_idct.blood` | `jpeg` IDCT |
| `jxl.blood` | `jxl.rs` (container, SizeHeader, uncompressed Modular payloads) |
| `scaled.blood` | `scaled.rs` (nearest resize/downsample, `decode_scaled`) |
| `decode.blood` | `lib.rs` (`AnimatedFrame`, `AnimatedImage`, `decode*`, `exif_orientation`, `exif_thumbnail`) |

All lane files are <= 500 lines (largest: `bmp.blood` at 327).

## Not ported (yet)

- **AVIF** (`avif.rs`): excluded by the task (blocked); `detect_format` still
  recognises it and `decode` returns `UnsupportedFormat`.
- **WebP**: VP8L lossless, ALPH alpha planes and the first animation frame are
  ported (carried over from the engine's proven port). **VP8 lossy** decoding
  (`vp8.rs`, `vp8_decoder/*`) is not ported: lossy payloads return a typed
  `ImageError.InvalidData`. The carried-over code keeps an internal `Image` /
  `Bad` bridge (`webp_legacy.blood`); the public `decode_webp` converts to
  `RgbaImage` / `ImageError`.
- **Animated GIF** (`gif_anim.rs`): `decode_animated` returns the single
  decoded frame with `loop_count: 1`.
- **Media** (audio/video): `media.rs`, `media/{audio,external,flac,fmp4,
  stream,stream_player,webm,webm/block,webm/ebml}.rs`.
- **Inflate internals**: the crate-local RFC 1950/1951 inflater and its
  streaming API (`StreamingInflater`, `inflate_*`). The PNG path calls
  Blood's `std.compress.deflate`; `InflateError`, `InflateLimits` and
  `adler32` are ported, but a std inflate error currently surfaces as a
  decompressed-size mismatch (`ImageError.InvalidData`), not
  `ImageError.Inflate`.
- **Progressive JPEG** (SOF2) and the reduced-IDCT / EXIF-thumbnail scaled
  JPEG path: baseline sequential only.
- **PNG scaled path** (sampling while unfiltering): `decode_scaled` decodes
  fully then samples; for PNG this yields the same nearest-neighbour pixels,
  just without the memory saving.
- **WebP/JPEG/JXL full fixture matrices** from `tests/`.

## Ownership-model changes (forced by Blood)

- **No `&` / `&mut`.** Borrowed returns become owned copies: `RgbaImage.as_rgba`
  -> `Vec<u8>`, `RgbaImage.row` -> `Option<Vec<u8>>`, `exif.thumbnail` ->
  `Option<Vec<u8>>`, WebP chunk payloads -> `Option<Vec<u8>>`. Structs holding
  borrows in Rust (`png::Context`, `jxl::BitReader`, `bmp::Reader`, RIFF chunk
  pairs) become explicit parameters, inout offsets, or `(start, len)` ranges.
- **No `usize`.** Counts, lengths and offsets are `u64` (`PngLimits` byte caps,
  palette indices, box sizes); image dimensions and pixel coordinates stay
  `u32` like the oracle.
- **Inout parameters.** Rust `&mut` locals/params map to Blood `mut` params
  (`mut index`, `mut offset`, `mut bit`, `mut dictionary`, ...), and every
  call site spells `mut`.
- **No closures or iterator chains.** Loops and explicit helpers replace
  `map`/`filter`/`collect`/`as_chunks`/`chunks`.
- **`Default::default()`** becomes an inherent `.default()`.
- **`fmt::Display`** becomes an inherent `describe` plus `impl std.Show`;
  `std::error::Error` has no counterpart and is omitted.
- **`impl From<InflateError> for ImageError`** becomes the constructor
  `image_error_from_inflate`.
- **Panics** are typed errors: every decoder returns `fails { ImageError }`;
  unreachable match arms use `fail` followed by a placeholder value.

## Representation notes

- `&'static str` payloads are plain `str`.
- Chunk fourccs stay `[u8; 4]` (`ImageError.InvalidChunk`, `CrcMismatch`).
- `Option<u8>` / `Option<[u8; 4]>` work as in the oracle; `Option` has no niche
  optimisation in Blood, so `Option<NodeId>`-style size assertions would need
  adjustment (no such assertion exists here).
- 16-bit PNG samples are narrowed to 8 bits by keeping the MSB; sub-byte gray
  is scaled, exactly as documented by the oracle.
- JPEG IDCT stays in `f64` (the oracle's exact, simple transform).

## Test deviations (exact reasons)

- **63 Blood `test` blocks vs 181 Rust `#[test]` functions.** The Rust count
  includes fixture-driven integration matrices (`tests/decode.rs`,
  `tests/media/*`, JPEG/WebP/GIF/EXIF fixtures). Binary fixtures were not
  copied into the lane; small synthetic PNG/JPEG/GIF/BMP/ICO inputs are
  embedded and generated independently (Python `zlib` for PNG).
- **Timing tests** (decode performance) are omitted: they need a clock
  capability and are environment-dependent.
- **JPEG fixture matrix** reduced to the 1x1 colour stream plus malformed and
  truncation cases; the Rust suite also covers 4:4:4/4:2:0/4:2:2/restart/
  odd-size/EXIF-orientation fixtures.
- **Progressive JPEG** is a typed `UnsupportedFeature` here; the Rust oracle
  decodes it.

## Verification status

- Not compiled, not run (task constraint). `blood test` / `blood build` for
  this lane are the next step before integrating it into `src/`.
