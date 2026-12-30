# Plan maestro de mejoras de Cruor (2026-12-25)

> Base: [`COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md`](COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md),
> [`COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md`](COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md),
> [`AUDIT-2026-12-24-R2.md`](../../blood-port/AUDIT-2026-12-24-R2.md),
> [`H5-PARITY.md`](../../blood-port/H5-PARITY.md) y [`REMEDIATION-PLAN.md`](../../blood-port/REMEDIATION-PLAN.md).
> Sin fechas: cada ola se cierra cuando su puerta de aceptación está verde.
> **Regla de oro**: Hemoglobin es GPLv3; solo se adoptan **ideas y patrones**,
> toda implementación es *clean-room* desde WHATWG/W3C/ECMA/OpenType.
>
> **Modelo de dirección (CEO)**: el agente orquestador no escribe código. Divide
> el trabajo en workstreams con **propiedad exclusiva de archivos**, lanza
> subagentes en paralelo (solo lectura para auditar; edición para implementar;
> **nunca compilan**), y compila un solo batch por ola con `blood/tools/blood1`
> (RAM protegida). Cada entrega exige: qué cambió, comandos + códigos de salida,
> gate pegado y limitaciones por nombre.

## 0. Línea base medida (2026-12-25)

| Métrica | Valor |
|---|---|
| Motor | `blood/src`: 522 archivos / 101.478 líneas (tope 500 por archivo) |
| Toolchain | **0.0.19** fijado en `blood/workspace.blood` y `blood/package.lock`; CI deriva la versión del pin |
| Tests | **2.153** bloques `test` (Blood, tras W11 batch A; 2.119 en W10); 43 gates Python activos, 17 históricos |
| Paridad Chrome | **93.57** fixtures / **83.32** sitios reales (barra re-escopada ≥93/≥83) |
| Seguridad | Landlock V11 enforced en renderer headless; `--ui` sin sandbox |
| FFI | 62 símbolos `ui` + `libwgpu_native.so` 9,3 MB (hash verificado) |
| Deuda | 59 lanes con 308.515 líneas duplicadas; 17 candidatos a borrar; 327 tools |

## 1. Fases y workstreams

### Fase P0 — Seguridad y aislamiento (primero)

| WP | Qué | Archivos | Esf. | Aceptación |
|---|---|---|---|---|
| **P0.1** | Landlock de red: `LANDLOCK_ACCESS_NET_BIND_TCP/CONNECT_TCP` cuando `allow_network=false` (ABI≥5), fail-closed en ABI<5; `enforcement_mode` real | `third_party/ui/linux/sandbox_linux.c`, `src/sandbox_landlock.blood`, `src/sandbox_linux_decision.blood` | S/M | probe: render headless no puede conectar; tests puros |
| **P0.2** | Aplicar Landlock también a `--dump` (hoy lo provee y no lo llama); quitar aviso obsoleto «NO SANDBOX» de `sandbox_launch.blood` | `src/main.blood`, `src/sandbox_launch.blood` | S | `--dump` imprime `landlock: enforced`; falla cerrado |
| **P0.3** | Mover caché remoto fuera del directorio del documento (a `$HOME/.cruor-data/remote`) | `src/remote.blood`, `src/http_disk.blood` | S | tests de ruta; sin escritura en el árbol de la página |
| **P0.4** | Cookies: `SameSite` (Lax por defecto), `__Host-`/`__Secure-`, PSL real (vendorizada) | `src/cookie.blood`, `src/cookie_jar.blood` | M | tests RFC 6265bis |
| **P0.5** | Seccomp-BPF + `RLIMIT_AS` + `PR_SET_DUMPABLE=0` + `PDEATHSIG` en el backend C del renderer headless | `third_party/ui/linux/sandbox_linux.c`, `src/sandbox_landlock.blood` | M | driver C: `read /etc/passwd` denegado + syscall fuera de allowlist mata; guard x86-64 |
| **P0.6** | Frontera de capacidades: extraer pipeline puro HTML/CSS/JS/layout/paint a paquete `caps: []` (como `engine/package.blood`) | `blood/package.blood`, `blood/workspace.blood`, `blood/src/*` | L | `blood check` sin caps en motor; shell conserva Fs/Net/Env/FFI |
| **P0.7** | Proceso por documento + IPC tipado (`In`/`Out`) reutilizando `SandboxPolicy`/`prepare_launch`; entorno vacío | `src/sandbox_launch.blood`, `src/sandbox_protocol.blood` (nuevo), `src/main.blood` | L | página en proceso sellado; `--ui` protegido; test de crash aislado |
| **P0.8** | CSP y Trusted Types mínimos en el motor | `src/style_cascade.blood`, `src/js_dom*.blood` | M | tests de política |

