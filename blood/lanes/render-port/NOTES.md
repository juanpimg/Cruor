# render-port: Rust `cruor-render` -> Blood

Namespace: **`cruor_render`** (the oracle crate is `cruor-render`; the lane
package is `cruor_render_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

Rust oracle: `crates/render` (~24k lines of `src/` plus ~20k lines of
`tests/`). It is the integration point of the whole engine (net, html, css,
layout, fonts, paint, display, raster, image, svg, js), so a lane cannot
reproduce it without the entire dependency stack.

**This is a partial port**: the subsystems that are render's own logic and
need only narrow contracts are ported faithfully with their tests; the
pipeline integration is not. No Blood compiler was run on this lane (per the
task); files follow the syntax of the existing `blood/` and
`blood/lanes/*` packages.

## What was ported

| Blood file | Ports |
|---|---|
| `error.blood` | `error.rs` (`RenderError` + Display text; net/io payloads are their message text) |
| `memory.blood`, `memory_tests.blood` | `memory.rs` (`VmHWM` parsing; the read goes through `std.sys.Fs`) |
| `charset.blood`, `charset_meta.blood`, `charset_bytes.blood`, `charset_tests.blood` | `charset.rs` + `charset/tests.rs` (BOM, Content-Type, `<meta>` prescan, `@charset`, windows-1252, ISO-8859-15, GBK, lossy UTF-8) |
| `charset_gbk.blood` | `charset/charset_gbk.rs` (generated data, copied verbatim; the only file exempt from the line target) |
| `module_path.blood`, `module_path_lex.blood`, `module_path_tests.blood` | `scripts/module_path.rs` + `module_path_tests.rs` (top-level `await` / dynamic `import()` scanner; the lexical half is split out for the per-file cap) |
| `reserved_names.blood`, `reserved_names_tests.blood` | `scripts/reserved_names.rs` (`function using`/`function let` binding rewrite) |
| `load_sprite.blood`, `load_sprite_tests.blood` | `images/load_sprite.rs` (zero-sized SVG symbol banks) |
| `priority.blood`, `priority_tests.blood` | `images/priority.rs` (viewport-first image ranking + decode band) |
| `css_urls.blood`, `css_urls_tests.blood` | `pipeline/css_urls.rs` (`url(...)` absolutization in external stylesheets) |
| `cli.blood`, `cli_tests.blood` | `cli_args.rs` + the `Args`/`CliError`/USAGE/`ScriptBudgetProfile` types and arg tests from `main.rs` |
| `contracts.blood` | Minimal `cruor_net::Url`, `cruor_core::NodeId`, `cruor_layout::Rect`/`LayoutBox` contracts |

Test count: 86 Blood `test` blocks (22 charset, 2 memory, 36 module path,
4 reserved names, 5 SVG sprite, 7 image priority, 6 CSS URL, 4 CLI). Every
ported Rust `#[test]` has a counterpart with the same case, except the
documented deviations below; the extra Blood-only cases are listed there too.

## Ownership-model changes (forced by Blood)

- **No `usize`.** Every index/count is `u64` (`u32` stays only where the
  oracle's public type is `u32`, e.g. `Args.width`).
- **No references, lifetimes or iterators.** Public functions take owned
  values or `mut` parameters; `&mut self` becomes `mut s: Scanner`, and
  `&mut String` accumulators become `mut out: str` plus a returned cursor.
- **`String` is `str`.** `to_owned`/`to_string`/`clone` collapse to value
  copies; `String::with_capacity` has no counterpart (capacity is not
  observable).
- **`HashMap`/`HashSet` are `Map`/`Set`**; `std::collections` is not needed.
- **No `Duration`/`PathBuf` in the CLI.** The output path is its text.
- **No tuple ordering.** `RankKey = (u8, u32, u32)` becomes a named struct
  with an explicit `before`; Blood has no `Ord` for tuples.
- **No pointer identity.** The `reserved_names` fast-path test asserted the
  returned pointer is unchanged; with value semantics the observable
  statement is content equality.
- **No process exit.** `--help` returns `CliError.Help`; the CLI entry point
  (not ported) prints USAGE and exits 0.

## Contract notes

- `contracts.blood` reimplements only what the ported modules read:
  - `Url`: scheme validation plus RFC 3986 path merge and dot-segment
    removal. Queries/fragments are carried verbatim; there is no IDNA,
    percent-encoding normalization or host parsing (cruor-net has the real
    WHATWG parser).
  - `NodeId`: index identity only (the arena generation is an arena detail
    no ported render module reads).
  - `Rect`/`LayoutBox`: the geometry and the three fields the image-priority
    walk reads (`node_id`, `dimensions.content`, `children`).
- `priority.blood` carries its own `sqrt_f32` Newton iteration because the
  Blood corpus has no `f32::sqrt` to call.

## Documented deviations

1. `charset` lossy UTF-8: valid sequences are copied and each invalid lead
   becomes one U+FFFD. Rust's `from_utf8_lossy` groups invalid bytes by
   maximal subpart, so a truncated multi-byte tail can produce a different
   *number* of replacement characters; the ported tests only assert presence
   and BOM stripping.
2. `charset` GBK uses the oracle's level-1 table verbatim; GBK extension rows
   were never decoded by the oracle either.
3. `memory_tests` adds one case (numeric overflow) because Rust's
   `str::parse` rejects it and the Blood helper had to reproduce that.
4. `reserved_names_tests` adds three cases (the `let` rewrite, an ordinary
   function name, and strings/comments) to cover the branches the oracle's
   single test does not.
5. `priority` `RankKey` is a struct with `before` instead of a tuple alias.
6. `priority` `laid_out_rects` takes the contract `LayoutBox` and `Set`/`Map`
   directly (the oracle takes `&LayoutBox` and `&HashSet`).
7. `cli_tests` ports 4 of the 6 oracle tests: the two that call
   `resolve_scripting_limits` need `ScriptingLimits`/`ScriptBudget` from
   `scripts/types.rs`, which is not ported.
8. `css_urls` tests use the `Url` contract above; resolution results for the
   exercised cases match the oracle exactly.

## Not ported (remaining work, by subsystem)

- **Pipeline integration**: `pipeline/final_stage`, `resources`, `styles`,
  `script*`, `imports*`, `preload`, `state*`, `url`, `svg`, `raster_stage`,
  `output`, `options`, `budget`, `document_meta`, `stylesheet_signature`,
  `host_events`.
- **Scripting**: `scripts.rs`, `types`, `providers`, `execution`, `event_loop`,
  `lifecycle`, `dynamic`, `modules`, `network`, `classic/*`, `outcome`,
  `browser_host`, `devtools`, `ws_bridge`.
- **Resources and media**: `images/*` (except the two ported),
  `backgrounds/*`, `webfonts*`, `stylesheets*`, `cache`, `media`,
  `media_mse`, `frames`, `font_subsets`, `svg_assets`, `decode`.
- **Document services**: `shadow_dom`, `shadow_compose`, `youtube/*`,
  `inline_svg/*`, `offline_demo`, `dom_summary`, `cli_json`, `main.rs`.
- **Integration tests**: the ~170 files under `crates/render/tests` need the
  whole engine and golden PNGs; they are out of scope for this lane.

These need the neighbouring lanes (core, html, css, layout, paint, display,
raster, net, image, fonts, svg, js) integrated into one package first; the
contracts here are deliberately narrow so they do not pretend otherwise.
