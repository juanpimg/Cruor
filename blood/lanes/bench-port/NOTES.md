# bench-port: Rust `cruor-bench` -> Blood

Namespace: **`cruor_bench`** (the oracle crate is `cruor-bench`; the lane package
is `cruor_bench_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

Rust oracle: `crates/bench` (a binary crate: CLI, runner, report, fixture
generators and one registry module per workload family).

## What was ported

- The whole self-contained harness: `cli.rs` (flag parsing and limits),
  `generators.rs` + `generators/tests.rs` (every deterministic fixture),
  `runner.rs` (entry/suite/outcome data, filtering, heavy caps, median and
  measurement aggregation) and `report.rs` (table and JSON rendering).
- The registry rows for the six requested groups, with their fixtures:
  - **parse**: `benches/html.rs` (`register_html`, 9 rows).
  - **style**: `benches/layout.rs` `register_css` (5 rows) plus the
    `css/vars-calc-10k` row from `register_feature_e2e`.
  - **layout**: the layout row of `register_layout_and_paint` plus
    `layout/sticky-text-1mb`.
  - **paint**: the paint/pipeline rows of `register_layout_and_paint` plus
    the gradients, grid and clipping pipelines.
  - **PNG**: `benches/png.rs` (`png_pattern` + 8 encoder rows).
  - **JS**: `benches/js_hot.rs` (fixture HTML, the three scripts, the corpus
    extraction and 3 rows).

## Layout

| Blood file(s) | Ports |
|---|---|
| `cli.blood`, `cli_tests.blood` | `cli.rs` (+ `mod tests`) |
| `generators.blood` | `generators.rs` (documents, scales, constants) |
| `generators_css.blood` | `generators.rs` (CSS fixtures) |
| `generators_paint.blood` | `generators.rs` (gradients/grid/sticky/clipping) |
| `generators_tests.blood` | `generators/tests.rs` |
| `runner.blood`, `runner_tests.blood` | `runner.rs` (+ `mod tests`) |
| `report.blood`, `report_tests.blood` | `report.rs` |
| `registry.blood`, `registry_tests.blood` | `benches/mod.rs` (+ `mod tests`) |
| `registry_rows_tests.blood` | port-only: the full registered row set |
| `parse.blood` | `benches/html.rs` |
| `style.blood` | `benches/layout.rs` `register_css` + vars/calc row |
| `layout.blood` | `benches/layout.rs` layout rows |
| `paint.blood`, `paint_tests.blood` | `benches/layout.rs` paint rows + `benches/image.rs` test |
| `png.blood`, `png_tests.blood` | `benches/png.rs` |
| `js.blood`, `js_tests.blood` | `benches/js_hot.rs` |
| `text_util.blood`, `text_util_tests.blood` | new: formatting/search helpers Blood lacks |

`main.rs` (process args + `ExitCode`), `build.rs` (rustc banner) and the
`benches/{backdrop,effects,fonts,image,parallel,real_sites}.rs` registries are
not part of this lane: the first two are process concerns, the rest build
engine types (`DisplayItem`, `Pixmap`, `FontDatabase`, threads, `cruor_render`)
that live in their own crates. `docs/PERFORMANCE.md` rows for them stay with
those subsystems.

## Ownership-model changes (forced by Blood)

- **No `Box<dyn FnMut()>`.** Every benchmark body is a `BenchOp` enum value
  that owns its fixtures (input markup, scripts, RGBA buffers) and names the
  engine entry point an executor dispatches on. `BenchEntry.run` becomes
  `BenchEntry.op`.
- **No `&mut` closures / no `Instant` in the aggregation.** `measure` is split:
  `Measurement.new(Vec<f64>)` reproduces median/min from pre-timed samples,
  and `Suite.run` takes a `Map<str, Vec<f64>>` of samples. The timed loop
  needs a clock and the engine executor, which this lane does not have.
- **No `usize`.** Every count, iteration cap, seed and index is `u64`.
- **No references or lifetimes.** `&'static str` fields, `&str` parameters and
  `&[&str]` slices become owned `str` / `[str]` values.
- **No `Arc`.** Rust shares PNG pixel buffers and fixture documents through
  `Arc`; Blood copies them per row (`rgba.clone()`), so each `BenchOp` owns
  its payload.
- **No interior mutability or globals.** Containers are plain `Vec`/`Map`
  values threaded through `mut` parameters.
- **No feature gates.** The `fonts` feature does not exist: `words()` is
  always compiled. `register_fonts` is not ported (no `FontDatabase` here).
- **No `include_bytes!` fixtures.** Committed PNG/JPEG/GIF/WebP baselines stay
  in the Rust tree; the lane generates its PNG inputs from `png_pattern`.

## API-shape changes

- **`String` becomes `str`**; formatting is done with `str.push`,
  `std.text.push_u64`/`push_scalar` and the `text_util` helpers, because Blood
  has no `format!` specifiers (`{:.2}`).
- **`println!` becomes pure renderers.** `render_table`, `render_json` and
  `render_list` return the full text; `print_*` wrappers hand it to
  `std.sys.Stdio.write_out` (stdout; the rest of the tree only calls
  `Stdio.eprintln`).
- **`impl Into<String>` parameters become `str`.**
- **`Default::default()` becomes `Options.default()`.**
- **`BenchEntry::{new,with_units,heavy}` are companion functions**
  (`fn BenchEntry.new(...)`), as Blood has no `impl` blocks.
- **`Meta::capture` and `workspace_root` are not expressible.** Git, `rustc`,
  `/proc/cpuinfo` and the wall clock are process/host capabilities, and
  `env!("CARGO_MANIFEST_DIR")` has no Blood equivalent. `Meta` is explicit
  data; the manifest-relative fixture paths in `real_sites.rs` have no
  counterpart in this lane.
- **Median sorting.** Rust sorts with `f64::total_cmp`; the port uses an
  insertion sort over `<`. Measured samples are never NaN, where both agree.

## Module-level redesigns

- `register_feature_e2e` is split by subsystem (`register_style_feature_rows`,
  `register_layout_feature_rows`, `register_paint_feature_rows`) so each row
  lives with its family. `register` therefore orders rows style -> layout ->
  paint instead of the oracle's single block; the row set is unchanged.
- `strip_css_declarations` stays in `registry.blood` with the oracle's two
  fixture tests; the render fixtures are embedded verbatim as constants
  because the lane cannot read files outside its directory.

## Engine-dependent halves

A row's closure, and sometimes its detail text or work unit, are computed by
running the engine once (styled element count, display-list items, PNG size,
final node count and dropped start tags under the default parse limits). This
lane has no engine crates, so those rows carry the fixture markup in a
`BenchOp` and keep every value the pure generators can compute (MiB, section
and rule counts, element count of the generated flat document, word and call
counts). The executor performs the probe and fills the rest. `png_pattern`
is the exception: it is pure and fully ported, because the PNG rows feed it
directly.

## Test deviations (exact reasons)

1. `runner.rs` `failed_git_status_is_unknown_not_clean`: needs Git and a
   filesystem; not expressible in a pure lane.
2. `js_hot.rs` `probe_values_are_deterministic`: builds a `JsRuntime`; the JS
   runtime is a separate engine crate.
3. `png.rs` `committed_image_fixtures_decode_to_rgba` and
   `webp_lossy_bench_fixtures_decode_deterministically`: decode committed
   image fixtures through `cruor-image`; no decoder or fixtures in this lane.
4. `parallel.rs` `parallel_benchmark_paths_match_sequential_outputs` (and
   the whole parallel registry): threads and the parallel plan are outside
   the requested groups.

**Rust tests: 18 of 23 ported 1:1** (5 cli, 4 generators, 1 runner, 2 mod,
1 image, 5 js_hot). The remaining 5 are the two PNG decode tests, the JS
probe, the parallel test and the git-state test. The lane adds 28 port-only
tests (46 Blood tests total) for the formatting helpers, the
aggregation/planning half of the runner, the report renderers, the row
registries and the PNG pattern.
