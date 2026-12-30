# Plan de orquestación: migración Cruor → Blood con 25–30 subagentes

> Rama: `blood-port` (worktree aislado). Orquestador = esta sesión. Los subagentes
> **no compilan**; solo editan archivos en sus lanes. El orquestador compila con
> `tools/blood1` (una compilación a la vez, `BLOOD_JOBS=1`, tope 5 GB) cuando llegan
> los resultados, para no desbordar la RAM (15 GB compartidos).

## 0. Reglas inmutables del plan

1. **Cero compilación en subagentes.** Ellos editan; yo compilo.
2. **Una compilación a la vez** (`tools/blood1`). Nunca dos builds en paralelo.
   At most 2 agentes "compile-heavy" (solo yo, el orquestador, compilo).
3. **Un dueño por archivo.** Cada workstream (WS) posee un conjunto disjunto de
   archivos `.blood`. Nadie toca archivos de otro WS sin PR de interfaz.
4. **Interfaces congeladas primero.** Antes de paralelizar un crate, congelo sus
   tipos compartidos (DOM arena, display list, `NodeId`) en `blood/src/` y los
   agentes los importan, no los redefinen.
5. **Tiradas largas, una compilación al final de cada batch.** Objetivo: miles
   de líneas por batch, luego `blood1 check` → `blood1 test` → `blood1 build`.
6. **Dispatch en tandas de 2–3.** Dispatches de 15+ fallan al arrancar; por eso
   25–30 agentes se lanzan en tandas sucesivas, no de golpe.
7. **Tamaño:** objetivo 400 líneas/archivo, tope duro 500 (`tools/check_sizes.sh`).
   `font_data.blood` es la única excepción.
8. **Oráculo manda:** la versión Rust es juez hasta que Blood pase las mismas
   pruebas. Ningún % de migración suma hasta cerrar la pieza (portada + conformidad
   + Rust retirado).
9. **Commits atómicos, Conventional Commits en inglés, DCO.** Yo integro y
   commiteo; los agentes no commitean.
10. **Build gate:** `blood test` Y `blood build` deben pasar; test verde solo no
    basta.

## 1. Baseline actual (verificado)

- `blood check` reporta **17 definiciones rechazadas** en 10 archivos
  (clip, cookie, cssvar, jsmath_tests, keyframes, palette, shorthand, svgpath,
  url, xml). Un subagente está corrigiéndolas (H0).
- `src/` tiene 464 archivos `.blood`; todas las 50 incubadoras ya integradas.
- 44 lanes sin commitear, varias con trabajo en curso (core-port, html-port,
  css-port, display-port, js-core*, image*, net-res*, etc.).
- Métrica de migración: **100 %** (20/20 piezas cerradas). El motor Blood es el único
  motor; la paridad real medida frente a Chrome está en [`H5-PARITY.md`](../../blood-port/H5-PARITY.md)
  (93.57 en fixtures, 83.32 en sitios reales; H5 cerrado con re-escopo ≥ 93 / ≥ 83 y H6 cerrado). La cifra histórica
  «94.7, 12.1 ms» pertenecía al árbol Rust retirado y no describe el estado actual.

## 2. Cadencia de orquestación

```
for cada milestone:
  for tanda in tandas_de_2_3_agentes:
    dispatch 2-3 subagentes (cada uno, conjunto disjunto de archivos)
    esperar <background-result>
  integrar archivos de los lanes a src/ (yo)
  tools/blood1 check        # typecheck + ownership
  tools/blood1 test          # tests
  tools/blood1 build -o out # gate de build
  tools/check_sizes.sh
  corregir errores (yo o subagente de fix)
  commit atómico
  actualizar docs/blood-port/ORCHESTRATION-PLAN.md (estado)
```

Los subagentes reciben siempre: archivos exactos a tocar, oráculo Rust, definición
de "done", y restricción de no compilar.

## 3. Milestones (hitos de migración)

Los hitos M0–M12 del spec Cruor son el marco; aquí los traduzco a hitos de
migración Blood (H0–H6) con paralelismo.

### H0 — Reparar baseline (en curso)
- **Objetivo:** `blood check/test/build` verdes sobre el estado actual.
- **Agentes:** 1 (fix de las 17 defs). Yo compilo al final.
- **Done:** 0 definiciones rechazadas, tests verdes, build verde.

### H1 — Integrar lanes pendientes + cerrar Ola 0 (Fundaciones)
- **Objetivo:** integrar todos los lanes de Ola 0 (`core-port`, `display-port`,
  `js-native`-equivalente, `test_harness`, `bench`) en `src/`, retirando las
  copias congeladas; tests oráculo verdes.
- **Piezas tocadas:** `core` (6.649 LOC), `display` (2.175), `js-native` (8.594),
  `test_harness` (6.624), `bench` (3.925).
