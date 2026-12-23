# fonts-port: Rust `cruor-fonts` -> Blood

Namespace: **`cruor_fonts`** (the oracle crate is `cruor-fonts`; the lane package
is `cruor_fonts_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

Scope: the font engine that does not belong to a blocked dependency - the
**database/discovery** policy, the **shaping pipeline** around the shaper and
the **glyph rasterization** pipeline around the rasterizer - ported from
`crates/fonts`.

## What was ported

`FontDatabase` face registration and dedup (sampled content hash, face/byte
caps), `@font-face` alias registration with `unicode-range`, family-list
parsing (quotes, escapes, caps), generic-family expansion and the Chrome
fallbacks (`sans-serif`/`serif`/`monospace`/cursive/fantasy/emoji/math/
fangsong/system-ui), fontconfig substitution tables, alias scoring, last-resort
selection, per-glyph fallback scanning, fallback-chain construction and
caching, unshaped fallback-aware measurement with its per-face and
database-wide metric caches, text shaping segmentation/remapping, direction
guessing and direction runs, glyph-mask assembly (size/glyph-id validation,
em scale, pixel cap, coverage conversion), text-decoration geometry, the
persistent font-index file format and the identity digest.

The real OpenType work that the blocked libraries perform (parsing sfnt
tables, GSUB/GPOS shaping, outline rasterization) is represented by owned data
types and a native Blood implementation where the engine needs it:

| Boundary (blocked) | Blood stand-in |
|---|---|
| `fontdb::Database` | `FaceStore` (registered `FaceInfo` list + pinned generic names) |
| `fontdb::FaceInfo`/`ID`/`Source`/`Family`/`Stretch`/`Language` | `FaceInfo`, `FaceSource`, `Family`, `Stretch`; faces keyed by `u64`, language tag kept as the raw Windows LCID `u16` |
| `ttf-parser::Face` | `FaceTables` (metrics, advances, cmap, outlines, decoration tables) |
| `rustybuzz::shape` | `Font.shape_segment` (cmap + hmtx + direction; no GSUB/GPOS) |
| `ab_glyph` outline rasterization | `outline.blood` (flattening) + `raster.blood` (scanline coverage) |
| font bytes -> faces | `FontBlob` (bytes + already-parsed face metadata/tables) |

## File map

| Blood file | Ports |
|---|---|
| `types.blood` | `types.rs` (`FontStyle`, `FontRefInfo`, `FontMetrics`, `ShapedGlyph`, `ShapedRun`, `GlyphMask`) + `Stretch`/`Direction` stand-ins |
| `error.blood` | `error.rs` |
| `util.blood` | `db.rs` (`fnv1a_64`, `font_key_hash`, `style_cache_key`, `is_combining_mark`) + small conversions |
| `face.blood` | `db.rs`/`db/query.rs`/`db/load.rs` face metadata and the `fontdb` stand-in |
| `face_tables.blood` | parsed-face stand-in for the blocked parsers |
| `family.blood` | `db.rs` (generic lists, `fontconfig_substitute`, `chrome_substitute`, `parse_font_families`, `ensure_generic_fallback`, `ensure_chrome_default_fallback`, quoted-name marker) |
| `query.blood` | `db/query.rs` (`expand_families`, alias selection, `query_face`, `resolve_family_name`, `face_match_score`) |
| `database.blood` | `db.rs` (`FontDatabase`, aliases, loading, family names), `db/load.rs`, `db/fallback.rs` |
| `fallback.blood` | `db/query.rs` (`last_resort_face`, `scan_faces_for_char`, `find_fallback_face_for_char`, `find_covering_candidate`) |
| `fallback_chain.blood` | `db/query.rs` (`fallback_chain`, `cached_fallback_chain`) + `LastFallbackChain` |
| `identity.blood` | `db/load.rs` (`identity_sample`, `identity_digest`, file identity) |
| `font_tree.blood` | `db/font_cache.rs` (paths, `dedup_roots`, `cache_roots`, `fingerprint`, `standard_roots`, file classification) |
| `font_cache.blood` | `db/font_cache.rs` (`CRUORFNT2` reader/writer, `load`, `store`, `default_path`) |
| `font.blood` | `font.rs` (`Font`, size/metrics/glyph/measure, direction runs) |
| `shape.blood` | `db/shape.rs` (`font`, `font_by_ref`, `metrics`, `shape`, `rasterize_*`, `resolve`, decoration) + `font.rs` `shape`/`shape_segment` |
| `outline.blood` | outline geometry stand-in (flattening, bounds) |
| `raster.blood` | `font.rs` (`rasterize_glyph` assembly) + native scanline rasterizer |
| `measure.blood` | `db/shape_measure.rs`, `db/shape_metrics.rs` |

**Tests: 116 Blood `test` blocks** in the `*_tests.blood` files. They port the
pure oracle tests (`font.rs` metric/direction tests, `db/tests.rs`,
`db/tests_digest.rs`, `font_cache/tests.rs`) and the integration cases from
`tests/font_engine/*` and `tests/text_decoration_metrics.rs` that can be
expressed with synthetic faces.

## Ownership-model changes (forced by Blood)

- **No `Arc`, `Mutex` or `RwLock`.** Blood has no shared ownership here, so
  `Font` owns its byte data and a stable `data_id` replaces the `Arc` pointer
  in cache keys; the database's locks become plain fields (the engine is
  single-threaded in this lane). Cloning a `Font` copies its tables.
- **No process-wide system database.** `system_fallback_db()` is a
  `OnceLock` global in the oracle. Blood has no global mutable state, so the
  system database is an explicit parameter in the oracle design; this lane
  omits the delegation and documents the seam (`find_fallback_face_for_char`,
  `font_by_ref`, `system_ui_font`, `system_generic_font`).
- **No `usize`.** Counts, indices, byte lengths and `ShapedGlyph::font` are
  `u64`; `FaceInfo.id` is a `u64` (fontdb's opaque `ID`), and `face_key` is its
  decimal text.
- **No `&Node`-style views for heavy data.** `FaceInfo`/`FaceTables`/`Font`
  are returned by value; `Map`/`Vec` fields are cloned when a caller must keep
  the original.
- **No interior mutability.** Every mutating database operation takes
  `mut db: FontDatabase` and is called on the receiver.
- **Environment and filesystem metadata are host seams.** `default_path`
  takes the env values as arguments; `fingerprint` hashes `FontTreeEntry`
  values the caller collected; `load`/`store` use `std.sys.Fs` (tests use
  `std.sys.MemFs`). `load_font_file` and the system directory scan are host
  seams as well: reading bytes and turning them into faces crosses the blocked
  parser, and the walk is the host's; `load_system_faces(faces)`/`from_system(faces)`
  take the scanned result, and `cache_roots` hashes the roots it came from.

## API-shape changes

- `Result<T, FontError>` is kept where the oracle returns `Result`; `?` works
  on both `Option` and `Result` inside the matching function shape.
- `fontdb::Stretch` becomes the `Stretch` enum with `to_number`/`from_number`
  matching fontdb's 1..9 scale; `FontRefInfo.face_key` is `Option<str>`.
- `FontError` has no `@derive(Eq)` because `InvalidSize` carries an `f32`
  (Rust derives only `PartialEq`); `fmt::Display` becomes `describe` plus
  `impl std.Show`.
- `FontDatabase::default` becomes an inherent `default()`.
- Scores use `u32` instead of `i32` (every penalty is non-negative).
- The fallback cache key is a joined string instead of
  `(Vec<String>, u16, u8)` (no reliance on `Vec` hashing).
- `Font::eq` becomes `Font.same_as` (FaceTables has no `Eq`); `GlyphKeyHasher`
  is ported as a standalone hasher because Blood `Map`s do not take a custom
  hasher.

## Deliberate omissions (blocked or host-only)

1. **WOFF1/WOFF2 decoding** (`web.rs`, `woff1.rs`, `web/variable.rs`):
   WOFF2 is explicitly blocked; WOFF1 is web-font delivery, outside the
   DB/shaping/raster scope. `InvalidWebFont` is kept in `FontError` for the
   future lane.
2. **Real font parsing/shaping/rasterization** (ttf-parser, rustybuzz,
   ab_glyph): the boundary data types above stand in. Shaping has no
   ligatures, kerning or contextual forms; rasterization is a native
   scanline implementation, not ab_glyph.
3. **Bundled binary font assets** (`BUNDLED_FONTS` via `include_bytes!`):
   Blood has no `include_bytes!` and the blocked parser cannot read the TTFs;
   tests build synthetic faces instead.
4. **Raw-cmap cache** (`FaceCmapCache`, `cmap_range`, `raw_cmap_glyph`): it
   exists only to avoid a ttf-parser parse per candidate; `FaceTables` is
   already parsed.
5. **`language_ids.rs`**: it inverts fontdb's private `Language` resolver.
   The index stores the raw LCID `u16`, so no table is needed.
6. **Index temp-file rename**: `std.sys.Fs` exposes no rename, so `store`
   writes directly (a torn file is rejected by the reader).
7. **Exact fingerprint hash**: Rust hashes with `DefaultHasher`; this port
   uses the engine's FNV digest. The cache is never shared with the Rust
   engine (magic/version boundary).
8. **Integration tests needing DejaVu TTFs, installed system fonts, Chrome
   width measurements or `fc-match`** (`chrome_family_fallback.rs`,
   most of `font_engine/raster.rs`/`shaping.rs`/`em_scale.rs`,
   `subset_faces.rs`, `web_fonts.rs`): their byte-level or host-dependent
   assertions cannot run here; the parts that are engine policy are ported
   with synthetic faces.

## Test deviations (exact reasons)

1. `node id handle is four bytes`-style size assertions are absent: the font
   types contain `Map`/`Vec`/`str`, whose Blood sizes are not oracle values.
2. Tests asserting exact ab_glyph ink boxes are replaced by geometric
   invariants of the native rasterizer (full interior coverage, partial
   diagonal coverage, ink-box offsets).
3. Rust tests using `to_bits()` for f32 equality use a small epsilon in
   Blood.
4. Tests that load `assets/DejaVuSans.ttf` use synthetic `FaceTables` with
   small advances/cmaps; the policy under test (selection, cache, range,
   fallback) is independent of the face contents.
5. The `TTF_PARSE_COUNT` instrumentation test (`whitespace_never_scans...`)
   is represented by the control-character measurement test: controls never
   enter the face scan.

## Status

This lane has **not been compiled** with the Blood toolchain from this
session (the task forbids compiling or running Blood). Line counts honour the
400-line target and the 500-line hard cap, one file per responsibility.
