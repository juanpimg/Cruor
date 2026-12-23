# raster-port: Rust `cruor-raster` -> Blood

Namespace: **`cruor_raster`** (the oracle crate is `cruor-raster`; the lane package
is `cruor_raster_port`). Files live at the lane root, like the other
`lanes/*-port` packages.

## What was ported

The `crates/raster` surface, one Blood file per Rust subsystem:

| Blood file | Ports |
|---|---|
| `contracts_geometry.blood` | `cruor-display` / `cruor-core` / `cruor-css` value contracts (Color, Rect, Length, Radius, BorderRadii) |
| `contracts_display.blood` | `cruor-display` contracts: BorderSide/BorderStyle, Gradient and its kinds, RgbaImage, MaskImage, FilterFunction, MixBlendMode, TextMaskRun, Spatial/Clip nodes, DisplayItem (+ `bounds`), DisplayList |
| `contracts_fonts.blood` | `cruor-fonts` contracts: GlyphMask, ShapedRun/Glyph, FontRefInfo, Font/FontDatabase and CSS family parsing |
| `deflate_tables.blood` | `deflate/tables.rs` |
| `deflate_lz77.blood` | `deflate/lz77.rs` (`BitWriter`, greedy LZ77 parse) |
| `deflate.blood` | `deflate.rs` (Adler-32, zlib wrappers, run encoder) |
| `inflate.blood` | `inflate.rs` (BitReader, stored/fixed blocks, zlib validation) |
| `png_encode.blood` | `png/encode.rs` (signature, CRC, Sub filter, chunk writer) |
| `png_region.blood` | `png/region.rs` (`PngRegionEncoder`) |
| `pixmap.blood` | `rasterizer/pixmap.rs` + `pixmap/buffer.rs` (Pixmap, pixels, exports, transforms) |
| `pixmap_buffer.blood` | `pixmap/buffer.rs` (fill_rect, coverage, blend_over) |
| `pixmap_clip.blood` | `pixmap/clip.rs` |
| `pixmap_borders.blood` | `pixmap/borders.rs` (bands, dash phases, mitred corners) |
| `pixmap_image.blood` | `pixmap/image.rs` (bilinear image draw, list markers) |
| `shapes_geometry.blood` | `shapes/geometry.rs` |
| `shapes_draw.blood` | `shapes/draw.rs` (rounded fills and border rings) |
| `shapes_effects.blood` | `shapes/draw.rs` (box shadow, rounded-group compositing) |
| `gradients_color.blood` | `gradients/color.rs` (sRGB/OKLab interpolation) |
| `gradients_stops.blood` | `gradients/stops.rs` (stop/hint resolution, geometry) |
| `gradients_draw.blood` | `gradients/draw.rs` (LUT + tile rasterization) |
| `blur_boxblur.blood` | `blur/boxblur.rs` |
| `blur_filters.blood` | `blur/filters.rs` (color filters, blend modes) |
| `blur_effects.blood` | `blur/effects.rs` (RGBA blur, drop shadow, composite, backdrop filter) |
| `mask.blood` | `rasterizer/mask.rs` |
| `config.blood` | `rasterizer/config.rs` (RenderConfig, RasterStats, culling) |
| `budget.blood` | `dispatch/budget.rs` (+ tests) |
| `dispatch.blood` | `dispatch.rs`, `dispatch/entry.rs`, `dispatch/nodes.rs` |
| `groups.blood` | offscreen group painters from `shapes/draw.rs`, `mask.rs`, `text/effects.rs`, `dispatch/entry.rs` |
| `text_cache.blood` | `rasterizer/text.rs`, `text/cache.rs` (mask entries, subpixel masks, shaping cache) |
| `text_mask_cache.blood` | `text/mask_cache.rs` (byte-budgeted LRU) |
| `text_bitmap.blood` | `text/cache.rs` (8x8 fallback glyphs, fallback drawing) |
| `text_paint.blood` | `pixmap/text.rs` (glyph-mask blending, shaped run entry points) |
| `tiles_grid.blood` | `tiles/grid.rs` (+ tests) |
| `tiles_hash.blood` | `tiles/hash.rs` (dual-lane stable hasher, item hashing) |
| `tiles_key.blood` | `tiles/key.rs` (TileKey, key builder, bleed analysis) |
| `tiles_cache.blood` | `tiles/cache.rs` (+ one test) |
| `tiles.blood` | `tiles/mod.rs` (`rasterize_with_tiles`) |
| `deflate_inflate_tests.blood` | `deflate/tests.rs` + `inflate.rs` tests |
| `png_tests.blood` | `png/tests.rs` (roundtrip-able subset) |
| `text_mask_tests.blood` | `text/cache.rs` + `text/mask_cache.rs` tests |
| `shapes_gradients_tests.blood` | `shapes/geometry.rs` + `gradients/stops.rs` tests |
| `rasterizer_tests.blood` | transform/composite subset of `rasterizer/tests.rs` |

