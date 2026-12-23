# rune-port: Rust `cruor-rune` -> Blood (pure shell model)

Namespace: **`cruor_rune`** (the oracle crate is `cruor-rune`; the lane package is
`cruor_rune_port`). Files live at the lane root, like the other `blood/lanes/*`
packages.

## Scope

Only the **pure, non-GPU parts** of `crates/cruor-rune` - keyboard
input/shortcuts, tabs/menus/session bookkeeping as data, and chrome state. The
shell itself is a Rune app; Rune, `wgpu`, `winit`, the GPU surface, the web
view and every widget builder are out of scope.

The lane is **29 code files plus `package.blood`: 6,715 lines and 155 `test`
blocks**. Every Rust `#[test]` whose subject is pure has a Blood counterpart
with the same cases and expected values, except the deviations listed below.

## What was ported

| Blood file | Rust oracle |
|---|---|
| `text.blood` | shared `str`/ASCII helpers the ported modules need (no single oracle file) |
| `paths.blood` | shared `/`-separated path helpers (no single oracle file) |
| `keys.blood` | `rune-edit` `keys.rs` subset observed by `state/input.rs` (`Mods`, `Key`, `KeyEvent`) |
| `shortcuts.blood` | `state/input.rs` `on_shortcut` decision table |
| `routing.blood` | `state/input.rs` `on_key` + `dismiss_open_panel` |
| `input.blood` | `state/input.rs` (independent second cut: command table, panels, web-input key map) |
| `tabs.blood` | `state/tabs.rs` `Tab` metadata, scroll helpers, `UrlEdit` (subset of `rune::TextEdit`) |
| `tab_strip.blood` | `state/tabs.rs` tab collection actions (`MAX_TABS`, new/close/select/move/cycle/duplicate/close-others/close-right/reopen) |
| `menus.blood` | `view/menus.rs` row data (labels, keys, icon paths, hints) + menu clamping from `state/tabs.rs`/`state.rs` |
| `chrome.blood` | `state.rs` panel/hover/zoom/fullscreen flags, `state/viewport.rs` zoom steps, `state/toast.rs`, `state/hover.rs` |
| `find.blood` | `state/find.rs` |
| `hit_test.blood` | `state/hover.rs` hit testing + `worker.rs` `LinkRegion`/`InteractiveRegion` |
| `interactions.blood` | `state/interactions.rs` (press ripples, focus-ring fades) |
| `geometry.blood` | `state/geometry.rs` + `clamp_viewport` and the layout decision from `state/viewport.rs` + scroll metrics |
| `session.blood` | session state as data: tab snapshot, active index and zoom (restore is engine work) |
| `bands.blood` | `state/bands.rs` (on-demand raster band cache arithmetic) |
| `watchdog.blood` | `state/watchdog.rs` |
| `tab_drag.blood` | `state/tab_drag.rs` |
| `windows.blood` | `state/windows.rs` (pure half: window requests and key allocation) |
| `profile.blood` | `state/profile.rs` (`summarize`, sampler arithmetic) |
| `prefs.blood` | `state/prefs.rs` (`decide`, motion preference) |
| `toast.blood` | `state/toast.rs` |
| `settings.blood` | `state/settings.rs` |
| `history.blood` | `state/history.rs` |
| `bookmarks.blood` | `state/bookmarks.rs` |
| `downloads.blood`, `downloads_store.blood` | `state/downloads.rs` (entry/status model vs. store, persistence and progress actions) |
| `urls.blood` | `state/urls.rs` (pure half: classification, address-bar decision, query escaping, titles) |
| `contrast.blood` | `a11y_contrast.rs` (WCAG 2.2 luminance/alpha/contrast math) |

## Blocked: Rune, GPU and shell capabilities

- **Rune / wgpu / winit / GPU**: `rune::Pixels`, `Spring`, `Transition`, `El`,
  `Tx`, `Drag`, the window event loop and every view builder. This lane has no
  dependency on Rune at all.
- **The Cruor web view**: `WebView`, `WebFrame`, `FrameParts`, `Pixels`,
  navigation and rendering. Tab state keeps the metadata the shell logic reads
  (URL, title, flags, scroll metrics) and records navigation as data.
- **Filesystem**: the stores keep the oracle's TSV format behind
  `needs { std.sys.Fs }` (`save` also `fails { std.sys.IoError }`); tests run
  inside `provide { std.sys.MemFs }`. The oracle reads `$XDG_*`/`$HOME` to pick
  the path; here `*_default_path` takes those values as parameters.
