# svg-port: Rust `cruor-svg` -> Blood

Namespace: **`cruor_svg`** (the oracle crate is `cruor-svg`; the lane package is
`cruor_svg_port`). Files live at the lane root, like the other
`blood/lanes/*` packages. The lane has no package dependencies: the XML, CSS,
path, colour, gradient, pattern and raster layers are self-contained, and the
two workspace dependencies of the oracle (`cruor-fonts`, `cruor-image`) are
replaced by local contracts (`fonts.blood`, the `RgbaImage` contract in
`lib.blood`).

Rust oracle: `crates/svg` (42 files, ~9.9k lines in `src/` plus ~3.1k lines of
integration tests in `tests/`). The whole `src/` surface is ported, and every
one of the 44 Rust unit tests in `src/` is ported 1:1 with the same cases and
expected values, except where a deviation is documented below.

## Source map

| Blood file(s) | Rust source |
|---|---|
| `lib.blood` | `src/lib.rs` (facade, `Limits`, `SvgOptions`, `SvgImage`, `SvgError`, entry points, output-size resolution) |
| `xml.blood`, `xml_access.blood`, `xml_tests.blood` | `src/xml.rs` (+ its `mod tests`) |
| `color.blood`, `color_names.blood`, `color_tests.blood` | `src/color.rs` (+ tests) |
| `css_model.blood`, `css_parser.blood`, `css_cascade.blood`, `css_tests.blood` | `src/css/{model,parser,cascade,tests}.rs` |
| `document_model.blood` | `src/document/model.rs` |
| `document_builder.blood` | `src/document.rs` (`Builder`, `GroupBboxFrame`) and `src/document/builder.rs` |
| `document_build.blood` | `src/document/build.rs` |
| `document_parse.blood` | `src/document/parse.rs` |
| `document_style.blood` | `src/document/style.rs` |
| `document_shapes.blood` | `src/document/shapes.rs` |
| `document_text.blood` | `src/document/text.rs` |
| `document_visit.blood` | `src/document/visit.rs` |
| `document_effects.blood` | `src/document/effects.rs` |
| `document_paint.blood` | `src/document/paint.rs` |
| `document_smil.blood`, `document_smil_value.blood` | `src/document/smil.rs`, `smil_value.rs` |
| `document_tests.blood` | `src/document.rs` `mod tests` |
| `gradient.blood`, `gradient_tests.blood` | `src/gradient.rs` (+ `gradient/tests.rs`) |
| `pattern.blood` | `src/pattern.rs` |
| `path.blood`, `path_parser.blood`, `path_flatten.blood`, `path_tests.blood` | `src/path/{mod,parser,flatten}.rs` (+ `path/tests.rs`) |
| `text_model.blood` | `src/text.rs` |
| `transform.blood`, `transform_tests.blood` | `src/transform.rs` (+ tests) |
| `raster.blood` | `src/raster.rs` |
| `raster_canvas.blood` | `src/raster/canvas.rs` |
| `raster_context.blood` | `src/raster/context.rs` |
| `raster_fill.blood`, `raster_shape.blood` | `src/raster/shape.rs` (scanline fill split into `raster_fill.blood`) |
| `raster_stroke.blood` | `src/raster/stroke.rs` |
| `raster_filter.blood`, `raster_filter_scratch_tests.blood` | `src/raster/filter.rs` (+ `filter_scratch_tests.rs`) |
| `raster_effects.blood` | `src/raster/effects.rs` |
| `raster_paint.blood` | `src/raster/paint.rs` |
| `raster_text.blood` | `src/raster/text.rs` |
| `raster_tests.blood`, `raster_shape_tests.blood` | `src/raster/tests.rs`, `src/raster/shape_tests.rs` |
| `fonts.blood`, `math.blood`, `text_units.blood` | new: stand-ins for `cruor-fonts`, `f32`/`std::f32` and `char`/`str`/`usize` facilities |
| `fixtures.blood`, `test_support.blood`, `*_tests.blood` | `tests/` (fixtures inlined as constants; shared helpers prefixed `ts_`) |

`document_build.blood`, `document_shapes.blood`, `document_style.blood` and the
raster modules are split further than the oracle only to respect the 500-line
file cap; the split follows the oracle's own submodule boundaries where one
exists.

## Ownership-model changes (forced by Blood)

- **The XML tree is an arena.** Rust owns a recursive `XmlElement` tree
  (`children: Vec<XmlNode>` where `XmlNode::Element(XmlElement)`) and borrows
  into it (`&'a XmlElement`). Blood structs cannot hold references to their own
  siblings, so `XmlDoc { nodes: Vec<XmlElement>, root: u64 }` holds every
  element once and `XmlChild::Element(u64)` points at an arena id.
  `XmlElement.children` is `Vec<XmlChild>` (`Element(u64) | Text(str)`).
  Accessors take ids (`attribute`, `child_elements`, `local_name`, `id_map`)
  and `XmlDoc.clone` copies the arena when a mutated copy is needed.
- **No lifetimes in types.** Rust `&'a str`, `&'a [T]`, `Vec<&'a XmlElement>`
  and `&'a HashMap<..>` parameters become owned values (`str`, `Vec<T>`,
  `Vec<u64>`, `Map<str, u64>`). Functions that returned a borrow return an
  owned value instead: `attribute` returns `Option<str>`, `local_name`
  returns `str`, and ancestor stacks hold node ids.
- **`&mut T` becomes a `mut T` parameter.** Blood's `mut` argument is the
  mutable-place idiom (`Builder.visit_children(mut b: Builder, ...)`), and
  functions such as `Document.set_attribute` keep the oracle's in-place
  semantics. Local `&mut usize` counters become `mut` scalars or `Builder`
  fields (`selector_checks_used`, `segments_used`, `use_expansions`);
  `Cell<PatternBudget>` becomes a mutable budget value threaded through the
  raster calls.