## Ownership-model changes (forced by Blood)

- **No references, no `&mut`, no lifetimes.** Rust `&mut Pixmap`, `&[DisplayItem]`
  and `&mut TextCache` parameters become owned values with `mut` receivers.
  Mutation propagates through `mut` parameters, as in `lanes/core-port`.
- **No `Arc`/`Mutex`/`RefCell`/thread-locals.** Shaped runs, glyph masks and
  payloads are owned values; the process-wide mask cache becomes a
  `MaskCache` owned by the pass `TextCache`; the tile payload memo hashes
  content instead of `Arc` addresses. The Rust scratch buffers become local
  allocations (documented per file).
- **No `usize`.** Every index/count is `u64`; pixel rectangles use `i64`.
- **No `Option` niche / destructors.** `ShadowPermit`'s `Drop` becomes an
  explicit `release_shadow`; the caller always reaches it because the ported
  code returns only after the loop.
- **`HashMap`/`HashSet`/`BTreeMap` -> `Map`/`Set`.** LRU order is recovered by
  scanning `keys_view()` for the smallest use tick, the same strategy the Rust
  `TileCache` already used (`min_by_key`).
- **Iterators become `Vec`.** `TileGrid::iter`, `tiles_intersecting`,
  `dash_segments` and gradient resolutions return materialized `Vec`s.

## API-shape changes

- `Default::default()` becomes an inherent `.default()`.
- `impl Into<String>` parameters become `str`; `String` keys become `str`.
- `fmt::Debug` item hashing (tile keys) is replaced by explicit field hashing
  per enum variant, because Blood has no derived `Debug`.
- Closures passed to helpers (`resolve`, `channel`, `distance`, `fold`) become
  named functions or inline loops.
- `panic!`/`expect`/`unwrap` become `assert false` plus a fallback value, or
  `??`.

## Representation notes and deviations

- **Math intrinsics.** Blood exposes float math through `std.f32.*`; the port
  writes the readable method form (`.sqrt()`, `.pow()`, `.cbrt()`, `.sin()`,
  `.atan2()`) and NOTES marks them for a mechanical mapping when compiled
  (`gradients_color.blood`, `gradients_stops.blood`, `gradients_draw.blood`).
- **CRC-32** is byte-at-a-time over an on-the-fly table instead of
  slicing-by-8; the checksums are identical (`png_encode.blood`).
- **DEFLATE tables** are computed from the RFC formulas instead of baked
  `const fn` arrays; the emitted bit stream is identical.
- **The deflate LZ77 hash chains** are allocated per call instead of reused
  from a thread-local; the greedy parse and output bytes are unchanged.
- **The mask cache** interns faces by PostScript name instead of `Font`
  identity; two distinct files with equal metadata would share a slot (the
  Rust `FontIdentity` compares the bytes too). Documented for integration.
- **Text shaping and glyph rasterization** are contracts in
  `contracts_fonts.blood` (`FontDatabase.shape`, `Font.rasterize_glyph`); the
  lane ports the caches, subpixel masks, alpha LUTs and mask blending, which is
  the raster crate's own code. The font engine itself belongs to
  `lanes/fonts-port`.
- **Rotated text** entry points fall back to the bitmap path in
  `dispatch.blood`; the rotated mask blenders are ported in `text_paint.blood`
  and can be wired in when the font contracts land.
- **Parallel band rasterization** (`dispatch/parallel.rs`) is not ported:
  Blood's threading model is a package capability, not a library primitive.
  `rasterize_with_tiles` covers the damage-tracking layer.

## Tests

Rust test inventory: 85 `#[test]` functions (57 in `src/`, 28 in `tests/`).
Ported: the deflate/inflate roundtrips, PNG checksum/layout/roundtrip,
mask-cache LRU/idle/budget, subpixel buckets, gradient stop edge cases,
radial geometry, bilinear premultiplication, asymmetric radii, paint budget,
transform composition, source-over/multiply compositing, clip intersection and
tile-grid coverage. Not ported (documented): golden-image byte pins and
host-font-dependent text tests, `tests/parallel_raster_tests.rs` (threading),
and the wall-clock/benchmark assertions.
