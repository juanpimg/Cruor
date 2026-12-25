# Mapa de migración Cruor: Rust → Blood

> Estado: mapa inicial (no ejecutable como plan). Fuente de verdad del código: el
> árbol Rust de este repo (~405.000 líneas `.rs` en 20 crates). Cada crate portado
> debe reproducir su oráculo Rust (tests + goldens + gate de conformidad) antes de
> retirar el original. Reglas de arquitectura: `AGENTS.md` y
> `docs/architecture-deps.toml` (el DAG se mantiene igual en Blood).

## Tabla por crate

Líneas = `.rs` contadas en `crates/<crate>`. Dificultad: baja / media / alta / bloqueado.

| Crate | Líneas | Rol | Deps Rust externas | Dificultad Blood | Ola | Reparto entre agentes | Oráculo Rust |
|---|---:|---|---|---|---|---|---|
| `core` | 6.649 | Arena DOM, `NodeId`, API de navegador | ninguna | baja: solo `std`, datos puros | 0 | 2: arena + mutaciones / API de documento y atributos | tests de invariantes y `validate_invariants` |
| `display` | 2.175 | Contrato de display list | ninguna | baja: tipos owned `Copy` | 0 | 1 | tests de contrato |
| `js-native` | 8.594 | Hoja sin deps del motor JS | ninguna | baja: `std` puro | 0 | 2-3 por módulo (números, bigint, regexp, texto) | suite propia de `js-native` |
| `test_harness` | 6.624 | Gate de conformidad (html5lib, WPT CSS) | serde, serde_json | baja: reemplazar serde por codec propio | 0 | 2: runner / reporter y corpus | gate PASS actual |
| `bench` | 3.925 | Benchmarks de parseo, estilo, layout, paint, PNG, JS | ninguna | **cerrado** (Blood) | 0 | 1 | filas de `bench` y presupuestos |
| `html` | 17.015 | Tokenizer de 84 estados, tree builder de 21 modos, serializador | ninguna | baja: `std` puro y corpus cerrado | 1 | 4: tokenizer / tree builder / serializador / scripting y `document.write` | html5lib-tests (tokenizer y árbol 3.904/3.904) |
| `css` | 42.518 | Tokenizer/parser CSS, selectores, cascada, `ComputedStyle`, colores, gradientes | ninguna (proptest en dev) | media: `std` puro, pero enorme y muchos subsistemas | 1 | 5: tokenizer/parser / selectores y especificidad / cascada y caché / valores y color / media, container y layers | WPT CSS Syntax y goldens de estilo |
| `layout` | 31.315 | Box tree, BFC/IFC, tablas, flex, grid, floats, sticky | ninguna (proptest en dev) | media: `std` puro, algoritmos entrelazados | 1 | 5: box tree + block / inline (IFC) / tablas / flex / grid + posicionamiento | goldens de layout y A/B de geometría |
| `image` | 20.026 | Decoders PNG, GIF, JPEG, WebP, inflate, EXIF, AVIF | avif-rust 0.3 | media: todo propio salvo AVIF (bloqueado) | 2 | 6: inflate/zlib / PNG / GIF / JPEG / WebP/VP8 / EXIF; AVIF aparte | fixtures píxel-exactos y tests de `image` |
| `svg` | 13.054 | Parser XML SVG, modelo, rasterizador vectorial, filtros, SMIL | ninguna | media: `std` puro, matemáticas de path | 2 | 4: XML/modelo / path y raster / gradientes, pattern y text / filtros y SMIL | goldens SVG de `render` |
| `fonts` | 7.229 | Descubrimiento, shaping, máscaras de glifo, fuentes web | fontdb, ttf-parser, rustybuzz, ab_glyph, woff2-patched, miniz_oxide, brotli | alta: 4 crates tipográficas + WOFF2 | 2 | 4: DB/descubrimiento / shaping / raster de glifo / WOFF1-WOFF2 | métricas y goldens de texto |
| `net` | 40.885 | URL, HTTP/1.1 y /2, TLS, caché, cookies, CORS, proxies, PAC, SOCKS5 | rustls, webpki-roots, brotli, serde, serde_json | alta: TLS/cripto sin auditar en Blood | 2 | 6: URL / h1 / h2 (HPACK + framing) / caché, cookies, referrer, range / proxies, PAC, SOCKS5 / TLS (bloqueado) | 364 tests offline y servidor h2 de test |
| `raster` | 10.877 | Rasterización de bajo nivel y PNG | ninguna | baja: `std` puro | 3 | 2: raster / encoder PNG | goldens PNG byte-idénticos |
| `paint` | 14.315 | Display list (Apéndice E), raster, efectos, gradientes, hit-testing | ninguna | media: `std` puro y muchas capas visuales | 3 | 4: display list / raster / efectos y blur / clip, gradientes y hit-testing | goldens byte-idénticos |
| `render` | 44.333 | Pipeline URL→PNG, scripts, event loop, fuentes y SVG E2E | ninguna (rustls y rcgen en dev) | media: orquestación; depende de `js` | 3 | 5: pipeline / scripts y event loop / fuentes y SVG / loader de red / formularios y find-in-page | `RenderOutput` y capturas PNG |
| `webview` | 6.087 | API embebible sin ventana | ninguna | baja-media: fachada sobre `render` | 3 | 2: API pública / integración | tests de `webview` |
| `js` | 72.694 | Runtime ECMAScript + bindings DOM, eventos, módulos, workers, fetch | getrandom | alta: el crate más grande y una VM propia | 4 | 7: lexer/parser / bytecode y VM / builtins / DOM y eventos / módulos / workers / fetch y providers | suite de `js` y conformidad propia |
| `browser` | 42.881 | Librería headless/native, PDF, WebDriver BiDi, DevTools, IPC, sesiones | serde, serde_json | alta: plataforma, IPC y serialización | 4 | 6: API headless / PDF / WebDriver BiDi / DevTools / IPC renderer / sesiones, descargas, a11y | tests de `browser` y capturas |
| `sandbox` | 1.316 | Política de aislamiento del renderer (Landlock) | landlock, rustix | bloqueado: syscalls Linux y FFI del SO | 4 | 1 | tests de política en Linux |
| `cruor-rune` | 12.833 | Shell interactivo por defecto | rune (taffy + wgpu + winit) | bloqueado: UI externa con GPU | 4 | 3: ventana y chrome / entrada y atajos / pestañas, menús y sesión | tests del shell (100+) |

