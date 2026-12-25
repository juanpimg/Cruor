# paint-port: Rust `cruor-paint` -> Blood

Namespace: **`cruor_paint`** (the oracle crate is `cruor-paint`; the lane package is
`cruor_paint_port`). Files live at the lane root, like the other `lanes/*`
packages.

Status: the pure core of the crate and the painter's decision/traversal
infrastructure are ported; the display-list emitters that walk the full
layout/display/raster stack are not (see "Not ported" below). Nothing was
compiled or run: the lane has no Blood toolchain invocation by instruction.

## What was ported

| Blood file | Ports |
|---|---|
| `geometry.blood` | `Rect` + `EdgeSizes`/`Dimensions` (cruor-core geometry used by paint) |
| `background_values.blood` | CSS background value contracts (`Length`, repeat/size/position/origin/clip/attachment) |
| `background_values_parse.blood` | the CSS parser subset the background tests need (`Length::parse`, repeat/size/position) |
| `css_values.blood` | `Color`, `BorderStyle`, `Radius`/`BorderRadii`, `FilterFunction`, `MixBlendMode`, `Overflow`, `Visibility`, `Position`, `FontStyle`, `ListStyleType`, `TextDecoration`, `MaskLayer`, `BoxShadow`, gradient family |
| `image.blood` | `RgbaImage` contract (cruor-image) |
| `node_id.blood` | `NodeId` identity contract (cruor-core) |
| `document.blood` | minimal DOM arena for `collect_style_text` |
| `spatial.blood` | `SpatialId`/`ClipId`/`SpatialNode`/`ClipNode` (cruor-display) |
| `display_item.blood` | `BorderSide`, `MarkerKind`, `TextMaskRun`, `DisplayItem` subset + `bounds` |
| `display_list.blood` | `DisplayList` append/intern/take-from/reserve |
| `hit_test.blood` | `HitKind`, `HitRegion`, `RegionCollector` (clip stack, record, take) |
| `layout_box.blood` | `BoxType` + `LayoutBox` fields paint reads |
| `computed_style.blood` | `ComputedStyle` subset, `Transform`, `TransformOrigin` |
| `background.blood` | `background.rs` in full: origin/clip boxes, tile sizing, per-axis planning (repeat/no-repeat/round/space), cartesian tiles, viewport attachment |
| `background_tests.blood` | all 14 tests of `background/tests.rs` |
| `style.blood` | `style.rs`: `MAX_STYLE_TEXT_BYTES`, `collect_style_text`, `collect_text_content`, boundary truncation |
| `style_tests.blood` | 3 of the 4 `style.rs` tests |
| `painter_core.blood` | `painter.rs`: `CanvasBackground`, `PaintSkip`, `Phase`, `phase`, `scaled`, `own_background_clip`, `is_hidden`, `effective_hidden`, `items_bounds`, depth caps, `IMAGE_PLACEHOLDER` |
| `painter_effects.blood` | `painter/effects.rs`: `TreePaintFlags`, `tree_paint_flags`, `overflow_rounded_clip`, `MAX_TEXT_MASK_COLLECTORS`, `collect_text_mask_runs`, `has_effects`, `effect_padding`, `inline_filtered_solid` |
| `filter_contract.blood` | the `filter_solid_color`/`apply_color_filter` math `inline_filtered_solid` calls (owned by cruor-raster) |
| `painter_stacking_index.blood` | `painter/stacking.rs`: `ContextBuckets`, `StackingIndex`, `index_stacking_contexts`, phase-ordered children |
| `painter_hit_regions.blood` | `painter/hit_regions.rs`: `PaintResources` subset and every push/pop group helper |
| `painter_masks.blood` | `painter/masks.rs`: `mask_dimensions`, `composite_source_over`, `composite_mask_bitmap`, `mask_bitmap_for_box` (image layers) |
| `painter_parallel.blood` | `painter/parallel.rs`: worker caps, `default_parallel_threads`, `worker_count`, `chunk_len` |
| `painter_display_list.blood` | `painter/display_list.rs`: `first_body_box`, `canvas_background` |
| `painter_contract_tests.blood` | new contract tests for the ported painter helpers (the oracle covers them only through the integration suite) |

**Tests: 27 Blood `test` blocks** - 17 exact ports of Rust `#[test]`s (14 in
`background_tests.blood`, 3 in `style_tests.blood`) plus 10 new contract tests
for `scaled`, effective visibility, canvas propagation, stacking bucketing,
mask dimensions, source-over compositing, a color filter and item bounds.
The crate's remaining tests are integration tests
(`crates/paint/tests/*`) that build an HTML document, lay it out, rasterize it
and compare pixels; they need the html, layout, fonts, raster and webview lanes
plus a PNG oracle, so they are not portable in this standalone lane.