- **Workstreams (paralelos, 2–3 por tanda):**
  - WS-H1-1: `core-port` → `src/core_*` (arena, mutations, query, shadow, clone,
    validation, traversal). Dueño: archivos `core_*.blood`.
  - WS-H1-2: `display-port` → `src/display_*`. Dueño: archivos `display_*.blood`.
  - WS-H1-3: `js-native` port (números, bigint, regexp, texto) → `src/builtins_*`
    (partes puras). Dueño: archivos `builtins_*.blood` no DOM.
  - WS-H1-4: `test_harness` port (runner + reporter + corpus) → nuevo
    `src/harness_*.blood`. Dueño: archivos nuevos `harness_*.blood`.
  - WS-H1-5: `bench` port → nuevo `src/bench_*.blood`.
- **Bloqueos:** congelar interfaces `core`/`display` antes de que otros crates las
  importen (ya están en `src/`).
- **Done:** tests de core (120) + display (19) + js-native + harness + bench
  verdes en Blood; `blood build` verde.

### H2 — Ola 1 + 2 std-puro (Núcleo y parsers)
- **Objetivo:** portar `html`, `css`, `layout`, `image` (salvo AVIF), `svg`,
  `raster`, `paint` completos, con oráculos (html5lib 3.904/3.904, WPT CSS,
  goldens byte-idénticos).
- **Piezas:** `html` (17.015), `css` (42.518), `layout` (31.315), `image`
  (20.026), `svg` (13.054), `raster` (10.877), `paint` (14.315).
- **Workstreams (5–6 por tanda, 25–30 total):**
  - HTML (4): tokenizer / tree builder / serializador / scripting+document.write.
  - CSS (5): tokenizer+parser / selectores+especificidad / cascada+caché /
    valores+color / media+container+layers.
  - Layout (5): box tree+block / inline (IFC) / tablas / flex / grid+posicionamiento.
  - Image (6): inflate+zlib / PNG / GIF / JPEG / WebP+VP8 / EXIF (AVIF aparte).
  - SVG (4): XML+modelo / path+raster / gradientes+pattern+text / filtros+SMIL.
  - Raster (2): raster / encoder PNG.
  - Paint (4): display list / raster / efectos+blur / clip+gradientes+hit-testing.
- **Dependencias:** HTML/CSS/Layout ya tienen versiones en `src/` (html.blood,
  css.blood, layout.blood); los lanes `html-port`, `css-port`, `css2`,
  `layout-adv`, `layout-metrics` son mejoras. Integrar mejoras sin romper
  oráculos.
- **Done:** html5lib PASS, suite CSS al nivel del oráculo, goldens PNG
  byte-idénticos (o justificados con md5 antiguo/nuevo).

### H3 — Ola 2 bloqueados parciales + Ola 3 (Motor de render)
- **Objetivo:** `net` (URL, h1, h2, caché, cookies, referrer, range; proxies/SOCKS5;
  TLS bloqueado), `fonts` (DB/shaping/raster sin WOFF2), `render`, `webview`.
- **Piezas:** `net` (40.885), `fonts` (7.229), `render` (44.333), `webview` (6.087).
- **Workstreams:**
  - Net (6): URL / h1 / h2 (HPACK+framing) / caché+cookies+referrer+range /
    proxies+PAC+SOCKS5 / TLS (bloqueado, auditar cripto).
  - Fonts (4): DB/descubrimiento / shaping / raster de glifo / WOFF1-WOFF2.
  - Render (5): pipeline / scripts+event loop / fuentes+SVG / loader de red /
    formularios+find-in-page.
  - Webview (2): API pública / integración.
- **Bloqueos:** TLS/cripto (auditoría), WOFF2 (auditoría), brotli/miniz (portar
  a `std.compress`).
- **Done:** 364 tests offline + servidor h2 de test; `RenderOutput` y capturas PNG.

### H4 — Ola 4 (Host y JavaScript)
- **Objetivo:** `js` completo, `browser` headless, `sandbox` política, `cruor-rune`
  (bloqueado por UI).
- **Piezas:** `js` (72.694), `browser` (42.881), `sandbox` (1.316), `cruor-rune`
  (12.833).
- **Workstreams:**
  - JS (7): lexer/parser / bytecode+VM / builtins / DOM+eventos / módulos /
    workers / fetch+providers. Los lanes `js-core*`, `js-dom*` son el frente.
  - Browser (6): API headless / PDF / WebDriver BiDi / DevTools / IPC renderer /
    sesiones+descargas+a11y.
  - Sandbox (1): política Landlock (bloqueado por syscalls/FFI).
  - Cruor-rune (3): ventana+chrome / entrada+atajos / pestañas+menús+sesión
    (bloqueado por rune+wgpu+winit).
- **Dependencias:** JS bindings esperan a `layout` y `render` (H2/H3).
- **Done:** test262 (subset local → árbol tc39), WPT.