### Fase P1 — Interfaz para agentes y shell usable (mayor ROI)

| WP | Qué | Archivos | Esf. | Aceptación |
|---|---|---|---|---|
| **P1.1** | Snapshot compacto con refs estables `e1` + diff `+/-/~/!` + foco + `(focused)` + topes | `src/snapshot.blood` (nuevo), `src/ui_page.blood` | S | golden de snapshot/diff; refs sobreviven recreación |
| **P1.2** | Step runner: `cruor open URL then snapshot then click e1 ...`, `--once`, `--json`, exit 1 en fallo; comandos `open/snapshot/click/fill/press/eval/audit/network/wait/resize` | `src/agent_cli.blood`, `src/agent_steps.blood` (nuevos), `src/main.blood` | S/M | 10 pasos E2E con fixtures locales; `--json` por paso |
| **P1.3** | MCP NDJSON: 4 tools (`open`, `do`, `look`, `eval`), JSON-RPC 2.0 por stdio | `src/agent_mcp.blood` (nuevo), `src/main.blood` | M | prueba con cliente MCP; PNG base64; serializado |
| **P1.4** | Auditoría de accesibilidad: cubierto, cortado, sin nombre/label/alt, enlace muerto, contraste WCAG, target <24×24, modal | `src/audit.blood` (nuevo) sobre `Dom`, `display_hit_test.blood`, `contrast.blood`, `page_links.blood` | S/M | `cruor audit fixture.html` lista fallos |
| **P1.5** | Shell: tabs (`Ctrl+T/W/Shift+T/Tab`), find (`Ctrl+F`), zoom (`Ctrl+/-/0`), tema oscuro, eventos de teclado al DOM; dividir `ui.blood` (480 líneas) | `src/ui.blood` → `shell_state.blood`, `shell_view.blood`, `main.blood` | S/M | tests de estado + captura; ≤500 líneas |
| **P1.6** | Modo privado, bookmarks, historial visible, descargas y persistencia en `.cruor-data` | `src/profile_store.blood` (nuevo), `http_disk.blood`, `ui*.blood` | M | privado no toca disco; round-trip de perfil |
| **P1.7** | Log de red/consola, `location` (timezone/geo), `resize`, PDF export con `@media print` | `src/net_log.blood`, `src/emulation.blood`, `src/agent_cli.blood` | M | `network`/`location`/`resize` en CLI |
| **P1.8** | `--session NAME` (daemon Unix socket) + subconjunto BiDi mínimo (`session.new`, `browsingContext.navigate/captureScreenshot/close`, `script.evaluate`, `input.performActions`) | `src/agent_session.blood`, `src/driver_bidi.blood` | L | Playwright básico conecta; sin métodos no implementados |

### Fase P2 — Fidelidad del motor (H5 → 97+)