## Not ported (pipeline-dependent)

These oracle files drive the full painting pipeline and depend on sibling
lanes' contracts; porting them here would mean re-porting layout, CSS and
raster:

- `painter/backgrounds.rs` (background/border emitters, gradients),
- `painter/blocks.rs` (block backgrounds and floats),
- `painter/inline.rs` (inline content, text runs, decorations, markers),
- `painter/text.rs` (glyph runs, decoration geometry, list markers),
- `painter/images.rs` (replaced elements, background images),
- `painter/forms.rs` + `painter/forms/input.rs` (form controls),
- `painter/stacking.rs::paint_stacking_context` (the phase driver that calls
  all of the above),
- `painter/display_list.rs` builders (`build_display_list*`),
- `painter/parallel.rs::run_parallel_paint` (needs a Scheduler capability),
- `painter/masks.rs::gradient_mask_bitmap` (needs the gradient rasterizer),
- `lib.rs` re-export surface and its 4 tests (they run the whole pipeline).

The supporting contracts those files need (`LayoutBox` painting flags,
`DisplayItem` variants beyond the subset, `Rasterizer`, `FontDatabase`) are
declared only as far as the ported files use them.

## Ownership-model changes (forced by Blood)

- **No references.** Every `&LayoutBox`, `&mut DisplayList`,
  `&PaintResources` becomes an owned parameter; mutation is expressed with
  `mut` parameters (`mut list`, `mut resources`), and helpers that Rust shares
  through `RefCell` return the updated owner.
- **No interior mutability.** `PaintResources.regions` is an owned
  `Option<RegionCollector>` instead of `RefCell<RegionCollector>`;
  `text_mask_collectors` is a plain `u64` instead of `AtomicUsize` (a paint
  pass is single-threaded in this lane).
- **No `Arc`.** `Arc<Vec<TextMaskRun>>` and `Arc<RgbaImage>` are stored by
  value; `Arc<ComputedStyle>` is `Option<ComputedStyle>`. Value semantics are
  identical, sharing cost is not.
- **No raw pointers.** `index_stacking_contexts` keys contexts by a pre-order
  `u64` box index instead of `*const LayoutBox as usize`; boxes are kept in a
  flat `Vec<LayoutBox>`.
- **No `usize`.** Every `usize` index/count is `u64` (tile caps, depths, worker
  counts, style-text bytes, image dimensions stay `u32` where the oracle is
  `u32`).
- **No closures.** `plan_axis`'s `intersects_clip` closure, the `shrink`
  closure and the gradient `resolve` closure become private functions.
- **No shared mutable background map.** `Map<str, RgbaImage>` is passed by
  value and cloned where the oracle borrows it (`backgrounds.get(url)`).

## API-shape changes

- Iterators become `Vec`: `origins`, tile lists and `context_children`
  return owned vectors (the oracle already collects most of them).
- `Option::as_ref`/`map_or` become `match` on a cloned `Option`.
- `Default::default()` becomes an inherent `.default()` (`Rect`,
  `BorderRadii`, `TreePaintFlags`, `ContextBuckets`, `MixBlendMode`, ...).
- `impl Into<String>` parameters become `str`.
- `assert!`/`assert_eq!` become `assert`; float comparisons keep the oracle's
  exact expected values or its explicit tolerances.
- Saturating float-to-int casts (`as i64` in Rust) are reproduced by
  `saturating_i64` in `background.blood`, because the Rust cast saturates.

## Test deviations (exact reasons)

1. `style.rs::test_resolve_embedded_styles_applies_author_css`: omitted; it
   needs the CSS cascade (`cruor_css::resolve_document_styles`), which is the
   CSS lane. `collect_style_text` itself is covered exactly.
2. No integration test from `crates/paint/tests` is ported: each one needs the
   html/layout/fonts/raster stack and compares rasterized pixels.
3. The background tests use local `parse` helpers (`BackgroundPosition`,
   `BackgroundSize`, `BackgroundRepeat`) that mirror the oracle parser for the
   values the tests pass; the full parser is in the CSS lane.

## Representation notes

- `Color` keeps `u8` channels; `f32` geometry is kept exactly (Blood `Eq` for
  `f32` is used by the derives, as in the display lane).
- `DisplayItem` keeps the oracle variant names and payload field names for the
  subset paint constructs; recursive groups (`EffectGroup`, `OpacityGroup`)
  stay recursive enums, as in the display lane.
- `TextDecoration` is a small bit set with `has`/`is_none` companions because
  Blood has no external bitflags crate.
- `filter_solid_color` is a port of the raster crate's helper (the paint crate
  calls it); it lives here only so `inline_filtered_solid` stays testable
  standalone. It belongs to the raster lane's surface.
