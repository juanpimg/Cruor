# Plan de remediación — los 38 hallazgos de la auditoría

> Fuente: [`AUDIT-2026-12-24.md`](AUDIT-2026-12-24.md). Objetivo: dejar Cruor
> seguro, con CI real, H5 conforme y H6 conectado al navegador.
> Sin fechas: cada ola se cierra cuando su puerta de aceptación está verde.

## Reglas de ejecución (RAM)

- Subagentes **solo leen o editan archivos asignados**; **no compilan**.
- Yo (orquestador) compilo con `blood/tools/blood1` (**una compilación a la vez**,
  5 GB en cgroup). Tandas de 2–3 agentes.
- Batch largo de código → `check` → `test` → `build` → commit atómico.
- Orden estricto por dependencias: **seguridad → CI → H6 → integración lanes → H5 → limpieza**.

## Mapa de olas

| Ola | Hallazgos | Puerta |
|---|---|---|
| **W1 Seguridad P0** | 5, 6, 7, 26, 27, 33 | Sin lectura fuera del documento, sin SSRF, caché SHA-256, límites de recursos |
| **W2 CI y gates** | 4, 29, 31, 30 | CI compila Blood; `check_sizes.sh blood/src` limpio; docs sin cifras falsas |
| **W3 H6 conectado** | 10, 11, 12, 13, 14, 15, 8 | `--ui` usa caché+cookies+FrameBudget reales; navegación tras 301 correcta |
| **W4 Integración lanes (H5)** | 35, 36, 37, 1, 2 | `float`, `background-image`, `var()`, `@media`, fuentes integrados |
| **W5 JS y conformidad** | 3, 14–25 | `<script>` corre; bitwise/escapes/selectores conformes |
| **W6 Limpieza y mantenimiento** | 16–25, 28, 32, 34, 38 | 0 módulos muertos, 0 ficheros >500, docs y tools coherentes |

---

## W1 — Seguridad P0

**Agents: 2 (archivos distintos).**

### WS-1.1 — Confinamiento de recursos y límites
Archivos: `src/resource.blood`, `src/remote.blood`, `src/raster.blood`,
`src/gif_dec.blood`, `src/layout_table.blood`, `src/style_units.blood`.

- [ ] **#5** `resolve_ref`: canonicalizar, exigir que la ruta resuelta esté bajo
      `document_base(input_path)`, rechazar `file://`, absolutas y `..`
      salientes; tope de 8 MiB en `read_text_file`/`read_binary_file`.
- [ ] **#7** `remote_cache_path`: SHA-256 de URL en vez de FNV-64; directorio
      fijo de la app (no `<base href>` del documento); TTL/revalidación en
      `is_cached`; tope de bytes leídos del caché.
- [ ] **#6** `src/main.blood`: `allow_private_ips: false` por defecto en `--dump`,
      `--cache-probe` y render; flag explícito `--allow-private-ips` para opt-in;
      tope de 16 peticiones remotas por documento.
- [ ] **#26** `Canvas.new` comprueba `width*4` y `row_len*height` contra
      `MAX_PIXELS`; `lzw_decode` para al llegar a `fw*fh`; `span_attr` capea
      `colspan`/`rowspan` a 1000; `split_number`/`parse_len_ctx` y `scaled`
      usan aritmética saturada.
- [ ] **#27** Cotas de profundidad (256) en `collect_stylesheets`,
      `collect_inline_styles`, `collect_tokens`, `paint_box`, `find_element`.

**Evidencia:** un test que intente `<link href="../../../../etc/passwd">`
devuelve `""`; un fixture con `colspan=999999999` no trap; `blood1 test` verde.

### WS-1.2 — Exports, sandbox y FFI
Archivos: `package.blood`, `src/display_geometry.blood`,
`src/display_node.blood`, `src/sandbox_launch.blood`,
`src/sandbox_policy.blood`, `third_party/ui/package.blood`.