| WP | Qué | Archivos | Esf. | Aceptación |
|---|---|---|---|---|
| **P2.1** | Fuentes vectoriales propias: parseo TTF `cmap/head/hhea/hmtx/loca/glyf` + CFF + WOFF/WOFF2, rasterizado AA a máscara cacheada por `(face,glyph,size,quarter-pixel)`, fallback stroke propio, adelantos `FONT_ADV_UNITS` | `src/font_vector.blood` (nuevo), `font.blood`, `font_advances.blood`, `font_data.blood` | M/L | paridad ≥97 en `01-simple-article` y 7 simples; tests de outline/caché |
| **P2.2** | `@font-face` + fuentes web (WOFF/WOFF2) y fallback por familia | `src/style_cascade.blood`, `src/resource.blood`, `font_vector.blood` | M | fixture con `@font-face`; topes de tablas/glifos |
| **P2.3** | Cablear `grid.blood` en `Display.Grid` y layout (track sizing §12, gaps, placement; subgrid diferido) | `src/style.blood`, `layout_block.blood`, `grid.blood`, `layout.blood` | M | fixture grid vs Chrome |
| **P2.4** | Intrinsic sizing (min/max-content) compartido para flex/grid/float/table | `src/layout_flex.blood`, `float_flow.blood`, `layout_block.blood` | M | tests de shrink-to-fit |
| **P2.5** | At-rules tipadas: `@supports`, `@layer`, `@container`, `@scope`, `@keyframes`, `@import` con orden; `Effect::{None,Paint,Layout}` para invalidación | `src/css.blood`, `src/parser_entry.blood`, `src/style_cascade.blood` | L | fixtures por at-rule; cascada con capas |
| **P2.6** | Modelo `Pane` para scroll/sticky/transform/clip y stacking (Apéndice E) | `src/layout*.blood`, `src/paint*.blood`, `src/clip.blood` | M | fixtures position/sticky/overflow |
| **P2.7** | SVG paths/vector, gradientes radial/cónico completos, `background-clip: text` | `src/svg*.blood`, `background_paint.blood`, `paint.blood` | M | comparativa vs Chrome |
| **P2.8** | PDF escritor/lector y streaming de media (AV1/VP9/H.264/MP4/WebM/audio) | `src/pdf*.blood`, `src/media*.blood` | L | solo tras P2.1–P2.7 |

### Fase P3 — JS, WASM, red y event loop

| WP | Qué | Archivos | Esf. | Aceptación |
|---|---|---|---|---|
| **P3.1** | `Set-Cookie` en todos los saltos de redirección con su URL + `SameSite` | `src/nav.blood`, `src/cookie_jar.blood`, `src/main.blood` | S | test 302 con cookie por salto |
| **P3.2** | `Accept-Encoding: gzip` + decode con `gzip.blood` (CRC + cap 64 MiB), después Brotli | `src/nav.blood`, `src/remote.blood`, `src/gzip.blood`, `blood/package.blood` | S/M | servidor local gzip; bomba capada |
| **P3.3** | `Promise` completo: `queueMicrotask`, unhandled rejections, `async`/`await`, rAF y cola de tareas única | `src/builtins_promise.blood`, `src/parser_expr.blood`, `src/interp*.blood` | M | tests de orden microtask/task y await |
| **P3.4** | `fetch`/`Headers`/`Request`/`Response` (GET) con descriptor puro + cola que el shell ejecuta (cookies/caché); XHR después | `src/js_fetch.blood` (nuevo), `src/w5_script_host.blood`, `src/main.blood` | M | fixture fetch determinista; JS sin `http` |
| **P3.5** | `<script src>` externo con fetch, tope de bytes y orden de ejecución | `src/js_dom.blood`, `w5_script_host.blood` | S/M | fixture con script externo |
| **P3.6** | WebSocket (framing RFC 6455 §5.2 en el shell, `WebSocket` JS como máquina de estados) | `src/ws.blood` (nuevo), `src/net*.blood` | M | eco local |
| **P3.7** | HTTP/2 vía upgrade de `pkg/http` o propio; TLS 1.2 fallback solo con auditoría externa | `blood/package.blood`, `blood/package.lock` | L | negociación ALPN h2 |
| **P3.8** | WASM MVP con fuel (decode/validate/compile, Memory/Table/Global) | `src/wasm*.blood` | L | tests MVP + trap/fuel |
| **P3.9** | VM de bytecode pausable con fuel (sustituir tree-walking) | `src/interp*.blood` | L | paridad de tests JS actuales |

