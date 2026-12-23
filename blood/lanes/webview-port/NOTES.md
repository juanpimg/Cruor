# webview-port: Rust `cruor-webview` -> Blood

Namespace: **`cruor_webview`** (the oracle crate is `cruor-webview`; the lane
package is `cruor_webview_port`). Files live at the lane root, like the other
`blood/lanes/*` packages.

Rust oracle: `crates/webview` (~6.1k lines including tests), the
platform-agnostic embeddable engine API. It is a thin façade over the whole
render stack (core DOM, display hit-testing, layout, raster, render, net, image,
media), so this lane is a standalone package: the parts of the neighbouring
crates that the WebView reads are reproduced as narrow contracts, and the
render engine itself is a `Renderer` seam.

29 `.blood` source files (plus `package.blood`), 6,193 lines. No Blood compiler
was run on this lane (per the task); files follow the syntax of the existing
`blood/` and `blood/lanes/*` packages.

## What was ported

| Blood file | Ports |
|---|---|
| `webview.blood` | `lib.rs`: `WebViewOptions`, `WebFrame`, `WebEvent`, `WebView`, `render_with`/`render`, frame/stats/timeline/history accessors, `hit_test`/`link_at`, the bounded event queue, `favicon`/`download` entry points |
| `page_load.blood` | `page_load.rs`: `RenderScope`, `resolve_target_viewport`, `target_viewport`, `apply_scope`, `apply_region`, `load_viewport`, `render_full_page`, `render_region`, `back`, `forward`, `reload`, `crop_full_frame` |
| `media_playback.blood` | `media_playback.rs`: `MediaPlaybackState`, `frame_index_at`, `commit_frame`, `commit_full_page_frame`, `stop_active_streams`, video stepping, on-canvas controls, fullscreen, audio drainage |
| `media_stream.blood` | `media_stream.rs`: `LiveStreamController` and `AudioStreamCommand` |
| `media_controls.blood` | `media_controls.rs`: HUD state, pointer hit-testing, overlay drawing, time formatting, 5x7 text |
| `video_layer.blood` | `video_layer.rs`: `VideoLayerRect`, `UploadedVideoFrame`, `FramePacer`, `VideoLayerCompositor`, scaled blit |
| `favicon.blood` | `favicon.rs`: `icon_url`, fetch planning, `for_page`, cache, origin key, fallback colour, resize/cache |
| `download.blood` | `download.rs`: `Download`, `suggested_name`, scheme guard, size cap (`fetch` is split into `FetchRequest.plan` + `finish`) |
| `error.blood` | `error.rs`: `WebError` + its `Display` text |
| `interact.blood` | `interact.rs`: focus, text editing, checkbox/radio/select, form reset, cursor, ancestor/label lookup |
| `interact_api.blood` | `interact_api.rs`: `cursor_at`, `click_at`, `type_text`, `key_down`, `has_focused_input`, snapshot commit |
| `interact_form.blood` | `interact_form.rs`: form serialization, urlencoded encoding, snapshot data URL, host DOM events, location actions |
| `meta_refresh.blood` | `meta_refresh.rs`: `parse_refresh_content`, `meta_refresh_target`, URL resolution |
| `script_budget.blood` | `script_budget.rs`: `VIEWPORT_MAX_SCRIPT_BYTES` |
| `script_cache.blood` | `script_cache.rs`: `WebViewScriptCache` |
| `timeline.blood` | `timeline.rs`: `NavigationMark`, `NavigationTimeline` |
| `document.blood` | contract over `cruor-core` `lib.rs`/`document.rs`/`mutation.rs`: arena, links, mutations, text, HTML serialization |
| `dom.blood` | contract over `cruor-core` `node.rs`: `NodeId`, `Namespace`, `Attribute`, `ElementData`, `NodeKind`, `Node` |
| `geometry.blood` | contract over `cruor-display` (`Rect`, `Color`), `cruor-raster` (`Pixmap`) and `cruor-render` (`Viewport`) |
| `display_contract.blood` | contract over `cruor-display` `hit_test.rs`: `HitRegion`, `HitLink`, `hit_test`, `find_link_at` |
| `layout_contract.blood` | contract over `cruor-layout`/`cruor-css`: `LayoutBox`, `Dimensions`, `EdgeSizes`, `Position` |
| `url.blood` | contract over `cruor-net`: `Url` (scheme/host/port/path/query/fragment/parse/join) plus `percent_decode` and `base64_encode` |
| `render_contract.blood` | contract over `cruor-render`: `RenderOptions`, `RenderOutput`, `RenderError`, `RenderStats`, `RenderCache`, script types and limits |
| `host_events.blood` | contract over `cruor-render` `host_events.rs` plus `LocationAction` |
| `media_types.blood` | contract over `cruor-render` `media_mse.rs`: `RenderedVideoFrame`, `RenderedAudioTrack`, `RenderedVideoTrack`, `StreamQualityOption`, `StreamingMediaSource` |
| `media_session.blood` | contract over `cruor-image` `StreamMediaSession` (config, frames, audio chunks, start/stop/recv) |
| `image_contract.blood` | contract for `decode_image_with_svg` (`DecodedImage` + the adapter entry point) |
| `renderer.blood` | seam replacing `render_url_cached` + `RenderCache` |
| `text_util.blood` | `std` helpers the ported code needs (`split_ascii_whitespace`, saturating arithmetic, ASCII tests, hex digits, float ordering) |

