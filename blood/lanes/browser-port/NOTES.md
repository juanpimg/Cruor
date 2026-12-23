# browser-port: Rust `cruor-browser` (headless slices) -> Blood

Namespace: **`cruor_browser`** (the oracle crate is `cruor-browser`; the lane
package is `cruor_browser_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

Scope: the headless parts of `crates/browser` - the headless screenshot API,
session persistence, downloads/exports and the accessibility model - plus
`convert.rs` (the headless framebuffer helper) and the small path/text/support
helpers they share. The window, chrome, CLI, native and platform modules of the
shell are other lanes.

## What was ported

| Blood files | Rust oracle |
| --- | --- |
| `a11y_nodes.blood`, `a11y_snapshot.blood` | `a11y.rs`, `a11y/nodes.rs`, `a11y/snapshot.rs` |
| `a11y_tests.blood` | `a11y/tests.rs` |
| `download_paths.blood` | `download.rs`, `download/paths.rs` |
| `download_save.blood` | `download/save.rs` |
| `download_progress.blood` | `download/progress.rs` |
| `download_batch.blood` | `download/batch.rs` |
| `download_manager.blood` | `download/manager.rs` |
| `session_platform.blood` | frozen contract over `tabs.rs`, `navigation.rs`, `scroll.rs`, `history.rs`, `zoom.rs` |
| `session_model.blood` | `session.rs`, `session/model.rs` (document, normalize, writer/reader) |
| `session_capture.blood` | `session/model.rs` (`capture`, `restore`) |
| `session_storage.blood` | `session/storage.rs` |
| `session_lock.blood` | `session/lock.rs` |
| `session_json.blood` | `session/json.rs` |
| `session_tests.blood` | the remaining cases of `session/tests_a.rs`, `session/tests_b.rs` |
| `headless.blood` | `error.rs`, `headless.rs`, `headless/chrome_compact.rs` (contracts and pure half) |
| `headless_convert.blood` | `convert.rs` |
| `paths.blood` | support: `Path`/`PathBuf` operations over `str` |
| `test_support.blood`, `text_util.blood` | shared test/JSON-writing helpers (no Rust oracle) |

The lane holds **80 `test` blocks**. Every oracle test in scope is ported
except the ones listed under *Tests not ported* below; a few oracle tests were
split (e.g. `png_download_is_valid_and_deterministic` became the deterministic
PNG test plus the "no legacy tmp" test) and the support helpers carry their own
tests.

## Ownership-model changes (forced by Blood)

- **No references.** Rust `&Document`/`&NodeId` become owned parameters;
  `try_node`-style lookups return owned payloads, so `a11y::*` helpers work on
  clones and read-only link accessors. `collect` still returns
  `Vec<AccessNode>`.
- **No mutable references.** `TabsState::active_mut()` becomes
  `active()` + `set_active()`; `get`/`jobs` on the download manager return
  owned clones and private `job_mut` becomes an index lookup plus an indexed
  write back.
- **No `Drop`.** `TemporaryFileGuard` is released explicitly with
  `discard()` / kept with `keep()`; `SessionLock::release()` replaces the
  lock's `Drop`.
- **No `usize`.** Index/position widths become `u64` (`ScreenshotInfo.png_bytes`,
  JSON parser positions and depth cap, byte counters, caps, temp-name
  sequences).
- **Paths are `str`.** `Path`/`PathBuf` and `impl AsRef<Path>` become plain
  `/`-separated strings; `paths.blood` supplies `path_join`, `file_name`,
  `parent`, `with_file_name` and `with_extension` because `std.path` only
  exposes `join`.
- **Environment is a parameter.** `HOME`/`XDG_DATA_HOME` are read by the shell
  boundary in Rust; here `default_download_dir(explicit, home)` and
  `default_session_path(xdg_data_home, home)` take them explicitly, which is
  also what makes the path tests pure.
- **Filesystem is a capability.** Functions that touch disk declare
  `needs { std.sys.Fs } fails { std.sys.IoError }`; tests run inside
  `provide { std.sys.MemFs }`.
- **Error shapes.** `Result<_, String>` exporters become the typed
  `DownloadError`; `ShellError` keeps its four variants and its
  `describe`/`Show` text.
- **Tuple/iterator conveniences.** Oracle APIs taking `impl IntoIterator` or
  returning `slice::Iter` are written with `Vec` parameters and slice views.

## Platform seams (Blood `std.sys.Fs` is smaller than `std::fs`)

`std.sys.Fs` exposes read/write/exists/make_dir_all/remove/list, but no
`rename`, `OpenOptions::create_new`, metadata, symlinks or permission modes.

- **Atomic write is direct write.** `download_save.write_atomic` writes the
  target in place. The oracle's unique temporary + `rename` protocol and its
  `0600` mode belong to the platform layer; `unique_temporary_path` is kept as
  a pure, tested helper ready for it. `headless.write_bytes` and
  `save_screenshot` delegate to `write_atomic`.
- **Lock is best-effort.** `SessionLock.acquire` checks `exists` and then
  writes, because exclusive create is unavailable; a small TOCTOU race
  remains (documented, not faked).
- **Private directories and modes are not enforced.** `create_private_dirs`
  (`0700`) and `restrict_temporary` (`0600`) have no Blood equivalent, so the
  lane creates directories with `make_dir_all` and documents the missing
  restriction.
- **No `fsync`.** Durability of a save is a platform-layer concern.
- **Symlink and predictability attacks** (`write_bytes` following a planted
  `.tmp` symlink, pre-planted temporary files) cannot be exercised; the
  atomicity is delegated to the platform layer.

## Engine seams (other crates/lanes)

- **Headless rendering.** `render_target`, `render_target_with_options`,
  `reader_url`, `render_target_with_find`, `render_target_with_chrome*` and the
  corresponding `screenshot*` entry points call `cruor_webview::render`,
  `reader`, `find`, `chrome`, `favicon`, `title` and `pages`, none of which
  live in this lane. What is ported is the pure half: viewport validation and
  folding into `RenderOptions` (`render_plan*`), the `RenderOutput` fields the
  API consumes, `accessibility_tree_of`, `error_frame`, `png_of`, and the
  filesystem tail (`write_bytes`, `save_screenshot`).
- **Chrome-band compositing** (`headless/chrome_compact.rs`) is a chrome/render
  concern; only the band-sizing arithmetic would be portable and it reads the
  chrome layout contract of another lane, so it is not reproduced here.
- **Accessibility tests** parse their fixtures with
  `cruor_html.parse_document(html, true)` (the `lanes/html-port` contract).
- **`headless_convert`** uses the webview lane's `Pixmap`/`Color` geometry
  contract; `pixmap_to_0rgb` and `expected_buffer_len` are pure.
- **`session_platform.blood`** reproduces exactly the slice of tabs,
  navigation, scroll, history and zoom that session capture/normalize/restore
  and their tests touch, with the oracle's field names and semantics. When the
  real modules are integrated it is replaced by them (deep module, narrow
  interface).

## Tests not ported

Filesystem exclusivity, atomicity, permissions and symlink cases:

- `headless.rs`: `write_bytes_does_not_follow_symlink_at_predictable_tmp`.
- `download/tests.rs`: `atomic_write_does_not_clobber_preplanted_predictable_tmp`,
  `atomic_write_does_not_follow_symlink_at_predictable_tmp`,
  `create_new_refuses_a_preexisting_temporary`,
  `unwritable_download_directory_returns_an_error`.
- `session/tests_b.rs`: `special_files_are_read_with_the_cap`,
  `failed_saves_clean_up_their_temporary`,
  `saves_use_a_unique_temporary_and_leave_no_files`,
  `save_creates_private_directories_and_session_file`.

The pure parts that can be tested without those capabilities are covered:
unique temporary names, the guard removing a partial file only when
discarded, size caps, tolerant loading and path resolution.

## Not changed

- Struct/enum names, variant names and field names match the oracle unless a
  keyword forces `r#`-style renaming.
- `SCHEMA_VERSION`, `MAX_SESSION_TABS`, `MAX_HISTORY_PER_TAB`,
  `MAX_SESSION_BYTES`, `MAX_HOST_CHARS`, `MAX_SAVE_AS_CHARS` and the download
  prefix keep their values.
- The session JSON format is byte-compatible with the oracle's tolerant
  reader/writer (unknown fields ignored, out-of-range values clamped).