### Fase P4 — Proceso, simplicidad, build y gobernanza

| WP | Qué | Archivos | Esf. | Aceptación |
|---|---|---|---|---|
| **P4.1** | Colapsar 59 lanes: dedupe de 1.760 archivos idénticos (308k líneas), archivar inactivas, gate que prohíba duplicados exactos | `blood/lanes/`, `tools/` | L | 0 duplicados exactos; `check_sizes` sigue verde |
| **P4.2** | Borrar/archivar 17 candidatos de `DEAD-MODULES.md` y sacar de `src` los módulos «spec reference» sin caller | `blood/src/`, `DEAD-MODULES.md` | M | `blood test` verde; ledger a 0 pendientes |
| **P4.3** | Fijar `toolchain: "0.0.19"` en `workspace.blood` (match `package.lock`); CI deriva la versión; corregir «14 históricos» → 17 en docs | `blood/workspace.blood`, `.github/workflows/docs.yml`, `AGENTS.md`, docs | S | check + docs links + gates (**hecho W11 B**, pendiente `docs/AI-QUICKSTART.md:50` fuera de propiedad) |
| **P4.4** | Convención `// shortcut: <límite>, <cuándo subir>` en cada atajo conocido + test por shortcut | `AGENTS.md`, `blood/src/` | S | convención en AGENTS.md §5 **hecha W11 B**; anotaciones + tests en `blood/src/` pendientes |
| **P4.5** | Simplificar tooling/docs: retirar gates históricos y sus tests, índice único activo | `tools/`, `docs/` | M | `check_no_compile_gates.py` solo activos |
| **P4.6** | Packaging: binario headless puro-Blood libc-only (~19 MB) separado del host `--ui` opcional; AppImage 10 MB; deps nativas SHA-pinned | `blood/package.blood`, `packaging/`, `tools/`, `.github/workflows/release.yml` | L | tarball + AppImage en release |
| **P4.7** | CI: añadir `blood lint` (si existe) y `deslop-please` como jobs bloqueantes; mantener check/test/build | `.github/workflows/docs.yml` | S | PR verde con jobs nuevos |
| **P4.8** | Gobernanza: issues/PR externos como datos, sin auto-aprobar workflows, atestación clean-room | `AGENTS.md`, `SECURITY.md`, `.github/` | S | doc revisado |
| **P4.9** | Crear `docs/ENGINEERING-ROADMAP.md` vivo (charter, baseline, deuda, presupuestos, épicas, ADRs) | `docs/ENGINEERING-ROADMAP.md` | S | docs links verde (**hecho W11 B**) |

## 2. Orden de ejecución y dependencias

1. **P0.1–P0.4** (seguridad rápida) → **P1.1–P1.4** (snapshot/CLI/MCP/audit: ROI inmediato) en paralelo si los archivos no se solapan.
2. **P0.5–P0.8** (jail C, capacidades, proceso, CSP) → **P2.1–P2.2** (fuentes vectoriales, desbloquea 97+).
3. **P3.1–P3.5** (red/JS básico) → **P1.5–P1.8** (shell y sesión/BiDi) → **P2.3–P2.7** (layout/CSS) → **P3.6–P3.9**.
4. **P4** en paralelo continuo (P4.1–P4.3 al inicio; P4.6–P4.9 al final de cada trimestre lógico).

## 3. Puertas de aceptación globales

```
cd blood
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 check
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 test
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 build -o out
tools/check_sizes.sh ../blood/src
python3 ../tools/check_docs_links.py
python3 ../tools/check_no_compile_gates.py
# paridad H5 y probes H6
python3 /tmp/opencode/measure_h5.py   # PENDIENTE: script versionado equivalente en tools/
./cruor --frame-probe && ./cruor --cache-probe
```
- Cero advertencias, 44/44 gates (y los nuevos que se añadan), paridad ≥93.57/83.32 sin regresión y subiendo tras P2.1.
- Cada ola se entrega con commit atómico `-s`, salida pegada y limitaciones conocidas.