No `test` blocks were written for this lane (see *Tests not ported* below).

## Ownership-model changes (forced by Blood)

- **No references or lifetimes.** Oracle parameters like `&Document`,
  `&mut WebView`, `&str` and `&[T]` become owned values or `mut` parameters.
  Methods returning `&WebFrame`/`&str` return owned clones. In
  `webview.blood`, `with_frame` takes a closure over an owned `WebFrame`
  (the Rust closure receives `&WebFrame`).
- **No interior mutability.** `RefCell<FaviconCache>`, `RefCell<RenderCache>`,
  `Arc<Mutex<CookieJar>>`, `Arc<Mutex<RenderStorage>>` and the `Mutex` inside
  the script cache are gone. Mutating methods take `mut w: WebView`; the caches
  are plain `mut` values. The cookie jar and render storage are host services
  owned by the adapter.
- **No `usize`.** Indexes, counts, caps and byte lengths are `u64`; `u32` is
  kept only where the oracle's public type is `u32` (viewport dimensions,
  `ICON_SIZE`, timestamps and pixel coordinates).
- **`String` is `str`.** Text values are copied; `Option<&str>` becomes
  `Option<str>` (HUD quality label, URLs); `VecDeque` is `std.VecDeque`.
- **No `Drop`.** `LiveStreamController` relies on the host calling `stop`;
  `StreamMediaSession` has an explicit `stop` too.
- **No `&mut` field views across calls.** A `WebFrame` is taken out of the
  `WebView`, updated and put back (`media_playback.blood`), and every path
  restores it.
- **No tuple ordering.** `BTreeMap` order is reproduced by sorting layer ids
  before compositing in `video_layer.blood`.
- **Time is a capability.** Rust `Instant`/`Duration` become explicit
  `u64` nanosecond readings; `NavigationTimeline` takes `now_ns`, and
  `load_viewport`/`render_full_page` declare `needs { std.sys.Clock }`.
- **Error shapes.** `Result<_, String>` in the download path becomes the typed
  `DownloadError`; `fmt::Display`/`std::error::Error` become `describe` plus
  `impl std.Show for WebError`.
- **Arena identity.** `NodeId` keeps only the slot index: this lane's arena
  never reuses a slot, so the oracle's generation half is not observable.
- **Text encoding.** DOM text is UTF-8 `str` instead of the oracle's WTF-16
  units.
- **Media buffers.** `Arc`-shared frame/audio buffers become owned `Vec`
  payloads copied on clone.
- **Rust `Default` impls** are inherent `.default()` methods
  (`WebViewOptions`, `NavigationTimeline`, `Viewport`, `ScriptingLimits`, ...).

## Platform and engine seams

- **Renderer (`renderer.blood`).** The oracle calls
  `cruor_render::render_url_cached`. Here the WebView talks to a `Renderer`
  value: an adapter from the render lane registers pre-rendered
  `RenderOutput`s (or a fallback/error), and the lane keeps the WebView state
  machine, option narrowing and cache hit/miss accounting. `Renderer.probe`
  bypasses the counters, matching the oracle's fresh probe cache. Nothing in
  the lane parses HTML, styles, lays out or paints.