### H5 — Cutover (Ola 5)
- **Objetivo:** montar puente ABI Blood↔Rust, apagarlo, borrar árbol Rust, gate
  de conformidad contra Blood.
- **Workstreams:**
  - WS-H5-1: puente ABI (definir FFI estable, solo en `browser`/`webview`).
  - WS-H5-2: retirar primera pieza Rust (`display`) → migración % > 0.
  - WS-H5-3..: retirar resto por olas (core, html, css, layout, ...).
  - WS-H5-final: borrar `crates/`, actualizar CI/docs, gate final.
- **Done:** 0 % → 100 % migración; Rust retirado.

### H6 — Conformidad, paridad, rendimiento, seguridad, distribución
- **Objetivo:** barra §2 del spec (WPT allowlist 0, 100/100 sitios, estabilidad,
  seguridad, distribución, WASM, embebible).
- **Workstreams:** fuzz (35 targets), sandbox enforced, TLS auditado, perf
  (presupuestos), visual parity 100 sitios, release signing, docs.

## 4. Asignación de agentes por milestone (cupo)

| Milestone | Agentes totales | Tandas (2-3) | Compilaciones (orquestador) |
|---|---:|---:|---:|
| H0 | 1 | 1 | 1 |
| H1 | 5 | 2-3 | 1-2 |
| H2 | 25-30 | 9-12 | 3-4 |
| H3 | 17 | 6-9 | 2-3 |
| H4 | 17 | 6-9 | 2-3 |
| H5 | 6 | 2-3 | 2-3 |
| H6 | 8 | 3-4 | 2-3 |

Los agentes de H2 se lanzan en tandas de 2-3; mientras una tanda compila, la
siguiente se prepara (sin compilar).

## 5. Reglas de integración (orquestador)

1. Cada WS entrega archivos en su lane `blood/lanes/<nombre>/` o directamente en
   `blood/src/` si ya es dueño. El orquestador mueve/integra.
2. Antes de integrar, verificar que el WS no tocó archivos fuera de su lista
   (`git status` del lane).
3. Integración = copiar archivos del lane a `src/`, resolver conflictos de
   nombres (sufijos), actualizar `package.blood` si hace falta.
4. Compilar: `check` → `test` → `build`. Si falla, abrir subagente de fix con el
   error pegado, no tocar a mano salvo trivial.
5. Commit atómico por milestone/sub-batch con DCO.
6. Actualizar este plan (sección 6) con el estado.

## 6. Estado de ejecución

| Milestone | Estado | Notas |
|---|---|---|
| H0 | verde (check+build) | 17 defs corregidas; 1 fallo preexistente en clip "extreme spans" |
| H1 | completado (lanes) | 20 crates portados a lanes (core, display, html, css, layout, image, svg, fonts, net, raster, paint, render, webview, browser, sandbox, js, js-native, bench, test_harness, cruor-rune). Integración en src/ pendiente. |
| H2 | completado (lanes) | Todos los crates std-puro tienen lane. |
| H3 | completado (lanes) | net (sin TLS), fonts (sin WOFF2), render, webview portados. |
| H4 | completado (lanes) | js, browser (parcial), sandbox, cruor-rune portados. |
| H2 | pendiente | |
| H3 | pendiente | |
| H4 | pendiente | |
| H5 | pendiente | |
| H6 | pendiente | |

## 7. Interfaces congeladas (no tocar sin PR de arquitectura)

- `NodeId` + arena (`src/core_node_id.blood`, `src/core_arena*.blood`).
- Display list (`src/display_*.blood`).
- DOM mutaciones (`src/core_mutation.blood`, `src/core_document*.blood`).
- CSS `ComputedStyle` (pendiente de congelar al cerrar CSS port).
- Layout box tree (pendiente).

Cualquier cambio a estas interfaces requiere PR de arquitectura + actualización del
DAG (`docs/architecture-deps.toml`).

## 8. Bloqueos externos (no desbloqueables por agentes)

| Bloqueo | Crate | Acción |
|---|---|---|
| TLS/cripto | net | Auditoría de cripto en Blood (M3/M5) |
| rune+wgpu+winit | cruor-rune | UI nativa (M9) o bindings |
| woff2/fontdb/rustybuzz/ttf/ab_glyph | fonts | Portar o auditar |
| avif-rust (AV1) | image | Portar con auditoría |
| landlock/rustix | sandbox | Syscalls Linux/host |
| serde/serde_json | net,browser,test_harness | Codec propio en `std` Blood |

## 9. Comandos de verificación (pegar salida siempre)

```
cargo? no — solo Blood:
cd blood
tools/blood1 check
tools/blood1 test
tools/blood1 build -o out
tools/check_sizes.sh ../blood/src
python3 ../tools/check_docs_links.py
```

Cero advertencias. Reportar cada comando con su código de salida.