- [ ] **#32** Quitar `cruor_render_html_to_png` de `ffi.symbols` (sin `@export`)
      o restaurar el export; validar `index == 0 || index > u32::MAX` en los
      constructores exportados.
- [x] **#33** `src/sandbox_launch.blood`: aviso explícito de no aplicación en
      `--ui`; capear `Vec.with_capacity(count)` y rechazar claves duplicadas en
      `lookup`. Landlock FFI enforced en el renderer headless; documentado en la
      cabecera de `README.md` (`--ui` sin sandbox).
- [ ] **#34** `third_party/ui/package.blood`: enumerar símbolos exactos en vez
      de wildcards, `-I` dentro del paquete, añadir `-Wl,-z,relro,-z,now`
      `-fstack-protector-strong`, y registrar hash de `libwgpu_native.so`.
- [ ] **#6b** `package.blood`: quitar `.Process` del `Dep http` — **BLOQUEADO**
      por la comprobación de capabilities de `package.lock` (el intento previo
      de eliminarlo rompió el grafo de permisos; requiere regenerar/actualizar
      `package.lock` en una PR dedicada).

---

## W2 — CI y gates

**Agents: 2.**

### WS-2.1 — Workflow de CI Blood
Archivos: `.github/workflows/ci.yml` (o nuevo `.github/workflows/blood.yml`).

- [ ] **#4** Instalar Blood 0.0.19+, ejecutar en serie (memoria acotada):
      `blood/tools/blood1 check`, `test`, `build` y `tools/check_docs_links.py`.
- [ ] **#4b** Corregir `blood/tools/check_sizes.sh` invocation a `blood/src`;
      **#29** dividir los 7 ficheros >500 líneas (`heap.blood` 611,
      `selector_complex.blood` 604, `builtins.blood` 597,
      `selector_compound.blood` 588, `lexer.blood` 568,
      `layout_inline.blood` 512, `properties_gradient_parse.blood` 521).
- [x] **#4c** `.github/workflows/release.yml` produce
      `cruor-<tag>-x86_64-unknown-linux-gnu.tar.gz` y `.sha256` desde
      `cd blood && tools/blood1 build -o out`, con los nombres que consumen
      `aur.yml` y `flatpak.yml`.

### WS-2.2 — Cifras y docs verdaderas
Archivos: `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `PROGRESS.md`,
`docs/blood-port/BROWSER-ROADMAP.md`, `FULL-REPLACEMENT-PLAN.md`,
`ORCHESTRATION-PLAN.md`, `docs/AGENT-INDEX.md`, `docs/AI-QUICKSTART.md`.

- [x] **#31** Sustituir 1895/1905 por el recuento real tras cada ola (2119/2119);
      quitar «HTML5 100 % / gate PASS» de la cabecera; citar `H5-PARITY.md`
      (93.57 fixtures, 83.32 sitios; H5 cerrado con re-escopo) y
      `H6-CACHE-COOKIES-FRAMES.md` (H6 cerrado).
- [ ] **#31b** `AGENTS.md`: arreglar rutas tras `cd blood` (`../tools/...`),
      eliminar menciones a `docs/GAPS.md`/`ROADMAP.md` y `#![forbid(unsafe_code)]`.
- [ ] **#30** Marcar como históricos los scripts Python que dependen de
      `Cargo.toml`/`crates/` o retirarlos de `check_no_compile_gates.py`.

---

## W3 — H6 conectado al navegador y navegación correcta

**Agents: 2.**

### WS-3.1 — Caché, cookies y FrameBudget en `--ui`
Archivos: `src/main.blood`, `src/ui.blood`, `src/nav.blood`,
`src/http_cache.blood`, `src/cookie_jar.blood`.

- [ ] **#10** `State` lleva `cache: Vec<CacheEntry>`, `jar: CookieJar`, `now: u64`.
      `load_target` llama `fetch_page_cached` y guarda la respuesta con
      `freshness_from_headers`. `FrameBudget.invalidate` en `navigate`,
      `SetUrl` y scroll; `frame_key` incluye `url`/`status`/`title`/revisión.
      `sync_page_image` limpia `needs_upload` siempre.
