# display-port: Rust `cruor-display` -> Blood

Namespace: **`cruor_display`** (the oracle crate is `cruor-display`; the lane
package is `cruor_display_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

## What was ported

The whole `crates/display` public surface: `Rect`/`NodeId`/`Namespace`
contracts, CSS value payloads, `RgbaImage`, `SpatialId`/`ClipId`/
`SpatialNode`/`ClipNode`, `DisplayItem` (+ `bounds`), `DisplayList` (+ caps,
interning, merging), hit testing (`RegionCollector`, `hit_test`,
`hit_test_all`, `find_link_at`) and `RasterScale` (+ `apply`).

All 19 Rust unit/integration tests are ported: 7 in `node_tests.blood`
(tests/nodes.rs), 4 in `hit_test_tests.blood` (hit_test.rs), 2 in
`item_tests.blood` (shadow_bounds_tests.rs), 5 in `scale_tests.blood`
(dpr_raster_scale_tests.rs) and 1 in `contract_tests.blood` (tests/contract.rs).

## Ownership-model changes (forced by Blood)

- **No `Arc`.** Rust shares `Gradient`, `RgbaImage`, `Vec<TextMaskRun>` and the
  mask bitmap through `Arc`. Blood has no hidden reference counts, so the port
  stores them by value and clones on `DisplayList::clone`. Value semantics are
  identical; only sharing cost differs. `MaskImage` is inlined as `RgbaImage`.
- **No unrefined type aliases.** Blood rejects `type X = T` without a `where`
  rule, so `ImageStore`/`BackgroundImages`/`MaskImage` are dropped; consumers
  spell `Map<NodeId, RgbaImage>`, `Map<str, RgbaImage>` and `RgbaImage`.
- **Keyword fields.** `Element::namespace` is declared `r#namespace` (the
  identifier `namespace` is a keyword).
- **`Arc::ptr_eq` cannot be expressed.** The Rust mask test asserts the bitmap
  is shared. The Blood test asserts the scaled group still carries an equal
  bitmap (`copied == mask`) instead; with owned values that is the strongest
  observable statement.
- **No `usize`.** Rust `usize`/`u32` index widths become `u64` everywhere
  (`SpatialId`, `ClipId` indices, caps, `NodeId::from_index`). `NodeId` keeps
  index identity only; the oracle's packed slot+generation handle is an arena
  detail no display operation reads.
- **Tuple structs become named-field structs.** `SpatialId(u32)` and
  `ClipId(u32)` are `{ index }` with `from_index`/`index` companions; `factor`
  on `RasterScale` stays private.
- **`&T` returns become owned `T` when `T: Copy`.** `spatial_node`,
  `clip_node` return `Option<SpatialNode>`/`Option<ClipNode>`, and
  `hit_test_all` returns `Vec<HitRegion>` instead of `Vec<&HitRegion>`.
- **Iterators.** `DisplayList::iter` returns a slice view `[DisplayItem]`
  (Rust returns `slice::Iter`). The `IntoIterator` impls are not expressible in
  Blood and are omitted; `items` is public, so `for item in list.items` works.
- **`extend_regions`** takes `Vec<HitRegion>` instead of
  `impl IntoIterator<Item = HitRegion>`.
- **`merge`** keeps the oracle's read-borrow parameter (`other: DisplayList`)
  and clones worker items instead of consuming them; Rust takes `other` by
  value to move the items.
- **Default constructors.** `Default::default()` call sites become
  `DisplayList.new()`, `RegionCollector.new()` and inherent
  `BorderRadii.default()` / `InterpolationSpace.default()` /
  `MixBlendMode.default()` / `LinearDirection.default()` /
  `BackgroundPosition.default()` / `BorderStyle.default()`.
- **`Document`** is a minimal index arena (`nodes: Vec<DocNode>`) reproducing
  the `node`/`parent`/`as_element`/`get_attribute` surface `find_link_at`
  reads; `node()` returns an owned `DocNode` clone.
- **Fixed arrays.** `sides.map(..)` becomes an explicit 4-element helper;
  matrix slicing is written element by element (Blood has no slice patterns).

## Not changed

- Enum variant names/shapes and struct field names match the oracle.
- Associated constants (`RasterScale.ONE`, `Radius.ZERO`, `Color.RED`, ...)
  survive as `const Type.NAME` declarations.
- `f32` geometry is kept exactly; Blood `std.Eq` for `f32` is used by the
  derives (no oracle test compares NaN payloads).
