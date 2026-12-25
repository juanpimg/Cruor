# Dead-module inventory — `blood/src/` (W6 / WS-6.1, #28)

> Inventory only: **no `.blood` file was deleted**. Every module below has at
> least one test file (`*_tests.blood`) or is a ported spec/API contract, so
> "dead" means *no non-test caller inside `blood/src/`*, not "unused code".

## Method

Static scan of `blood/src/*.blood` (comments and string literals stripped):

1. Collect top-level `fn`, `struct`, `enum`, `const`, `type` and `@export` names
   from every non-test file.
2. Search for those names (whole-word) in all other **non-test** files of
   `blood/src/`. Files with zero hits are listed below.
3. Cross-check the audit list in `docs/blood-port/AUDIT-2026-12-24.md` #28.
   Where the current code disagrees with the audit, **the code wins**: four
   audited items are live and are recorded as such.

`blood/lanes/*` are independent Blood packages; a lane port is not a caller of
`blood/src/`. Test-only helpers and smoke files are listed separately at the
end.

## 1. Audit #28 entries — verification and disposition

### 1.1 Live (audit outdated; keep)

| Item | Non-test callers (evidence) | Status |
|---|---|---|
| `cssvar.blood` | `style_cascade.blood:9,41-52,71,77` (`VarEnv`, `var_collect`, `var_substitute`, `var_env_new`, `var_env_set`) | **keep (API/spec reference)** — `var()` is wired with `VAR_DEPTH = 8`. Audit #14/#28 predate the fix. |
| `cookie.blood` | `ui.blood:323,326,353` (`cookie_parse_set_cookie`, `Cookie.SESSION_MAX_AGE`, `cookie_default_path`) | **keep (API/spec reference)** — active RFC 6265 parser used by the shell; `cookie_jar.blood` is its storage layer. |
| `proxy.blood` | `builtins_call.blood`, `heap.blood`, `heap_member.blood`, `interp_ops.blood` (`proxy_ctor`, `proxy_handler`, `proxy_get`, `proxy_has`, …) | **keep (API/spec reference)** — ES2023 Proxy is implemented and called by the JS engine. |
| `Float` (`value_layout.blood:86`) | `style.blood:137,186`, `style_decl.blood:83`, `float_flow.blood:48-50`, `layout_block.blood:119` (`float_side_of(cst.float)`) | **keep (API/spec reference)** — parsed and applied in block layout. Audit #1/#28 ("nunca se aplica") are outdated. |

### 1.2 Zero non-test callers — from audit #28

