# rune-port: Rust `megi-rune` -> Blood (pure shell model)

Namespace: **`megi_rune`** (the oracle crate is `megi-rune`; the lane package is
`megi_rune_port`). Files live at the lane root, like the other `blood/lanes/*`
packages.

Scope: **only the pure, non-GPU parts** of `crates/megi-rune` - keyboard
input/shortcuts, tabs/menus/session bookkeeping as data, and chrome state. The
shell itself is a Rune app; Rune, `wgpu`, `winit`, the GPU surface, the web
view and every widget builder are out of scope.

## What was ported

| Blood file | Rust oracle |
|---|---|
| `text.blood` | shared `str`/ASCII helpers the ported modules need (no single oracle file) |
| `keys.blood` | `rune-edit` `keys.rs` subset observed by `state/input.rs` (`Mods`, `Key`, `KeyEvent`) |
| `shortcuts.blood` | `state/input.rs` `on_shortcut` decision table |
| `routing.blood` | `state/input.rs` `on_key` + `dismiss_open_panel` |
| `tabs.blood` | `state/tabs.rs` `Tab` metadata, scroll helpers, `UrlEdit` (subset of `rune::TextEdit`) |
| `tab_strip.blood` | `state/tabs.rs` tab collection actions (`MAX_TABS`, new/close/select/move/cycle/duplicate/close-others/close-right/reopen) |
| `menus.blood` | `view/menus.rs` row data (labels, keys, icon paths, hints) + menu clamping from `state/tabs.rs`/`state.rs` |
| `chrome.blood` | `state.rs` panel/hover/zoom/fullscreen flags, `state/viewport.rs` zoom steps, `state/toast.rs`, `state/hover.rs` |
| `find.blood` | `state/find.rs` |
| `geometry.blood` | `state/geometry.rs` + `clamp_viewport` and the layout decision from `state/viewport.rs` |
| `hit_test.blood` | `state/hover.rs` hit testing + `worker.rs` `LinkRegion`/`InteractiveRegion` |
| `history.blood` | `state/history.rs` (text format instead of file I/O) |
| `settings.blood` | `state/settings.rs` (text format instead of file I/O) |
| `interactions.blood` | `state/interactions.rs` |
| `paths.blood` | pre-existing path helpers over `str` |

## Blocked: Rune, GPU and shell capabilities

- **Rune / wgpu / winit / GPU**: `rune::Pixels`, `Spring`, `Transition`, `El`,
  `Tx`, `Drag`, the window event loop and every view builder. This lane has no
  dependency on Rune at all.
- **The Megi web view**: `WebView`, `WebFrame`, `FrameParts`, `Pixels`,
  navigation and rendering. Tab state keeps the metadata the shell logic reads
  (URL, title, flags, scroll metrics) and records navigation as data.
- **Filesystem**: history, bookmarks, downloads and settings in the oracle read
  and write TSV files. This lane exposes `parse`/`serialize` over text; the
  caller owns the I/O. `history_path`/`settings_path` only join a directory.
- **Clock / environment**: `unix_now_secs`, `SystemTime`, `MEGI_PROFILE` and
  the `gsettings` probe need capabilities the package does not declare. Times
  are parameters (`now`, `clock`).
- **OS clipboard / window creation / worker threads**: side effects outside a
  pure model; the lane keeps the requests as data.
- **URL parsing for hover resolution**: `resolve_href` needs the WHATWG URL
  parser; `hit_test.blood` returns the raw href and leaves resolution to the
  caller (the concurrent `urls.blood` module owns the parser port).

## Ownership-model and API changes (forced by Blood)

- **No references.** Borrowed returns become owned copies
  (`TabStrip.tab_at`, `History.search`, `LinkRegion` values, ...). The oracle's
  iterators over tabs/visits become `Vec`.
- **No `usize`.** Counts and indices are `u64` (`MAX_TABS`, `MAX_ENTRIES`,
  selection indices, hit counts). Signed deltas stay `i64`.
- **No global mutable state.** Rust's window counter (`AtomicU64`) and
  `OnceLock` caches have no Blood counterpart; the shell passes the counter or
  the clock explicitly.
- **Text instead of files.** `History.parse/serialize` and
  `Settings.parse/serialize` are the file formats without the file.
- **`str` instead of `String`/`&str` parameters.** `impl Into<String>` becomes
  `str`.
- **`BTreeMap<String, f32>` becomes `Vec<(str, f32)>`** for per-host zoom,
  sorted explicitly when rendered.
- **`[f32; 4]` find hits become `FindHit`** so the payload has a normal
  equality.
- **`rune::TextEdit` becomes `UrlEdit`** (text + anchor/focus, clamped to the
  text length). Character-boundary snapping and shaping belong to Rune.
- **`Default::default()` becomes inherent `.default()`** where ported.
- **Framework enums are re-declared as data** (`Key`, `Mods`, `CursorKind`)
  rather than imported, since Rune is not a dependency of this lane.

## Test deviations (exact reasons)

1. Tab favicon tests are omitted: the favicon is a `rune::Pixels` surface.
2. Tab refresh tests assert the clamped `scroll_y` instead of uploaded pixels.
3. Shortcut tests drive the pure table; the oracle's tests go through a Rune
   runtime, so focus/pointer effects are not reproducible.
4. Hover tests assert hit indices/cursors, not the resolved URL (URL parser).
5. History/settings round-trip tests use text, not temporary files.
6. `History.search` folds ASCII case only (`str::to_lowercase` is Unicode).
7. Time-based tests pass `now`/`clock` explicitly.

## Not compiled in this run

The port was written without compiling or running Blood (per the task). The
lane's gate is `tools/blood1 test` from the package directory once a build is
allowed.