- **Clock / environment**: `unix_now_secs`, `SystemTime`, `CRUOR_PROFILE` and
  the `gsettings` probe need capabilities the package does not declare. Times
  are parameters (`now`, `clock`).
- **OS clipboard / window creation / worker threads**: side effects outside a
  pure model; the lane keeps the requests as data.
- **URL parsing for hover resolution**: `resolve_href` needs the WHATWG URL
  parser; `urls.blood` keeps absolute/`#fragment`/protocol-relative/
  root-relative/directory-relative resolution and a small `https` serialiser,
  while full parser normalisation (percent-encoding, dot segments, IDNA)
  belongs to the net lane.

## Ownership-model and API changes (forced by Blood)

- **No references.** Borrowed returns become owned copies
  (`TabStrip.tab_at`, `History.search`, `LinkRegion` values, ...). The oracle's
  iterators over tabs/visits become `Vec`.
- **No `usize`.** Counts and indices are `u64` (`MAX_TABS`, `MAX_ENTRIES`,
  selection indices, hit counts). Signed deltas stay `i64`.
- **No global mutable state.** Rust's window counter (`AtomicU64`) and
  `OnceLock` caches have no Blood counterpart; the shell passes the counter or
  the clock explicitly.
- **`str` instead of `String`/`&str` parameters.** `impl Into<String>` becomes
  `str`.
- **`Default::default()` becomes inherent `.default()`** where ported.
- **`format!` becomes `$name`/`${expr}` string interpolation**; fixed decimal
  formatting is written by hand (integer scaling) because Blood's `Show` for
  floats prints the shortest representation.
- **`BTreeMap<String, f32>` becomes `Vec<(str, f32)>`** for per-host zoom,
  sorted explicitly when rendered.
- **`[f32; 4]` find hits become `FindHit`** so the payload has a normal
  equality.
- **`rune::TextEdit` becomes `UrlEdit`** (text + anchor/focus, clamped to the
  text length and snapped down to a character boundary). Shaping and display
  transforms belong to Rune.
- **Tab metadata helpers take final text**: `Tab.apply_frame_meta` stores the
  URL it is given in the address draft; `display_url`/`title_from_url`
  derivation lives in the URL module, not here.
- **Framework enums are re-declared as data** (`Key`, `Mods`, `CursorKind`)
  rather than imported, since Rune is not a dependency of this lane.
- **No catchable panics.** `unwrap`/`expect`/`panic!` become `assert false`
  plus a fallback value, or `??` where the oracle used `unwrap_or`.

## Test deviations (exact reasons)

1. Tab favicon tests are omitted: the favicon is a `rune::Pixels` surface.
2. Tab refresh tests assert the clamped `scroll_y` instead of uploaded pixels.
3. Shortcut/routing tests drive the pure tables; the oracle's tests go through
   a Rune runtime, so focus and pointer effects are not reproducible.
4. Hover tests assert hit indices/cursors, not the resolved URL (URL parser).
5. Store round-trip tests use `std.sys.MemFs` or plain text
   (`History`/`Settings` parse and serialize), never the real filesystem.
6. `History.search` folds ASCII case only (`str::to_lowercase` is Unicode).
7. Time-based tests pass `now`/`clock` explicitly.
8. Menu tests cover clamping and dismissal state without a Rune layout pass.
9. Session capture is a data snapshot; restoring tabs needs the engine.

## Known limits

- **Not compiled**: the port was written without compiling or running Blood
  (per the task). The lane's gate is `tools/blood1 test` from the package
  directory once a build is allowed.
- `input.blood` and `shortcuts.blood`/`routing.blood` are two independent cuts
  of the same oracle module (kept under distinct type names); the UI lane
  should consume one.
- The URL parser, the web view and the Rune view layer are engine seams: the
  lane models their pure payloads and leaves the calls to shell integration.
- The menu, tab and text models are the pure data a future Blood UI framework
  would render; that integration is the M9 UI work.

## Integration pass

After the port batches settled, the lane was audited for duplicate top-level
declarations and for files over the 500-line cap (both clean), then a few
cross-file type fixes were applied:

- `TabStrip.move_tab` rebuilds the tab vector (no fallible `Vec::insert`),
  preserving the active tab by id.
- `Bookmarks.set_folder` stores an owned folder (`trim().clone()`), not a
  `view str`.
- Iteration cursors (`Chars`) are materialised into `Vec<u32>` before being
  indexed, `push_scalar` calls use `std.text.push_scalar(mut out, ...)` and
  `lines` comes from `text.blood` - the forms the working engine source uses.