| Module | Status | Reason |
|---|---|---|
| `clip.blood` | keep (API/spec reference) | Pure `ClipRect` stack for `overflow:hidden`; tested in `clip_tests.blood`, wiring pending (audit #1/#2). |
| `shadow.blood` | keep (API/spec reference) | CSS `box-shadow` Canvas painter; spec reference for H5 visual parity, tested. |
| `rborder.blood` | keep (API/spec reference) | Rounded-corner border rasterizer; spec reference, tested in `rborder_tests.blood`. |
| `round.blood` | keep (API/spec reference) | Rounded-rect fill/border primitives; spec reference, tested in `round_tests.blood`. |
| `columns.blood` | keep (API/spec reference) | CSS Multi-column Level 1 balancing helpers; no multi-column layout wired yet. |
| `grid.blood` | keep (API/spec reference) | CSS Grid track sizing (Level 1 §7.2/§12.6); lane `layout-port/grid_placement.blood` exists for later integration. |
| `justify.blood` | keep (API/spec reference) | Pure text-justification spacing; `text-align: justify` not wired. |
| `wrap.blood` | keep (API/spec reference) | Pure line-breaking helpers; currently inlined in `layout_inline_lines.blood`. |
| `tblauto.blood` | keep (API/spec reference) | CSS 2.1 §17.5.2.2 automatic table width distribution; `layout_table.blood` uses its own heuristic. |
| `gc.blood` | keep (API/spec reference) | Mark-and-sweep design note for a future JS shadow stack; no runtime graph owner yet. |
| `typedarr.blood` | keep (API/spec reference) | `TaBuf` backing store model for `ArrayBuffer`/`TypedArray`; JS builtins not wired to it. |
| `httprange.blood` | keep (API/spec reference) | RFC 9110 §14.1–14.4 byte-range helpers; no range requester in the shell. |
| `mime.blood` | keep (API/spec reference) | MIME sniffing (magic bytes + extensions); useful for `<img>`/download typing, tested. |
| `gzip.blood` | keep (API/spec reference) | RFC 1952 container reader on `std.compress`; transport currently decodes content-encoding itself. |
| `url.blood` | **candidate removal** | Superseded by `nav_resolve.blood:205` (`resolve_nav_strict`, used in `main.blood:422` and `ui.blood:407`); `url_tests.blood` covers the WHATWG subset. |
| `ui_page.blood` | **candidate removal** | Readable-text line extraction has no API or shell consumer; `ui.blood` renders the page bitmap instead. |
| `BackgroundLayer` (`value_background.blood:281`) | **candidate removal** | Superseded by `BgLayer` (`background_paint.blood:22`), which is what `Style.bg_layer` (`style.blood:145`), `style_decl.blood:134` and `paint.blood:111` actually use. |

## 2. Additional zero-caller modules found by static grep

Not in audit #28; same criterion (no non-test caller in `blood/src/`).

### 2.1 `candidate removal`

| Module | Reason |
|---|---|
| `xml.blood` | Tolerant XML subset parser producing `Dom`; HTML is the only document parser used by the shell. |
| `dither.blood` | Floyd–Steinberg dithering / quantization; no PNG encoder or display pipeline calls it. |
| `palette.blood` | Median-cut quantization for image encoding; no encoder calls it. |
| `pfilter.blood` | PNG row *encoding* filter (inverse of `png_dec.blood`); only `png.blood` writer could call it. |
| `shorthand.blood` | CSS shorthand expansion (`sh_expand`); `style_decl.blood` parses shorthands directly. |
| `datefmt.blood` | Proleptic Gregorian date math; JS `Date` uses `builtins_date.blood` / `js_tests_date.blood`. |

### 2.2 `keep (API/spec reference)`

| Module | Reason |
|---|---|
| `bidi.blood` | UAX #9 paragraph reordering; RTL text support pending, tested in `bidi_tests.blood`. |
| `color2.blood` | Extended CSS Color 4 parsing; `style_color.blood` handles the current subset. |
| `contrast.blood` | WCAG 2.x relative luminance / contrast; accessibility work pending. |
| `deco.blood` | Text-decoration painting (`paint_text` in `paint.blood` draws its own underline/strike). |
| `hdr.blood` | Radiance HDR decoder; image-format coverage, tested. |
| `ico.blood` | ICO/CUR decoder; favicon support pending, delegates to `png_dec.blood` / `bmp_dec.blood`. |
| `jsmath.blood` | Pure ECMA-262 numeric conversions; shared reference for Math builtins / typed arrays. |
| `keyframes.blood` | `@keyframes` data model and `animation` shorthand; CSS Animations pending. |
| `media2.blood` | Richer Media Queries 4 sibling of `css_media.blood`; `@media` integration target. |
| `numfmt.blood` | ECMA-262 `Number::toString` / `toFixed`; JS number formatting reference. |
| `opacity.blood` | Group-opacity Canvas compositing; display-list `OpacityGroup` pending integration. |
| `png.blood` | PNG writer (RGBA8 + CRC-32); golden-image / screenshot export reference. |
| `ppm.blood` | Netpbm PBM/PGM/PPM decoder; image-format coverage, tested. |
| `qoi.blood` | QOI decoder; image-format coverage, tested. |
| `selector2.blood` | Functional/relational pseudo-class helpers; CSS selector conformance target. |
| `ser.blood` | HTML serializer for the arena `Dom`; spec/roundtrip reference, tested. |
| `svgshape.blood` | SVG shape attributes → integer geometry; SVG integration target. |
| `tga.blood` | TGA decoder; image-format coverage, tested. |
| `transform.blood` | 2D CSS transforms in integer arithmetic; transform integration target. |
| `utf8.blood` | WHATWG Encoding UTF-8 decoder with maximal-subpart replacement; security-relevant spec reference. |
| `properties_calc_helpers.blood` | `expand_calc_four` helper (`cruor_css`), ported spec reference. |
| `properties_shadow_parse.blood` | Border-radius / shadow value parsers and layer caps (`cruor_css`), ported spec reference. |
| `value_mask.blood` | Computed `mask-image` layer values (`cruor_css`), CSS Masking 1 reference. |
| `sandbox_launch.blood` | Pure `cruor_sandbox` launcher API (mode tokens, policy env); the real headless enforcement now goes through `ui.Landlock` / `sandbox_linux.c` (#33), while `--ui` stays unsandboxed. |
| `sandbox_linux_decision.blood` | Pure Linux Landlock decision helpers; ABI types now available via the `ui.Landlock` FFI (#33). |
| `sandbox_macos_sbpl.blood` | Pure macOS Seatbelt SBPL profile builder; `sandbox-exec` spawn blocked by FFI. |
| `core_terminal_text.blood` | Terminal-escape sanitizer (issue #2309); security filter reference. |

### 2.3 Test infrastructure (`keep (API/spec reference)`)

`core_test_helpers.blood`, `core_validation.blood`, `html5lib_runner.blood`,
`cssport_smoke.blood`, `smoke.blood` — helpers and compile-smoke tests consumed
only by `*_tests.blood` files; keep for the conformance suites.

## 3. Notes

- `BackgroundLayer` is a dead *type*, not a dead file: `value_background.blood`
  stays because its other types (`Gradient`, `BackgroundRepeat`, …) are active.
- `Float` and `BackgroundLayer` are type-level entries; all other rows are
  `.blood` modules in `blood/src/`.
- Removal candidates are deliberately **not deleted** in W6: the ledger and
  test inventory are frozen until a dedicated cleanup WP updates
  `tools/audit_coverage.py` and the test manifest.