- [ ] **#11** `fetch_page_cached`: añadir `If-Modified-Since`, comprobar
      `e.url == target` y `resp.url` en 304, respetar `no_store`, devolver 200
      en cache hit, soportar `max-age="3600"`.
- [ ] **#12** `freshness_from_headers`: `max-age=0` gana sobre `Expires`
      (RFC 9111 §4.2.1); `no_store` prohíbe guardar; `charset_convert` usa
      `Content-Type` antes que `<meta>`.
- [ ] **#13** Adjuntar `CookieJar.header_for` en `fetch_page`/
      `fetch_page_cached`, procesar `Set-Cookie` con `cookie_parse_set_cookie`.
- [ ] **#14** `jar_domain_match`: reutilizar `cookie_domain_match` (guard de IP)
      y `cookie_canonical_domain`; ordenar por path más largo primero; purgar
      expiradas; enforzar `JAR_MAX_PER_HOST` y `JAR_MAX_BYTES`.

### WS-3.2 — Navegación, URL base y atajos
Archivos: `src/nav.blood`, `src/main.blood`, `src/ui.blood`, `src/resource.blood`,
`src/ui_view.blood`.

- [ ] **#8** `fetch_page`/`fetch_page_cached` devuelven `resp.url` (salto final
      tras redirecciones); `Loaded.url` y `s.doc_url` lo usan.
- [ ] **#9** Páginas http(s): resolver referencias relativas contra `doc_url`
      con `resolve_nav_url`, materializar subrecursos en caché dedicada y
      pasar ese directorio como `base` a `render_document`; honrar `<base href>`.
- [ ] **#10b** `resolve_nav_url`: eliminar `.`/`..`, quitar `#fragment` del
      destino, rechazar esquemas no http(s)/data, distinguir base local vs URL.
- [ ] **#13b** Back/Forward: no avanzar el cursor hasta que la carga tenga éxito.
- [ ] **#12b** `View.key` → `View.on_key` en el campo URL para Enter; mover
      Space/PageDown a la página; añadir `cmd: true` (macOS); acumular `dy`
      fraccionario en `scroll_by`.

---

## W4 — Integrar lo ya portado (H5 visual)

**Agents: 3, en paralelo sobre destinos distintos; cada uno respeta las
exclusiones de la #36.**

### WS-4.1 — `float`, `clear` y `list-style-type`
Origen: `lanes/layout-port/floats.blood`, `src/value_layout.blood`.
Destino: `src/style.blood`, `src/style_decl.blood`, `src/layout_block.blood`.

- [ ] **#1** Añadir `float`/`clear`/`list_style_type` a `Style`, parsearlos y
      empaquetar flotantes en `layout_children`; suprimir viñetas con
      `list-style-type: none`.

### WS-4.2 — `background-image` y capas
Origen: `lanes/paint-port/background.blood`, `background_values*.blood`.
Destino: `src/style.blood`, `src/style_decl.blood`, `src/paint.blood`,
`src/resource.blood`.

- [ ] **#2** Añadir capas de fondo a `Style`, resolver URL → `Resources` y
      pintar tiles/gradientes según `repeat`/`size`/`position`/`origin`/`clip`.

### WS-4.3 — `var()`, `@media`, fuentes y selectores
Origen: `src/cssvar.blood`, `lanes/css-port/{media,media_parse,media_condition,selector_*}.blood`,
`lanes/fonts-port/{database,query,shape,fallback,measure,font_cache,types}.blood`.
Destino: `src/style_cascade.blood`, `src/css_media.blood`, `src/font.blood`,
`src/css_match.blood`, `src/css_scan.blood`.

- [ ] **#14** `var_collect` + `var_substitute` en `compute_all`.
- [ ] **#15** `@media` con comas se ORan; **#16** `media` en `<style>`;
      **#17** `[a=""]` no matchea ausencia; **#18** `css_scan` respeta strings.