## 4. Delegación a subagentes (modelo CEO)

- **Auditoría / análisis**: subagentes en solo lectura, sin compilar ni editar; informe con `file:line`, severidad y arreglo mínimo.
- **Implementación**: workstreams con **propiedad exclusiva** de archivos; nunca dos agentes sobre el mismo fichero; todos con `opencode-go/hy4-flash`.
- **Compilación y verificación**: solo el orquestador, un batch por ola con `tools/blood1` (RAM protegida); corrige errores mecánicos y valida.
- **Reglas de archivo**: cada `.blood` ≤500 líneas; si un archivo crece, se divide antes de tocar.
- **Licencia**: prohibido copiar/adaptar código, comentarios, docs, tests o assets de Hemoglobin (GPLv3); solo se citan ideas y se implementa desde especificaciones.

## 5. Riesgos principales

| Riesgo | Mitigación |
|---|---|
| Refactor `caps: []` y proceso por documento rompen el shell `--ui` | Hacerlo detrás de feature flag; conservar el modo headless y tests E2E |
| Fuentes vectoriales rompen goldens de layout | Mantener adelantos en `FONT_ADV_UNITS`; comparar paridad por fixture tras cada paso |
| seccomp-BPF bloquea allocador/FFI del shell | Aplicar solo en proceso hijo headless; allowlist probada en CI |
| Copiar sin querer código GPLv3 | Revisión de licencia en cada PR; implementación desde specs + tests propios |
| Explosión de alcance (PDF/WASM/media antes de tiempo) | Prioridad estricta P0→P1→P2→P3; lo demás es «cuando toque» |
| Deuda de lanes/tools distrae | P4.1–P4.3 en paralelo desde el inicio |

## 6. Decisiones ya tomadas (ADRs informales)

- **No** reescribir el motor desde cero ni adoptar la arquitectura completa de Hemoglobin.
- **Sí** adoptar su filosofía: seguridad por diseño, simplicidad, agentes primero, honestidad.
- **No** cambiar licencia ni fusionar código GPLv3.
- **Mantener** medición vs Chrome, auditorías y gates como ventaja competitiva.
- **Primero** agentes/CLI/MCP (impacto diario) y seguridad de red/proceso; después fuentes vectoriales y layout.

## 7. Estado de ejecución — W11 (2026-12-25)

Batch A **DONE** (commit `387458072`, `feat(blood): W11 batch A`):

| WP | Entrega | Evidencia |
|---|---|---|
| **P0.1** | Landlock de red (`LANDLOCK_ACCESS_NET_BIND_TCP/CONNECT_TCP`, fail-closed ABI<5) y `enforcement_mode` real | `third_party/ui/linux/sandbox_linux.c`, `sandbox_landlock.blood`, `sandbox_linux_decision.blood`, tests `p0_*`/`sandbox_*` |
| **P0.3** | Caché remoto moved a `$HOME/.cruor-data/remote` | `remote.blood`, `http_disk.blood`, `p0_remote_tests.blood` |
| **P0.4** | Cookies `SameSite` (Lax por defecto), `__Host-`/`__Secure-`, PSL vendorizada | `cookie.blood`, `cookie_jar.blood`, `p0_cookie_tests.blood` |
| **P1.1** | Snapshot compacto con refs `e1`, diff `+/-/~/!`, foco y topes | `snapshot.blood`, `snapshot_tests.blood`, `ui_page.blood` |

