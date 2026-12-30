# Plan de reemplazo total: Cruor (Rust) → Blood (100 %)

> Objetivo: eliminar el árbol Rust y usar Blood como único motor, pasando la barra
> de producción del spec §2. Sin fechas ni calendario: hitos con puertas de aceptación.

## 0. Por qué esta ruta

La ruta de cutover por FFI (H5 del plan anterior) está bloqueada: Blood 0.0.19 no
permite I/O ni allocator persistente en `@export`. En lugar de retirar piezas una a
una vía FFI, se hace un **reemplazo total**: Blood se convierte en el motor único
y el árbol Rust se borra. La métrica de migración pasa de 0 % a 100 % en un solo
cutover, cuando la barra de aceptación esté verde.

## 1. Barra de aceptación (no negociable, spec §2)

- WPT con allowlist = 0 (todas las suites vendored).
- 100/100 sitios reales renderizados y medidos.
- html5lib-tests 3.904/3.904 (tokenizer + tree).
- WPT CSS Syntax al nivel del oráculo.
- test262: árbol tc39 completo (no solo subset local).
- Paridad visual vs Chrome ≥ 95/100 (metodología trimmed).
- Rendimiento ≥ línea base Rust (12.1 ms @ 800 px).
- Cero `unsafe`, cero regresiones de seguridad, fuzz (35 targets).
- `cargo`/Rust ya no se compila ni se distribuye; solo Blood.

## 2. Estado de partida

- 20/20 crates portados a lanes (`blood/lanes/*-port`), con NOTES.md.
- `blood/src` (Blood): `tools/blood1 check|test|build`; paridad **medida** frente a
  Chrome en [`H5-PARITY.md`](../../blood-port/H5-PARITY.md) (93.57 en fixtures, 83.32 en sitios
  reales; H5 cerrado con re-escopo ≥ 93 / ≥ 83, H6 cerrado). La cifra histórica
  «94.7» pertenecía al árbol Rust retirado.
- `incubator/` (50 módulos) integrado en `src/`.
- Lanes con errores latentes: harness-port (0 tras fixes), layout-port, raster-port,
  paint-port, svg-port, net-port, fonts-port, image-port, js-port, render-port,
  browser-port, webview-port, sandbox-port, core-port, display-port, html-port,
  css-port, css2, css-units, layout-adv, layout-metrics, fix-*, etc.
- FFI validado (HTML→PNG end-to-end) pero no necesario para esta ruta.

## 3. Hitos (sin fechas, con puertas)

### H-A — Integrar todos los lanes en `src/`
**Puerta:** `blood check` + `blood test` + `blood build` verdes; 0 errores latentes.

Cada lane es un paquete aislado. Integrar = copiar sus archivos a `src/` con el
prefijo/namespacing correcto, resolver conflictos, compilar, fixear. Se hace por
grupos (no de golpe) para no desbordar RAM.

Workstreams paralelos (tandas de 2–3 agentes, sin compilar):
- WS-A1: core-port + display-port → src/core_*, src/display_* (ya idénticos, verificar).
- WS-A2: html-port → src/html_* (105 archivos, split).
- WS-A3: css-port + css2 + css-units → src/css_*.
- WS-A4: layout-port + layout-adv + layout-metrics → src/layout_*.
- WS-A5: image-port → src/image_* (43 archivos).
- WS-A6: svg-port → src/svg_*.
- WS-A7: fonts-port → src/fonts_*.
- WS-A8: net-port → src/net_* (sin TLS).
- WS-A9: raster-port → src/raster_*.
- WS-A10: paint-port → src/paint_*.
- WS-A11: render-port → src/render_*.
- WS-A12: browser-port + webview-port → src/browser_*, src/webview_*.
- WS-A13: sandbox-port → src/sandbox_*.
- WS-A14: js-port → src/js_*.
- WS-A15: bench-port + harness-port → src/bench_*, src/harness_*.
- WS-A16: rune-port → src/rune_* (solo pure).