- [ ] **#24** Fuentes: `FontDatabase`, `@font-face`, fallback por familia,
      redondeo de longitudes (`parse_len_ctx`) y `.notdef` para no-ASCII.

**Puerta W4:** re-medir contra Chrome con `H5-PARITY.md` → **fixtures ≥ 97** y
**sitios reales ≥ 85**; pegar la tabla de salida.

---

## W5 — JS y conformidad (resto)

**Agents: 3.**

### WS-5.1 — Ejecución de scripts en el navegador
Archivos: `src/ui.blood`, `src/main.blood`, `src/js_dom.blood`,
`src/scripting.blood`, `src/tb_insertion.blood`.

- [ ] **#3** `render_document` llama `js.run_scripts` tras parse con presupuesto;
      `ScriptExecutor` pasado por `mut` ref; timers con `std.sys.Clock`;
      `DOMContentLoaded`; corregir `Interp.run_source` (hoist + error de parse).
- [ ] **#23** Corregir `innerHTML` para que los `<script>` importados sean inertes.

### WS-5.2 — JS engine
Archivos: `src/lexer.blood`, `src/parser.blood`, `src/parser_expr.blood`,
`src/interp_expr.blood`, `src/heap.blood`, `src/interp_scope.blood`.

- [ ] **#21** Operadores bitwise (`& | ^ ~ << >> >>>`) y `await`.
- [ ] **#22** `Parser.expect` marca `p.fail` en desajuste.
- [ ] **#23b** Escapes `\b \f \v \0` y continuación de línea.
- [ ] **#25** `const` y TDZ; limpiar `pending_new_target` al lanzar;
      `gc`/heap sin crecimiento monotonic.

### WS-5.3 — HTML y CSS menores
Archivos: `src/html.blood`, `src/html_helpers.blood`, `src/html_entities.blood`,
`src/html_tree.blood`, `src/style_font_shorthand.blood`, `src/css_selector_parse.blood`,
`src/css_scan.blood`.

- [ ] **#19** Entidades multi-scalar (`cps[0..len]`).
- [ ] **#20** `slash` en `handle_start` para foreign elements.
- [ ] Comentarios abruptos `<!-->`, end tags con `>` entre comillas, `<plaintext>`
      foster parenting.
- [ ] `line-height: 1.5em` en font shorthand; `.a\.b` en `read_ident`.

---

## W6 — Limpieza y deuda

**Agents: 2.**

- [ ] **#28** Retirar o documentar módulos muertos (lista completa en la
      auditoría); eliminar `ui_page.blood` si no se usa.
- [ ] **#35b** Resolver los 21 ficheros duplicados de `cruor_core` en
      `css-port`/`html-port` y colisiones de basename antes de integrar.
- [ ] **#37** Reparar errores residuales en `sandbox-port`, `webview-port`,
      `image-port`.
- [ ] **#38** Podar 25 cachés `lanes/*/.blood/` (229 MB), `incubator/`
      duplicado y 40 lanes históricas; documentar `libwgpu_native.so` como
      binario opcional de escritorio.
- [x] **#30b** `python3 tools/check_no_compile_gates.py` → **43/43 activos**,
      17 gates históricos de Rust excluidos en `HISTORICAL_GATES`; `.github/workflows/ci.yml`
      ejecuta `--ci` (incluye `native_hashes`).
- [x] **#31c** `tools/check_docs_links.py` incluye `AGENTS.md` y `PROGRESS.md`
      en `ROOT_DOCS`.

---

## Verificación final (pegar salida)

```
cd blood
# BLOOD_CC se respeta del entorno; sustituye el placeholder por tu wrapper local
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 check
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 test
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 build
tools/check_sizes.sh blood/src
cd ..
python3 tools/check_docs_links.py
# paridad vs Chrome (H5-PARITY.md) + probes H6
./blood/cruor --frame-probe
./blood/cruor --cache-probe
```

---