- **Network and filesystem.** `download.blood` keeps the scheme guard, naming
  and size cap; the actual `ResourceLoader` transfer belongs to the adapter
  (`FetchRequest.plan` then `FetchRequest.finish`). `favicon.blood` keeps the
  `file:`-only-when-document-is-`file:` security decision in `plan_fetch`;
  the adapter performs the read/fetch. The lane uses no `std.sys.Fs`.
- **Image decoding.** `image_contract.blood` is the adapter point for
  `decode_image_with_svg`; favicon resize and caching stay here.
- **Media decoding.** `media_session.blood` is an in-memory plan with a
  `from_plan` test/driver entry: `start` never spawns ffmpeg or decodes. The
  `LiveStreamController` logic on top is ported unchanged.
- **Cookies and render storage.** Both stay with the adapter; `RenderOptions`
  here does not carry them (the renderer plan is pre-registered).
- **HTML serialization.** `document.blood` has the minimal serializer the
  snapshot path needs; `cruor-html` owns the real one.
- **URL parsing.** `url.blood` is the subset the WebView uses (scheme, host,
  port, path, join, dot-segment removal); IDNA, the WHATWG parser states and
  query normalization stay in the net lane.

## Documented deviations

1. `download.fetch` is split into `FetchRequest.plan` (scheme/allow-file/
   name) and `FetchRequest.finish` (size cap + `Download`), because the
   transfer is an adapter.
2. `favicon.fetch` is split into `plan_fetch` (security) and
   `for_page_with`/`for_page_cached` (decode/resize/cache); the oracle's
   `for_page` and `for_page_cached` are otherwise kept, with `icon_bytes`
   passed in.
3. `media_playback` takes the frame out and puts it back instead of borrowing
   fields mutably.
4. `video_layer` sorts layer ids to reproduce `BTreeMap` iteration order.
5. `Renderer` replaces `render_url_cached`; `Renderer.render`/`probe` are the
   only render entry points.
6. The `media_stream` session is the `media_session.blood` plan, not an
   ffmpeg-backed process.
7. `WebViewOptions.new` validates the viewport through the `geometry.blood`
   `Viewport` contract (same 8192 dimension / 16 Mi-pixel caps).

## Not ported (remaining work)

- **`find.rs`** (`FindMatch`, `find_matches`, `find_matches_whole_word`,
  `WebView::find`/`find_whole_word`, line rectangles) has no Blood file.
- **`mobile.rs`** (`MobilePlatform`, `MobileViewport`, `SafeAreaInsets`,
  `TouchEvent`, `MobileWebView`, lifecycle) has no Blood file.
- **`bin/cruor_probe.rs`** (the probe binary) is not ported.
- **`WebView.load` and `WebView.navigate_with_post`**: `interact_api.blood`
  calls both, but neither is defined in this lane. The meta-refresh load loop
  (`MAX_META_REFRESH_HOPS`, `meta_refresh_target`), history commit and the POST
  navigation path from `lib.rs` are the missing definitions;
  `load_viewport`/`render_full_page` cover the viewport/full-page halves.
- The engine crates re-exported by `lib.rs` (`core`, `css`, `display`,
  `fonts`, `html`, `image`, `layout`, `net`, `paint`, `raster`, `render`) are
  not representable as re-exports; their used surface is the contract files
  above.

## Tests not ported

The oracle has **48 `#[test]` functions** and the lane has **none**:

- Integration tests (31) in `crates/webview/tests`: `download_tests.rs` (5),
  `embed.rs` (4), `favicon_cache_tests.rs` (1), `find_tests.rs` (4),
  `interact.rs` (5), `mobile_tests.rs` (1), `progressive_scripts_tests.rs` (1),
  `resize_tests.rs` (1), `scroll_band_tests.rs` (2), `video_layer_tests.rs`
  (2), `video_playback_controls_tests.rs` (2), `viewport_first_tests.rs` (2),
  `youtube_live_webview_tests.rs` (1).
- Inline unit tests (17): `favicon.rs` (10), `meta_refresh.rs` (2),
  `page_load.rs` (3), `timeline.rs` (1), `bin/cruor_probe.rs` (1).

Several of them depend on the real engines (network, media, live sites) or on
the full render pipeline, but the pure ones (download naming, meta refresh,
timeline, favicon colour/cache, video-layer pacing, band cropping, viewport
arithmetic) could run against the contracts in this lane once a Blood test
harness for it exists.