## Olas

- **Ola 0 — Fundaciones.** `core`, `display`, `js-native`, `test_harness`, `bench`
  y el esqueleto del paquete Blood (`blood/package.blood`). Congela los contratos
  compartidos (DOM arena, display list) que el resto importa.
- **Ola 1 — Núcleo.** `html`, `css`, `layout`: los parsers y el árbol de estilo y
  layout sobre los que se apoyan todos los demás.
- **Ola 2 — Parsers y datos.** `image`, `svg`, `fonts`, `net`: entrada binaria,
  tipografía y red. Aquí viven los bloqueos de terceros.
- **Ola 3 — Motor de render.** `raster`, `paint`, `render`, `webview`: del display
  list al PNG y la API embebible.
- **Ola 4 — Host y JavaScript.** `js`, `browser`, `sandbox`, `cruor-rune`.
- **Ola 5 — Cutover.** El shell usa `webview` en Blood, se retira el árbol Rust y
  el gate de conformidad corre contra Blood.

## Orden recomendado y por qué

1. **Abajo arriba por el DAG** (`core` → `html`/`css` → `layout` → `raster`/`paint`
   → `render` → `webview`): cada capa es oráculo de la siguiente.
2. **Primero los crates de `std` puro con corpus cerrado** (`core`, `html`, `css`,
   `layout`, `image`, `svg`, `raster`, `paint`): cero bloqueos y máxima cobertura
   de tests en Blood desde el primer día.
3. **En paralelo, las partes no bloqueadas de `net` y `fonts`** (URL, h1, h2,
   caché, cookies; shaping y raster sin TLS ni WOFF2).
4. **`js` en paralelo desde la ola 1** en su front-end (lexer/parser/VM), porque
   solo depende de `core`, `html`, `css` y `js-native`; los bindings esperan a
   `layout` y `render`.
5. **`browser`, `sandbox` y `cruor-rune` al final**: dependen de plataforma y de
   decisiones que aún no están cerradas.

## Bloqueos

| Bloqueo | Crate | Estado |
|---|---|---|
| TLS/cripto sin auditar (`rustls`, `webpki-roots`, `rcgen`) | `net` | espera auditoría de cripto en Blood |
| `wgpu`/`winit`/`rune` (UI con GPU) | `cruor-rune` | bloqueado hasta UI nativa (M9) o bindings |
| `woff2-patched`, `fontdb`, `rustybuzz`, `ttf-parser`, `ab_glyph` | `fonts` | portar o auditar; WOFF2 es el más delicado |
| `avif-rust` (decoder AV1) | `image` | bloqueado o portar con auditoría |
| `landlock`, `rustix` (syscalls) | `sandbox` | específico de Linux y del host |
| `serde`, `serde_json` | `net`, `browser`, `test_harness` | sustituir por `std` de Blood o codec propio |
| `brotli`, `miniz_oxide` | `net`, `fonts` | portar a `std.compress` de Blood |
| `getrandom` | `js` | usar el CSPRNG de Blood |

## Portátil en paralelo desde el día uno

`core`, `display`, `js-native`, `html`, `css`, `layout`, `image` (salvo AVIF),
`svg`, `raster`, `paint`, `test_harness`, `bench` y el front-end de `js`. Son
`#![forbid(unsafe_code)]`, solo usan `std` y sus oráculos son deterministas
(goldens byte-idénticos, html5lib-tests, WPT CSS Syntax).

## Debe esperar a Blood 1.0 o a una auditoría

- `net` con TLS real, y cualquier ruta de cripto del host.
- `sandbox` (Landlock) y todo uso de FFI del SO.
- `cruor-rune` (rune + wgpu + winit) hasta que exista UI nativa o bindings.
- `image` AVIF/AV1 y `fonts` WOFF2 si no se portan/auditan.
- `browser` en sus partes de plataforma (BiDi, DevTools, IPC nativo).