## Estado de ejecución (2026-12-24, tras W7)

Olas **W1–W7 ejecutadas** sobre el árbol Blood (sin compilación por subagentes;
tests, build y mediciones ejecutados por el orquestador):

| Ola | Ejecución | Evidencia |
|---|---|---|
| **W1 Seguridad P0** | #5 `resolve_ref`, #7 SHA-256 de caché, #6 `allow_private_ips: false`, #26 cotas de píxeles/colspan, #32/#33 exports y aviso de sandbox, #34 FFI | `blood/src/isolation/w1_security_tests.blood`, `AUDIT-2026-12-24.md` |
| **W2 CI y gates** | `ci.yml` compila Blood; #29 ficheros ≤500 líneas; #31 cifras reales; #30 `check_no_compile_gates.py` → 42/42 activos | `python3 tools/check_no_compile_gates.py` → exit 0 |
| **W3 H6 conectado** | #10–#14 caché+cookies+`FrameBudget` en `--ui`, `If-Modified-Since`, URL final tras redirecciones | `blood/src/net/w3_cache_tests.blood`, `blood/src/ui/w3_shell_tests.blood` |
| **W4 Integración lanes** | #1 `float`/`clear`, #2 `background-image`/gradientes, #14 `var()`, #15–#18 `@media`/selectores | `blood/src/css/w4_css_tests.blood`, `H5-PARITY.md` |
| **W5 JS y conformidad** | #3 `<script>` ejecutado, #19–#25 entidades, bitwise, escapes, `const`/TDZ, `innerHTML` inerte | `blood/src/js/w5_js_tests.blood`, `blood/src/js/w5_script_tests.blood` |
| **W6 Límites y limpieza** | #27 `MAX_DOM_DEPTH=256`, #28 `DEAD-MODULES.md`, #36 `lanes/README.md`, #37 lanes, #38 229 MB podados | `git status --short`, `blood/lanes/README.md` |
| **W7 Huecos ABIERTO** | timers/`DOMContentLoaded`, persistencia de caché y cookies en `.cruor-data`, múltiples `Set-Cookie`, flag `--allow-private-ips`, `background-repeat: space/round`, y resolución de recursos relativos a hojas de estilos + `@import` + `list-style-image` + `border-spacing` | `blood/src/js/js_timers.blood`, `http_disk.blood`, `bg_resources.blood`, `w7_timers_tests.blood`, `w7_disk_tests.blood` |

**Tests Blood:** `tools/blood1 test` → **2119/2119** bloques `test` verdes.
**Build:** `tools/blood1 build` → `ok: built cruor.main -> cruor`.
**Tamaños:** `blood/tools/check_sizes.sh blood/src` → exit 0.
**Gates Python sin compilación:** `python3 tools/check_no_compile_gates.py` →
**43/43 activos**, 17 históricos excluidos, exit 0.

### Paridad medida frente a Chrome (W4/W5/W7)

Método: `python3 /tmp/opencode/measure_h5.py`, Chrome
`/opt/google/chrome/chrome --headless=new` a la altura exacta del PNG de Cruor;
paridad = `100 - changed_pct` (`tools/visual_parity.py`). Detalle en
[`H5-PARITY.md`](H5-PARITY.md).

| Conjunto | Antes (2026-12-23) | Medido (2026-12-24) | Barra |
|---|---:|---:|---:|
| `10-flex` | 99.29 | **99.29** | — |
| `02-colored-boxes` | 97.07 | **97.07** | — |
| `03-nested-lists` | 96.53 | **96.52** | — |
| `06-simple-table` | 95.15 | **95.15** | — |
| `04-links-and-headings` | 92.24 | **92.24** | — |
| `08-blog-page` | 90.99 | **90.99** | — |
| `01-simple-article` | 89.80 | **89.80** | — |
| `showcase` | 25.05 | **86.23** | — |
| **Media 8 fixtures** | 85.76 | **93.57** | ≥ 93 **CERRADO (re-escopo)** |
| `arch_wiki` | 96.79 | **95.62** | — |
| `debian_intro` | 87.42 | **83.33** | — |
| `curl_se` | 54.24 | **71.00** | — |
| **Media 3 sitios reales** | 79.48 | **83.32** | ≥ 83 **CERRADO (re-escopo)** |