- **`HashMap` is `Map`.** `Map<str, T>` replaces `HashMap<String, T>`.
  Deterministic order is preserved by sorting `keys_view()` exactly where the
  oracle sorts `defs.keys()` (`collect_effect_elements`,
  `collect_pattern_elements`, ...); `Map` preserves insertion order elsewhere.
- **No `usize`.** Lengths, indices, caps and counters are `u64`; `u32` is kept
  for pixel dimensions, colour channels and ids that the model already stores
  as `u32` (`gradient_ids`, `pattern_ids`, filter/effect indices).
- **No `char`.** Code points are `u32`; `text_units.blood` mirrors the
  `char`/`str` helpers the oracle uses (`scalar_count`, UTF-8 encoding/decoding,
  ASCII case folding, trimming) with the same conventions as
  `blood/lanes/core-port/text_units.blood`.
- **Input is `str`, not `&[u8]`.** Blood strings are always valid UTF-8, so the
  public entry points take `str`. The oracle's "input is not valid UTF-8"
  error path is therefore unreachable (documented under omissions).
- **No traits or `impl` blocks.** Methods are declared as
  `fn Type.method(self, ...)` (`Transform.apply`, `Canvas.composite`, ...),
  associated constants as `const Type.NAME` (`Transform.IDENTITY`,
  `Limits.default()` is an inherent function). `fmt::Display for SvgError`
  becomes `SvgError.describe`, and `std::error::Error` is not implemented.
  Iterator/`IntoIterator` implementations do not exist; loops index
  `Vec`s directly (`for i in 0..vec.len()`).
- **No statics or interior mutability.** Rust's `OnceLock` font-database
  cache is dropped; the font contract is passed explicitly. There is no
  `Cell`/`RefCell` in the port.
- **Numeric methods.** `f32` inherent methods and constants go through
  `std.f32` free functions; `math.blood` centralises them (`SVG_PI`,
  `f32_max`, `f32_ceil`, ...).
- **Formatting.** `format!`/`write!` become string interpolation
  (`"${message}"`); `vec![..]` literals become `[..]`.
- **Derives.** `#[derive(...)]` becomes `@derive(...)` with the traits Blood
  supports (`Copy`, `Eq`, ...). `Debug` and `PartialEq` formatting are not
  reproducible, so tests compare values with `assert a == b`.
- **Default values.** `#[derive(Default)]`/`Default::default()` become
  explicit `fn Type.default() -> Type` functions (`Limits.default()`,
  `SvgOptions.default()`) or `.new()` constructors.
- **Tests.** `#[test] fn name()` becomes `test "name" { ... }`; helpers keep
  their oracle names, with `ts_` prefixes for the shared integration-test
  helpers to stay unique in the package namespace.

## Not changed

- Algorithm structure, traversal order, constants and anti-DoS limits, enum
  variant names/shapes and struct field names.
- `f32` geometry and pixel arithmetic: no intermediate precision was changed,
  so raster output stays bit-identical to the oracle where the same glyph
  masks are used.
- The deterministic scanline fill, stroke stamping, filter chain and pattern
  tiling logic.

## Documented omissions and deviations

- **`examples/svg_to_png.rs` is not ported.** It is a PNG-export example that
  depends on the image crate; this lane produces `SvgImage`/`RgbaImage`
  buffers only.
- **Timing/tracing is not ported.** `render_svg_inner` drops the
  `std::time::Instant` measurements and the `CRUOR_SVG_TRACE` environment
  variable (no environment access in this lane).
- **`std::error::Error` is not implemented.** `SvgError.describe` reproduces
  the `Display` text.
- **Invalid UTF-8 cannot be reported.** The oracle rejects non-UTF-8 bytes in
  `xml::parse_document`; Blood `str` input is valid UTF-8 by construction.
- **Fonts are a deterministic fallback.** `cruor-fonts` is replaced by the
  contract in `fonts.blood`: `rasterize_char` paints a solid rectangle and
  `shape` returns advance-only metrics (`FontDatabase.advance_ratio`). Text
  layout and rasterization are ported, but exact glyph shapes differ from the
  oracle. The `tests/font_parameter.rs` integration tests (caller-supplied
  font database, bundled-family stability) are therefore not ported: they
  assert real font metrics that the fallback cannot reproduce.
- **`cruor-image` is a local contract.** `RgbaImage::new` validates the buffer
  length and `SvgImage.into_rgba_image` maps failure to
  `SvgError.Internal`; the oracle delegates to the image crate.
- **SMIL value application takes a snapshot.** The Rust oracle reads the
  animation attributes from the XML element while the target element's
  attributes are borrowed mutably; Blood copies the relevant attributes into
  a small snapshot first (see `document_smil_value.blood`).
- **Integration tests are ported in batches.** `tests/effects.rs` is ported in
  `effects_tests.blood`, `tests/filters_smil.rs` in `filters_smil_tests.blood`,
  and the remaining files under `crates/svg/tests/` (the `render/` modules,
  `pattern_text.rs`, `scanline_budget.rs`, `shape_budget.rs`,
  `style_budget.rs`, `style_inheritance.rs`, `switch_tests.rs`,
  `textpath_smil.rs`, `textpath_use.rs`, `tspan_tests.rs`) are tracked as they
  land in further `*_tests.blood` files. `tests/fixtures/*.svg` are inlined in
  `fixtures.blood` because the lane has no package-relative fixture directory.
- **Verification.** The lane was not compiled or run while it was written:
  `blood test`/`blood lint` results are not recorded here. The test counts are
  the source counts (44 unit tests ported 1:1, plus the integration batches),
  not a green-run claim.