Batch B **DONE** (verificado en local, 2184/2184 tests, build ok, 43/43 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P0.2** | Hecho | `--dump` aplica Landlock (fail-closed, exit 1) y emite `landlock: enforced`; verificado en CLI |
| **P1.2** | Hecho | Step runner `open URL then snapshot then click e1 ...`, `--json` NDJSON, `--once`, exit 1 si falla un paso; `agent_cli.blood`, `agent_steps.blood`, `agent_cli_tests.blood` |
| **P1.4** | Hecho | Auditoría de accesibilidad (`audit.blood`: unnamed, missing_alt, dead_link, hard_to_read, small_target, truncated; caps + tests) |
| **P3.2** | Hecho | `Accept-Encoding: gzip` + decode con `gzip.blood` (CRC32/ISIZE, cap 64 MiB, unsupported passthrough); `nav.blood`, `remote.blood`, `p3_gzip_tests.blood` |
| **P4.3** | Hecho | `toolchain: "0.0.19"` en `blood/workspace.blood`, CI deriva pin, corrección «14 históricos» → 17 en docs propios |
| **P4.9** | Hecho | [`ENGINEERING-ROADMAP.md`](../rust/ENGINEERING-ROADMAP.md) creado (charter, baseline, deuda, presupuestos, P0–P4, ADRs, licencia) |
| **P4.4** | Hecho | Convención `// shortcut: <límite>, <cuándo subir>` en AGENTS.md §5 |

Batch C **DONE** (verificado en local, 2256/2256 tests, build ok, 43/43 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P0.5** | Hecho | Seccomp-BPF + `RLIMIT_AS/NOFILE/CORE` + `PR_SET_DUMPABLE=0` + `PDEATHSIG=SIGKILL` en `sandbox_linux.c`; probe C: `ptrace` mata con SIGSYS (159); `--dump` emite `seccomp: enforced` |
| **P1.3** | Hecho | Servidor MCP JSON-RPC 2.0 por stdio (`--mcp`/`mcp`, 4 tools `open/do/look/eval`, NDJSON, PNG base64); `agent_mcp.blood`, `agent_mcp_tests.blood` |
| **P1.5** | Hecho | Shell: pestañas (`Ctrl+T/W/Shift+T/Tab`), find (`Ctrl+F`), zoom (`Ctrl+/-/0`), tema oscuro, eventos de teclado al DOM; `shell_state.blood`, `shell_view.blood`, `shell_tests.blood`, `ui.blood`, `main.blood` |
| **P2.3** | Hecho | Grid cableado: `display: grid/inline-grid`, `grid-template-*` (px/fr/auto/repeat), gaps, placement, auto rows; hook en `style_decl.blood`; `grid_layout_tests.blood` |
| **P3.1** | Hecho | `Set-Cookie` por cada salto de redirección con URL del salto y SameSite, `host_only` real, default-path RFC 6265 §5.1.4, variante cacheada con jar; `nav.blood`, `cookie_jar.blood`, `p3_redirect_cookie_tests.blood` |

Pendientes documentales y de medición: **script de paridad versionado** en
`tools/` (hoy se mide con `/tmp/opencode/measure_h5.py`); anotaciones
`// shortcut:` en `blood/src` (convención ya vigente en AGENTS.md §5);
`docs/AI-QUICKSTART.md` actualizado a 17/43 en Batch C.

## 8. Revisión Blood Browser (2026-12-26)

Informe completo en
[`COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md`](COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md)
y plan ejecutable de catching-up/superación en
[`CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`](../../blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md).
Blood Browser (MIT, ~352k líneas, Blood 0.0.21) es la referencia de alcance y
producto; Cruor conserva ventaja en aislamiento OS (Landlock+seccomp
fail-closed) y paridad visual medida (93,57/83,32). Adopciones prioritarias
(ideas clean-room, nunca código):

| Orden | WP | Cambio propuesto |
|---|---|---|
| 1 | P0.6 | Paquete motor `caps: []` + `net` puro vs `netio` con autoridad; `test_caps` solo en tests |
| 2 | P0.7 | Proceso por documento/grupo con IPC tipado, pool secuencial, supervisor RSS y entorno vacío; Landlock/seccomp por hijo |
| 3 | P2.1/P2.2 | Fuentes vectoriales (`outline → Path` em), caché 8-bit por glifo/tamaño, autofit, `@font-face` perezoso |
| 4 | P3.3 | Scheduler tipado `Task`/`Callback`, microtasks, timers raíz, rAF, unhandled rejections; después async/await |
| 5 | P1.3/P1.4 | Catálogo único de tools CLI/MCP con schemas/annotaciones, `audit` cableado, `nextOffset`, `--tools`, repaint en `look` |
| 6 | P0.9 (nuevo) | Egress por IP resuelta (anti-DNS-rebinding), bloques IANA/metadatos, proxies; cookies CHIPS |
| 7 | P3.4/P3.5 | `fetch` puro con descriptor + ejecución en shell; `<script src>` externo con tope y orden |
| 8 | P2.3–P2.7 | Grid con tracks en heap/named lines/auto-fit, intrinsic sizing cacheado, `Pane`/stacking, at-rules, SVG vectorial |
| 9 | P4.6/P4.7 | Instaladores SHA-256, Docker `read_only`/`cap_drop`, CI `required` + CodeQL |
| 10 | P1.8/P3.7 | Token `ct_eq` + Origin/loopback; TLS de transporte auditado |

Evitar: copiar el TLS 1.2 propio de BB (sin auditar), tratar procesos como
sandbox, o importar su alcance/datos de terceros. `SECURITY.md` corregido
para reflejar Landlock/seccomp enforced en headless y `caps: []` pendiente.


## 9. Estado de ejecución — W12 (Batch D, 2026-12-26)

Batch D **DONE** (2314/2314 tests, build ok, 44/44 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P0.6a** | Hecho | `blood/pkg/base` real (geometría extraída) + 11 esqueletos de paquete; `netio` con caps, `app` con FFI allowlist; workspace con 12 members |
| **P0.6 gate** | Hecho | `tools/check_caps_boundary.py` + tests + registered (`44/44` activos); `caps boundary OK (12 packages)` |
| **P0.9a/b** | Hecho | `src/net_policy.blood` (IANA/metadatos, IPv4/IPv6, mapped/NAT64/6to4) + guard en nav/remote/agent; flags `--allow-private-networks` y `--allow-origin`; metadata/loopback bloqueados por defecto verificado en CLI; DNS-rebinding y relays pendientes (`// shortcut:`) |
| **P4.10a** | Hecho | `tools/measure_h5.py` versionado (93,57/83,32) + `tools/test_measure_h5.py` (9 tests) |
| **P4.10b** | Hecho | `docs/ARCHITECTURE.md` actual (157 líneas), histórico en `docs/archive/ARCHITECTURE-RUST.md`, `docs/SUPPORT.md` |
| **Pipeline W13/W14/W15** | En curso | `sandbox_protocol.blood` (IPC framing), `extract*.blood` (texto/markdown/links/tablas/metadata), `font_vector_tables*.blood` (sfnt/cmap/loca/glyf) con tests |

Pendiente W12: P0.6b (extraer capas restantes a `pkg/*`, grants estrechos, FFI allowlist de `app`), DNS-rebinding (P0.9b.1), sub-recursos remotos con flag.


## 10. Estado de ejecución — W13/W14/W15/W16 ronda E (Batch E, 2026-12-26)

Batch E **DONE** (2399/2399 tests, build ok, 44/44 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P0.7b** | Modelo hecho | `src/process_pool.blood` + tests: slots Free/Starting/Ready/Busy/Retiring/Dead, pool secuencial, reuse solo tras Free, `--process-per-page`, RSS 512 MiB, idle 30 s, max 8/64 slots, 20 ventanas/grupo; wrappers sin recursión |
| **P0.7c** | Modelo hecho | `sandbox_launch.blood` + tests: allowlist de entorno estricta (PATH/HOME/TMPDIR/LANG/…), denylist de prefijos, `WorkerLaunchPlan` con rlimits/dumpable/pdeathsig; integración de spawn pendiente |
| **P1.3b-a** | Catálogo hecho | `src/agent_tools.blood` + tests: 25 tools con schema JSON MCP, anotaciones, validación de tipos/required/byte caps; wiring a MCP/CLI pendiente |
| **P2.1b** | Máscara hecha | `src/glyph_mask.blood` + tests: rasterizado AA 8-bit desde `GlyphOutline` (líneas/Bézier), sublote 4x, escala quarter-pixel, caché LRU 48 MB con eviction; integración a `font.blood` pendiente |
| **P2.4a** | Modelo hecho | `src/layout_intrinsic.blood` + tests: `IntrinsicSize`, caché 8192 con versión, texto/bloques/inline, width/percent/max/min, fit-content/shrink-to-fit; integración a layout pendiente |

Pendiente W13: servicio/hijos reales (`posix_spawn`/socket pair) + integración `main.blood`. Pendiente W14: wiring catálogo a MCP/CLI/HTTP/BiDi y `audit` CLI. Pendiente W15: integrar tabla→outline→máscara en `font.blood` y medir H5. Pendiente W16: integrar intrinsic/grid en layout.


## 11. Estado de ejecución — integración W14/W15/W16 (Batch F, 2026-12-26)

Batch F **DONE** (2425/2425 tests, build ok, 44/44 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P1.3b-b** | Hecho | MCP `tools/list` devuelve catálogo de 25 tools; `tools/call` despacha open/do/look/eval/snapshot/click/fill/press/wait/select/hover/audit/extract_*/screenshot; tools no implementadas devuelven `isError:true` explícito; verificado `--mcp` → 25 tools |
| **P1.4b/P1.7a** | Hecho | `cruor audit <page.html>`/`--audit` con Landlock/seccomp (exit 1 si issues), 6 comandos de step (`audit/text/markdown/links/tables/metadata`), `agent_outputs.blood`; verificado clean=0 y fixture=1 |
| **P2.1c** | Face hecha | `font_vector_face.blood` + tests: parseo de cara, cmap→glyph, avance, outline escalado, máscara cacheada; integración en `font.blood` pospuesta (no rompe goldens) |
| **P2.3b-a** | Modelo hecho | `grid_tracks.blood` + `grid_place.blood`: tracks heap hasta 1024, named/negative lines, minmax/fit-content/percent, repeat auto-fit/fill, bitset ocupación, dense/sparse; wrappers compat |

Pendiente W15: conectar `VectorFace` a `font.blood`/render y medir H5. Pendiente W16: cablear specs nuevas en layout_grid. Pendiente W13: spawn real de hijos + servicio. Pendiente W17–W21.


## 12. Estado de ejecución — módulos W14/W15/W17/W18/W20 (Batch G, 2026-12-26)

Batch G **DONE** (2519/2519 tests, build ok, 44/44 gates):

| WP | Estado | Entrega |
|---|---|---|
| **P3.3a** | Modelo hecho | `src/event_loop.blood` + tests: scheduler de timers/microtasks/rAF (334+226 líneas) |
| **P3.4a** | Modelo hecho | `src/js_fetch.blood` + tests: `FetchHeaders` con guards/caps, descriptores `Request`/`Response` (361+232) |
| **P1.7a** | Modelo hecho | `src/agent_http.blood` + tests: rutas `/v1`, auth, origin, límites, OpenAPI (282+188) |
| **P2.1d** | API hecha | `src/font.blood` integración `VectorFont` + `src/font_vector_render.blood` (434 + 110 + tests) |
| **P2.5a** | Modelo hecho | `src/css_atrules*.blood` + tests: parseo de `@supports`/`@layer`/`@container`/`@scope`/`@import`, evaluación de `supports`, orden de capas, archivos partidos ≤500 |

Pendiente de integración: `event_loop` en `js_timers`/host; `fetch` en el shell JS; listener HTTP; fuente vectorial en layout/paint; at-rules en parser/cascade. Pendiente W13: spawn real de hijos + servicio. Pendiente W16: cablear specs nuevas en layout_grid. Pendiente W19/W21.
