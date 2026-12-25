# layout-port: Rust `cruor-layout` -> Blood

Namespace: **`cruor_layout`** (the oracle crate is `cruor-layout`; the lane package
is `cruor_lane_layout_port`). Files live at the lane root, like the other
`blood/lanes/*` packages: 53 Blood modules plus `package.blood`, 9,230 lines,
264 `test` blocks.

The lane is a **slice** of the integrated engine: `Dom`, `Style`,
`compute_all`/`compute_all_vp`, `Viewport`, `Resources` and the font
measurement functions (`text_width_face`, `text_ascent_face`, ...) are contract
modules ported by their own lanes (core, css/style, fonts) or already present in
`src/`. Every layout file uses them unqualified, exactly like the integrated
`src/layout*.blood` files.

No compilation was run for this port: the brief forbids it. The 264 `test`
blocks are written but not executed.

## What was ported

| Blood file | Ports |
|---|---|
| `layout.blood` | `lib.rs` (`Layout` arena, `NO_BOX`, `layout`/`layout_vp`/`layout_res` entry points, tree helpers) |
| `block.blood` | `block/core.rs`, `block/margin.rs` (margin collapsing, block flow), `<pre>`, list markers |
| `inline.blood` | `inline/*` (tokenization, whitespace collapsing, inline element groups, line builder) |
| `inline_block.blood` | `block/width.rs` (shrink-to-fit metrics for inline-block) |
| `flex.blood` | `flex.rs`, `flex/layout.rs` (row/column, grow, justify, align, gap) |
| `table.blood` | `table.rs` (rows, cells, colspan/rowspan, caption) |
| `position.blood` | `block/positioning.rs`, `block/absolute.rs` (relative offsets, absolute placement) |
| `replaced.blood` | `tree_builder/broken_image.rs`, replaced sizing (`<img>`) |
| `box_tree.blood` | `box_tree.rs` (`BoxKind` classification, `is_block`/`is_inline`/`is_atomic_inline`/`is_table_part`, anonymous style) |
| `box_tree_fixups.blood` | `tree_builder/fixups.rs` (CSS 2.2 §9.2.1.1 anonymous blocks, CSS 2.1 §17.2.1 table fix-ups) |
| `box_builder.blood` | `tree_builder.rs`, `tree_builder/box_for_node.rs` (DOM + styles -> box tree, depth cap 256) |
| `intrinsic.blood` | `block/intrinsic.rs` (min/max-content widths, CSS 2.2 §10.3.5) |
| `height.blood` | `block/height.rs`, `block/margin.rs` (CSS 2.2 §10.6 used height, §8.3.1 collapsing) |
| `width.blood` | `block/width.rs` (CSS 2.2 §10.3.3 equation, §10.4 min/max, shrink-to-fit) |
| `floats.blood` | `block/floats.rs`, `inline/float_flow.rs` (placement, `clear`, exclusions, float extent) |
| `sticky.blood` | `block/positioning.rs` sticky model + CSS Position 3 §3.4 clamping |
| `grid.blood` | `grid.rs`, `grid/tracks.rs` (track parsing and sizing) |
| `grid_placement.blood` | `grid/placement.rs` (CSS Grid §8.5 auto-placement) |
| `flex_algorithm.blood` | `flex/lines.rs`, `flex/minimum.rs`, `flex/helpers.rs` (`resolve_flexible_lengths`, justify) |
| `table_columns.blood` | `table/columns.rs` (CSS 2.1 §17.5.2 auto/fixed column widths) |
| `table_borders.blood` | `table/borders.rs` (CSS 2.1 §17.6.2 conflict resolution) |
| `ifc.blood` | `inline/baseline.rs` (CSS 2.2 §10.8.1 half-leading, vertical-align, anchors) |
| `line_breaking.blood` | `inline/line_breaking.rs` (soft wrap search, line trimming, long-word chunking) |
| `bidi.blood` | `bidi.rs` (simplified UAX #9) |
| `calc.blood` | `calc.rs` + `cruor_css::calc` evaluation |
| `columns.blood` | multi-column balancing (CSS Multi-column 1 §5-§7); no direct Rust layout file |
| `clip.blood` | rectangular overflow clip stack (layout/paint contract; shared with `incubator/clip`) |
| `text_cache.blood` | `text_cache.rs` (measurement memo; the hasher is Blood's `Map`) |
| `quirks.blood` | `quirks.rs` (quirks-mode first-block top margin) |
| `layout_tests.blood`, `layout_adv_tests.blood`, `layout_units_tests.blood`, `layout_metrics_tests.blood` | layout integration tests ported from the Rust test modules (metrics: only the pure, no-I/O tests) |
| `*_tests.blood` for every new module | unit tests of the Rust modules, ported case by case |

## What is not ported (and why)

- **Parallel layout** (`block/parallel.rs`, `tree_builder/parallel.rs`,
  `tree_builder/cache.rs`): performance only; the Blood engine has no
  parallel layout.
- **Intrinsic memo** (`block/intrinsic_memo.rs`): a pass cache; the port
  recomputes. Observable results are the same.
- **Full `lib.rs` API** (`layout_document`, `LayoutOptions`, incremental
  entry points): the lane keeps the simplified `layout*` entry points of the
  existing Blood engine.
- **`inline/format_line`, `inline/inline_boxes`, `inline/plain_wrap`,
  `inline/text`, `inline/token*`**: the existing `inline.blood` is a
  simplified port of the whole inline pipeline; only the line-breaking helpers
  were split out into `line_breaking.blood`.
- **`table/advanced.rs` and `table/legacy*`**: the legacy table path is not
  ported; the current `table.blood` keeps the simplified grid, and
  `table_columns.blood` / `table_borders.blood` add the auto/fixed sizing and
  border-collapse algorithms.
- **`grid/geometry.rs`, `grid/names.rs`, `grid/position.rs`**: named lines and
  content-distribution geometry are not ported; `grid.blood` covers track
  sizing and `grid_placement.blood` covers placement.
- **`flex/item_pass.rs` and the rest of `flex/helpers.rs`**: the numeric core
  (line grouping, automatic minimum, flexible lengths, justify) is ported;
  item layout stays in `flex.blood`.
- **`tree_builder/contents.rs`**: `display: contents` is not modelled by the
  Blood computed style, so there is nothing to hoist.
- **`tree_builder/replaced_size.rs`**: replaced sizes come from `Resources` /
  the caller (`box_builder` takes an explicit map).
- **`text.rs` and the measurer**: font metrics live in the fonts lane.
- Tests that need the file system, image decoding, PNG encoding or the canvas
  (the page-loading tests of `layout_metrics_tests`) are not copied: they test
  the whole engine, not the layout crate alone.

## Integration gaps (style/dom contract)

The Blood computed style is a subset of `cruor_css::ComputedStyle`. These
properties have no Blood field yet, so the modules that need them are algorithm
ports with explicit inputs, not wired into `layout()`:

- `float`, `clear` -> `floats.blood` takes a `FloatSide`/`ClearSide`.
- `vertical-align` -> `ifc.blood` defines `VerticalAlign`.
- `display: grid` -> `grid.blood`/`grid_placement.blood` are pure functions.
- `position: sticky` -> `sticky.blood` takes a constraint rectangle.
- `min-height`, `max-height`, `box-sizing` -> `height.blood` exposes
  `clamp_height`; `width.blood` assumes resolved content-box lengths.
- `border-spacing`, `border-collapse`, `table-layout` -> `table_columns`/
  `table_borders` take them as parameters.
- `flex-wrap`, `flex-shrink`, `flex-basis`, `order`, `align-self` ->
  `flex_algorithm.blood` takes them as plain Vecs.
- `direction`, `unicode-bidi`, `overflow` -> bidi and clip take explicit inputs.

`Dom` also does not expose the document's quirks mode, so
`drop_first_block_top_margin` takes `quirks: bool`.

## Ownership-model changes (forced by Blood)

- **No references.** Rust returns `&LayoutBox` / `&mut LayoutBox` and mutates
  `&mut f32` accumulators. Blood owns values: the box tree is `BoxNode` with an
  owned `children: Vec<BoxNode>`, the layout arena is flat (`Vec<LayoutBox>` +
  index), and accumulators are returned as tuples (`intr_collect` returns
  `(min, max)`).
- **No `Arc<ComputedStyle>`.** `Style` is `@derive(Copy)` and stored by value;
  anonymous boxes derive a reduced style with `anonymous_style_from`.
- **No interior mutability.** Nothing needed `Rc`/`RefCell`: the arena already
  owns the boxes, so `mut` parameters carry all mutation.
- **No `HashMap`/`HashSet`.** `Map`/`Set` are used (`TextCache`, replaced
  sizes, bidi classes ...).
- **No `usize`/`f32` geometry.** Counts and coordinates are `u64`, margins and
  offsets that can be negative are `i64`. Integer division replaces f32
  fractions; shares use an exact remainder distribution.

## API-shape changes

- Rust `BoxType(NodeId)` payloads become a payload-free `BoxKind` plus a
  `node: u64` field; generated boxes use `NO_PARENT`.
- The Rust box-tree `LayoutBox` would collide with the lane's arena
  `LayoutBox`, so the tree node is named `BoxNode`.
- `Option<NodeId>` in the arena API is a `NO_BOX`/`NO_PARENT` sentinel, as in
  the rest of the Blood engine.
- Rust iterators (`children.iter()`, `VecDeque`) become `Vec` loops.
- Enums the computed style does not model (`VerticalAlign`, `FloatSide`,
  `ClearSide`, `WritingDirection`, `SoftWrapKind`, `LineTokenKind`) are local
  to the lane.
- `Default::default()` becomes an inherent `.default()` / `.new()`.
- `panic!`/`expect`/`unwrap` become `??` fallbacks or plain branches.

## Representation notes

- **Flat arena vs recursive tree.** The existing layout files use a flat
  `Layout { boxes, root }`; the newly ported box-tree/intrinsic/quirks code uses
  the recursive `BoxNode`, like the Rust oracle. Both models coexist in the
  lane; `NOTES` marks the boundary.
- **Grid occupancy** is `Vec<Vec<bool>>` (Rust packs one bit per cell in
  `Vec<Vec<u64>>`): same asymptotics, 8x memory, much simpler indexing.
- **Table percentages** are `0-100` integers, not f32 fractions; the table
  width formula uses integer division instead of f32.
- **Sticky without scrolling** is exactly relative positioning (the oracle's
  model); `sticky_clamp_axis` is the scroll-aware extension.
- **Float placement** is pure margin-box geometry; the caller lays out the
  float's subtree (the oracle does it inside `place_float`).
- **Text cache** keeps the memo and its hit/miss counters; the FxHash hasher
  itself has no Blood counterpart because `Map` owns hashing.
- The lane's `layout.blood`, `layout_tests.blood`, `layout_adv_tests.blood`
  and `layout_units_tests.blood` differ from their integrated `src/` copies
  only by the namespace declaration (`cruor_layout` here, `cruor` there) and
  the lane's package context.

## Test deviations (exact reasons)

1. Rust `assert_eq!` on f32 with tolerance becomes exact `u64` equality on the
   integer port; where rounding differs (margin auto halves, column shares)
   the expected value is the documented integer division.
2. Performance tests are omitted: grid placement probe counts (thread-local
   counter), deep-tree wall-clock assertions, and memo hit-ratio tuning.
3. The page-loading tests of `layout_metrics_tests` are not copied: they lay out real pages with images
   through the file system, PNG encoder and canvas.
4. Grid/columns/clip/calc/bidi tests copied from `src/` were already Blood
   ports; their original NOTES (in the integrated engine) still apply.
5. No test was executed (no Blood compile in this run); counts are static.
6. The oracle has 392 `#[test]` functions in `crates/layout` (src + tests);
   the Blood lane has 264 `test` blocks. The `crates/layout/tests/*`
   integration suites (adversarial_harness, arc_style, aspect_ratio,
   bfc_conformance, bidi_tests, block_in_inline, broken_image, calc,
   container_queries, deep_tree, dialog, flex, float_budget, float_clear,
   floats, floats_flow_root, float_tables, fonts_integration, grid,
   ifc_adversarial_tests, ifc_conformance2, ifc_tests, inline_block,
   inline_floats, layout_dump, overflow, overflow_axes,
   parallel_layout_tests, positioning, proptest_layout, pseudo_elements,
   quirks_margin, replaced, tables, text_overflow_tests, typography_sticky,
   whitespace_intrinsic) build a document and assert the whole layout, so
   they cannot run standalone in this lane; some are partially mirrored by
   the unit test files, none is a one-to-one port.