Cada WS: copiar archivos, ajustar namespace a `cruor` o al correspondiente, fixear
errores de compilación, reportar. Yo compilo una sola vez por tanda.

### H-B — Conformance completa
**Puerta:** WPT allowlist 0, test262 árbol completo, 100/100 sitios, paridad ≥ 95.

Workstreams:
- WS-B1: test262 harness en Blood (portar run.rs del harness-port, integrar en src/).
- WS-B2: WPT runner en Blood (wpt_runner.blood ya existe; integrar y validar).
- WS-B3: CSS conformance (WPT CSS Syntax, goldens).
- WS-B4: HTML conformance (html5lib ya verde; WPT HTML).
- WS-B5: JS conformance (test262 completo; js-port mejoras).
- WS-B6: Paridad visual (100 sitios, trimmed methodology).
- WS-B7: Rendimiento (presupuestos, 12.1 ms baseline).
- WS-B8: Fuzz (35 targets, seeds).
- WS-B9: Seguridad (sandbox, TLS audit, cripto).

### H-C — Cutover: borrar Rust
**Puerta:** Blood es el único motor; `cargo` ya no se usa; gate verde en Blood.

Workstreams:
- WS-C1: Mover `crates/` a `crates/_retired/` (o borrar).
- WS-C2: Eliminar `Cargo.toml`, `Cargo.lock`, rust-toolchain.
- WS-C3: Actualizar CI/docs para usar solo Blood.
- WS-C4: Actualizar `docs/ARCHITECTURE.md`, DAG, `architecture-deps.toml`.
- WS-C5: Actualizar `PROGRESS.md`, `docs/status/*`.
- WS-C6: Gate final en Blood: `blood test`, `blood build`, `blood run`.

### H-D — Distribución
**Puerta:** binario Blood nativo + WASM, embebible, firmado.

Workstreams:
- WS-D1: Build nativo (Linux x86_64/arm64, macOS, Windows).
- WS-D2: WASM (wasm32-unknown-unknown).
- WS-D3: Paquete embebible (cdylib + header).
- WS-D4: Release signing + docs.

## 4. Organización de agentes

- **Tandas de 2–3 agentes** (dispatches de 15+ fallan).
- Cada agente posee un conjunto disjunto de archivos (lanes o src/).
- Los agentes **no compilan**; yo compilo con `tools/blood1` (una compilación a la vez).
- Integración: yo copio de lane a src/, compilo, fixeo, commito.
- Commits atómicos por workstream, Conventional Commits, DCO.

## 5. Prioridad inmediata (sin fechas)

1. **H-A completo**: integrar todos los lanes en src/ (empezar por los que ya
   están idénticos: core, display; luego html, css, layout, image, svg, fonts, net,
   raster, paint, render, webview, browser, sandbox, js, bench, harness, rune).
2. **H-B conformance**: test262 completo, WPT completo, 100/100 sitios.
3. **H-C cutover**: borrar Rust.
4. **H-D distribución**.

## 6. Métrica

- % migración = peso de piezas cerradas / total (405k LOC).
- Una pieza se cierra cuando: portada + conforme + Rust retirado.
- Trabajo parcial se informa aparte (paridad, tests, lanes).
- Estado actual: ~1 % (bench retirado).

## 7. Riesgos

- Integración de lanes: namespaces y estructura de archivos difieren de src/.
- Conformance: Blood aún no pasa WPT completo ni test262 completo.
- Rendimiento: 12.1 ms baseline; debe mantenerse.
- Seguridad: sandbox (Landlock) bloqueado; TLS/cripto bloqueado.

## 8. Bloqueos externos

TLS/cripto, rune+wgpu+winit, woff2/fonts, AVIF, Landlock, serde (ver
MIGRATION-MAP.md §Bloqueos).