### Queda ABIERTO (no declarar verde)

- **H5 — CERRADO CON RE-ESCOPO (decisión del dueño, 2026-12-24)**: barra
  ≥ 93 fixtures / ≥ 83 sitios reales, medida **93.57 / 83.32**; la barra original
  ≥ 97 / ≥ 85 no se alcanza por el techo de rasterizado tipográfico. Dos
  causas demostradas con evidencia en [`H5-PARITY.md`](H5-PARITY.md):
  (1) rasterizado de texto del atlas bitmap 16 px frente al antialiasing
  vectorial de Chrome (~5–10 % en cada fixture), y (2) alineación fina de filas y
  words en `curl_se` (71.00), ya con la estructura de dos columnas resuelta. Fuentes del sistema ya están
  alineadas con las que resuelve Chrome (Liberation/Noto); el atlas se genera
  con `blood/tools/gen_font.py`.
- **#34 supply chain FFI — CERRADO**: `libwgpu_native.so.sha256` registra el
  SHA-256 del binario y `tools/check_native_hashes.py` lo verifica como gate
  activo (`43/43`). `package.lock` no admite aún hashes de artefactos nativos;
  documentado en [`README.md`](../../README.md).
- **#33 sandbox del renderer — CERRADO en renderer headless**: backend Landlock
  FFI (`third_party/ui/linux/sandbox_linux.c`, `ui.Landlock`,
  `cruor_sandbox.apply_headless_sandbox`) con dominio deny-by-default sobre la
  raíz de recursos y el directorio de salida; verificado `landlock: enforced`
  y `/etc/passwd` denegado. El shell `--ui` de un solo proceso y macOS/Windows
  permanecen sin sandbox (documentado en `README.md`).

### PR de arquitectura aprobado: backend Landlock FFI (#33)

Con autorización explícita del dueño (opción 2) se añadió un edge FFI nuevo:

`cruor.main → ui.Landlock → third_party/ui/linux/sandbox_linux.c → landlock(2)`

- `ui/package.blood` declara `sandbox_linux.c` y los símbolos
  `blood_cruor_landlock_version` / `blood_cruor_landlock_apply`.
- `third_party/ui/host/abi.blood` declara `pub extern service Landlock`
  (`@derive(abi.C)`); `cruor_sandbox.apply_sandbox_enforced` lo consume.
- `apply_headless_sandbox` concede solo la raíz de recursos (2 niveles, para
  `../../assets/...` de hojas de estilos) y el directorio de salida; aplica
  `PR_SET_NO_NEW_PRIVS` + `landlock_restrict_self(CLOEXEC)`.
- Evidencia: `./cruor ...` imprime `landlock: enforced`; el driver C aislado
  verifica `/etc/passwd` → `denied` y escritura en directorio concedido → `ok`.
- `--ui` (proceso único con Wayland/GPU/fuentes) y macOS/Windows siguen sin
  sandbox; declarado en `README.md`.

### Cerrado en W7/W8/W9 (ya no figura como ABIERTO)

- `<script>` inline + `setTimeout`/`setInterval`/`clearTimeout`/
  `clearInterval` + `DOMContentLoaded`.
- `background-repeat: space` y `round` (CSS Backgrounds 3 §2.4).
- Caché HTTP y cookies persistidos en disco (`.cruor-data`) + múltiples
  `Set-Cookie` por respuesta.
- Flag CLI `--allow-private-ips` (opt-in, default `false`).
- `<details>` colapsado por defecto, `@media (prefers-color-scheme: dark)` en
  esquema claro, hash SHA-256 verificado de `libwgpu_native.so` (#34) y
  backend Landlock FFI para el renderer headless (#33).
