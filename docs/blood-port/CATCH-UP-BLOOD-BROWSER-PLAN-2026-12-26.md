# Plan de catching-up y superación de Blood Browser (2026-12-26)

> Fuente: [`COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md`](../archive/blood-port/COMPARATIVE-AUDIT-BLOOD-BROWSER-2026-12-26.md),
> [`MASTER-IMPROVEMENT-PLAN-2026-12-25.md`](../archive/blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md),
> [`H5-PARITY.md`](H5-PARITY.md), [`ENGINEERING-ROADMAP.md`](../archive/rust/ENGINEERING-ROADMAP.md),
> y el diseño operativo [`PARALLEL-EXECUTION-PLAYBOOK.md`](PARALLEL-EXECUTION-PLAYBOOK.md).
> Sin fechas: cada ola se cierra cuando su puerta de aceptación está verde.
> **Regla de oro**: Blood Browser es MIT; se adoptan **ideas, patrones y
> algoritmos desde WHATWG/W3C/ECMA/RFC/MCP/OpenType**, nunca código,
> comentarios, docs, tests, tablas ni assets. Toda implementación es clean-room
> y con tests propios.

## 0. Objetivo

Llevar a Cruor del estado actual (motor embebible con seguridad OS y paridad
visual medida, pero con un solo paquete y sin ecosistema de automatización) a
un navegador headless de clase producto que **iguale** el alcance útil de
Blood Browser y **lo supere** donde Cruor ya es fuerte: aislamiento real,
paridad visual medida contra Chrome, determinismo para agentes y simplicidad
gobernada.

### Definición de éxito (medible)

| Métrica | Cruor hoy | Blood Browser | Objetivo Cruor |
|---|---:|---:|---:|
| `caps: []` en motor | No (1 paquete) | Sí (`pkg/engine`) | Sí, verificado por gate |
| Sandbox OS por página | Headless sí; shell no | Ninguno (workers ≠ sandbox) | Landlock+seccomp en headless y por hijo |
| Paridad visual H5 vs Chrome | 93,57 fixtures / 83,32 sitios | No comparable (WPT 66,63% reftests) | **≥97 fixtures / ≥90 sitios** |
| test262 | Sin runner | 99,39% (103.338/103.970) | **≥99,4%** con runner propio |
| WPT testharness / reftests | Sin runner | 71,01% / 66,63% | **≥71% / ≥67%** |
| Grid vs Chrome (rects) | Recién cableado | 70,0% | **≥85%** |
| Fuentes | Atlas 16 px | Vectoriales + WOFF2 + shaping | Vectoriales + `@font-face` |
| JS | Tree-walking + timers | VM bytecode + scheduler + async/await | VM bytecode pausable + scheduler |
| MCP | 4 tools stdio | 24 tools + HTTP moderno | ≥24 tools, catálogo único + HTTP |
| Protocolos | CLI/step runner/MCP | CDP, WebDriver, BiDi, HTTP, npm | HTTP `/v1` + BiDi subset + CDP básico |
| Bench manifest | Público | 29 MB/933 páginas; 20 ms screenshot; 26 MB | Medir y publicar con reglas BB |
| Tamaño binario | ~shell+9,3 MB wgpu | ~26 MB | Headless puro ≲20 MB separado de `--ui` |
| Tests Blood | 2.256 | ~2.673 + suites externas | ≥4.000 + test262/WPT pinneados |
| Gates Python | 43 activos | CI multi-workflow | ≥55 activos + CI `required` |

## 1. Estrategia: tres caminos y el elegido

- **A — Transferencia selectiva de patrones (elegido).** Mantener el núcleo
  Cruor, extraer paquetes con frontera de capacidades, adoptar de Blood Browser
  las ideas de mayor ROI en orden de dependencias, y ganar en seguridad,
  paridad medida, determinismo y simplicidad. Coste medio, riesgo controlado,
  conserva ventajas.
- **B — Pulido incremental.** Solo seguir el plan maestro actual (P0–P4) sin
  rediseño de paquetes/JS/fuentes. Bajo riesgo pero nunca cierra la brecha de
  alcance: test262, fuentes, fetch/WASM y protocolos quedan lejos.
- **C — Reescritura/alcance completo.** Copiar la arquitectura y ambición de
  Blood Browser (~352k líneas, app/servicio/WebGL/Next.js). Inviable en RAM y
  tiempo, rompe la simplicidad de Cruor y diluye la ventaja de seguridad.

**Decisión:** A, en olas verticales que cada una deja software funcionando y
medido. Cada ola tiene un WP líder con archivos exclusivos; nada de dos
subagentes sobre el mismo fichero; un batch = una compilación.

## 2. Principios, no-objetivos y antimetas

- **Clean-room MIT:** ideas sí; texto/código/datos no. Nunca importar los datos
  de terceros de BB (Unicode v3, OFL, MPL-2.0 PSL, AV1, W3C, WHATWG, Khronos).
- **Seguridad primero:** ninguna feature de red/proceso se mergea sin
  Landlock/seccomp por hijo, política de egress y documento de amenaza
  actualizado. El stack TLS propio de BB está sin auditar: Cruor no lo copia.
- **Simplicidad gobernada:** `.blood` ≤500 líneas (objetivo 400), un módulo por
  responsabilidad, DAG explícito, `// shortcut:` con límite medible + test.
- **No-objetivos (por ahora):** audio/video, WebGL1/2 completo, AVIF/JPEG-XL,
  app web propia, agente LLM integrado, paridad 100% CDP con Chromium.
- **Antimetas:** un monolito de 350k líneas; quitar gates para "pasar"; adoptar
  proceso-per-page como sustituto de sandbox; medir sin método reproducible.

## 3. Arquitectura objetivo (después de las olas W12–W13)

```
blood/
  pkg/
    base/      ids, geometría, color, átomos            caps: []
    dom/       arena DOM, mutaciones                    caps: []
    html/      encoding, tokenizer, tree builder        caps: []
    css/       parser, selectores, cascada, media       caps: []
    raster/    paths, máscaras, layers, blending        caps: []
    fonts/     sfnt, CFF, WOFF/WOFF2, matching, shaping caps: []
    layout/    boxes, líneas, intrinsic, grid, panes    caps: []
    paint/     stacking, texto, imágenes, SVG          caps: []
    net/       Handle/Cmd/Event (sin autoridad)         caps: []
    netio/     I/O thread: sockets, TLS, cookies, caché caps: [.Clock,.Fs,.Net,.Process,.Env,.Random,.Scheduler]
    engine/    JS + web + DOM bindings + event loop     caps: []
    extract/   markdown, text, links, metadata, tablas  caps: []
    app/       CLI, servicio HTTP/MCP/CDP, agente, FFI  caps: [...] (único con FFI)
  third_party/ui/linux/sandbox_linux.c   (C mínimo, auditable)
```

Reglas duras (gate Python `check_caps_boundary`):
- `pkg/engine/package.blood` y todo `pkg/*` puro declaran `caps: []` y
  `allow_ffi` ausente/false; solo `netio` y `app` tienen caps/FFI.
- `workspace.blood` solo declara los dos grants estrechos equivalentes a BB:
  `via ["http","schedule"] -> [.Clock]` y `via ["http","tls.io"] ->
  [.Fs,.Net]`; `test_caps` solo en paquetes de test.
- `pkg/app` declara `ffi: Ffi { symbols: [...] }` explícito, sin
  `allow_ffi: true`.

## 4. Mapa de olas y dependencias

Crítico: **W12 → W13** (seguridad/arquitectura); **W15 → W16 → W17**
(render); **W18 → W19 → W20** (JS/web); **W14** y **W21** en paralelo
continuo.

| Ola | Tema | WPs | Depende de |
|---|---|---|---|
| **W12** | Frontera de capacidades y egress | P0.6, P0.9, P4.10 | — |
| **W13** | Proceso por documento + IPC | P0.7 | W12 |
| **W14** | Automatización de producto | P1.3b, P1.4b, P1.7, P1.8, P1.9 | — (P1.9 tras W12) |
| **W15** | Fuentes vectoriales | P2.1, P2.2 | W12 (paquetes) |
| **W16** | Fidelidad de layout | P2.3b, P2.4, P2.6 | W15 |
| **W17** | CSS, SVG, paint, PDF | P2.5, P2.7, P2.8a | W16 |
| **W18** | Event loop, Promise, async | P3.3 | W12 |
| **W19** | VM bytecode pausable | P3.9 | W18 |
| **W20** | Web platform y red | P3.4, P3.5, P3.6, P3.7, P3.8, P3.10 | W18/W19 |
| **W21** | Distribución, CI, conformidad y benchmarks | P4.6b, P4.7, P4.11 | continuo |

## 5. Detalle de olas y work packages

### Ola W12 — Frontera de capacidades y egress

**P0.6 — Motor `caps: []` + `net` puro vs `netio`.**
- Archivos: `blood/workspace.blood`, `blood/package.blood`, nuevos
  `blood/pkg/{engine,net,netio,app}/package.blood`, mover módulos puros de
  `blood/src/*` a `blood/pkg/*/src/` por capas (base/dom/html/css/raster/fonts/
  layout/paint/net/engine), `blood/src/browser/main.blood` como arranque delgado.
- Entregable: `engine` y `net` sin caps ni FFI; `netio` único con
  Fs/Net/Clock/Process/Random/Scheduler; `app` único con FFI acotado por lista
  de símbolos; grants de workspace reducidos a 2.
- Aceptación: `blood1 check`; nuevo gate `tools/check_caps_boundary.py` verde;
  tests existentes intactos; `--ui` y headless siguen compilando; `check_sizes`.
- Riesgo: mover 522 archivos rompe imports → hacerlo por capas con commits
  atómicos y alias temporales solo si Blood lo permite; no mezclar con features.

**P0.9 — Política de egress por IP resuelta (idea BB).**
- Archivos: nuevo `blood/src/net/net_policy.blood` (bloques IPv4/IPv6 IANA,
  metadatos cloud, IPv4-mapped/NAT64/6to4, loopback/privadas configurables),
  `nav.blood`, `remote.blood`, `agent_steps.blood`, `agent_mcp.blood`,
  `blood/src/browser/main.blood`, nuevo `net_policy_tests.blood`.
- Entregable: comprobar la IP **resuelta** en dial y en cada salto/proxy
  (anti-DNS-rebinding), no solo el literal; `--allow-private-ips` explícito;
  MCP con `--allow-origin` y `--allow-private-networks`.
- Aceptación: tests puros con tabla IANA y de resolución; `--mcp` rechaza
  `169.254.169.254` y rangos privados sin flag; `--dump`/render headless sin
  red por defecto (Landlock net).

**P4.10 — Docs/plan vivos y script de paridad versionado.**
- Archivos: `tools/measure_h5.py` (o `tools/h5_parity.py`), `README.md`,
  `docs/ARCHITECTURE.md` (mover histórico Rust a `docs/archive/`),
  `docs/SUPPORT.md` (Works/Not yet honesto), `AGENTS.md` enlace al plan.
- Aceptación: `python3 tools/measure_h5.py` imprime 93,57/83,32 y sale 0; gate
  `doc_tool_refs`/`workflow_scripts` en verde; `docs links` OK.

### Ola W13 — Proceso por documento + IPC tipado

**P0.7 — Worker por página/grupo, supervisor y sandbox por hijo.**
- Archivos: nuevo `blood/src/isolation/sandbox_protocol.blood` (mensajes `In`/`Out`
  serializados, sin punteros), `sandbox_launch.blood`, `sandbox_policy.blood`,
  `sandbox_linux.c/.h`, `main.blood`, nuevo `process_pool.blood`,
  `process_pool_tests.blood`.
- Entregable: `cruor serve`/`--process-per-page`/`--session` lanzan un hijo
  por grupo de páginas (hasta 20 ventanas con `opener`), entorno vacío por
  allowlist, `RLIMIT_AS/NOFILE/CORE`, `PDEATHSIG`, Landlock+seccomp aplicados
  en el hijo después de configurar IPC, supervisor RSS con kill/recycle,
  socket par con `SO_PEERCRED`/checks de PID, apagado limpio.
- Aceptación: test de crash aislado (script con trap mata solo su worker, el
  servicio responde 200); test de escape: `open("/etc/passwd")` y `connect`
  denegados dentro del hijo; `--dump`/PNG/MCP en proceso hijo; sin fugas de
  descriptores; `SECURITY.md` actualizado (workers + Landlock/seccomp).

### Ola W14 — Automatización de producto

**P1.3b — Catálogo único de tools y MCP de producto.**
- Archivos: nuevo `blood/src/agent/agent_tools.blood` (catálogo de ≥24 tools con
  schema, anotaciones y validación estricta), `agent_mcp.blood` (stdio +
  Streamable HTTP en `--mcp-http`), `agent_cli.blood`, `main.blood`,
  `agent_mcp_tests.blood`.
- Tools: `open/navigate/snapshot/click/fill/press/select/hover/wait/eval/
  audit/extract (markdown,text,links,metadata,tables)/screenshot/pdf/cookies/
  tabs/resize/location/network/wait_for`. `nextOffset` con tope 8 KiB/64 KiB.
- Entregable: CLI y MCP consumen el **mismo** catálogo; allowlist `--tools`;
  redacción de secretos; `look` repinta tras mutación; `do.sequence` con lexer
  de comillas; errores explícitos de método no soportado.
- Aceptación: tests de schema/validación por tool; E2E MCP con fixture local
  (initialize → tools/list ≥24 → call por tool); `--tools` rechaza; cuota
  256 llamadas/s y 64 contextos.

**P1.4b — Auditoría cableada y extracción pura.**
- Archivos: `audit.blood`, `main.blood` (`cruor audit`), `agent_steps.blood`,
  nuevo `extract.blood` (markdown/text/links/metadata/tables, `select` por
  schema JSON puro), `extract_tests.blood`.
- Aceptación: `cruor audit fixture.html` lista fallos y sale 1 si hay issues;
  `audit` como tool MCP; extractor con tests de tabla/enlaces/truncado.

**P1.7 — Servicio HTTP, OpenAPI y emulación.**
- Archivos: nuevo `blood/src/agent/agent_http.blood` (loopback, token `ct_eq`,
  Origin, `/health /ready /metrics /openapi.json`, `/v1/{html,text,markdown,
  links,screenshot,eval}`), nuevo `net_log.blood`, `emulation.blood`
  (`--clock-ms`, `--seed`, `--location`, `--timezone`, `resize`), `main.blood`.
- Aceptación: `curl` local a `/v1/html` y screenshot; OpenAPI generado desde
  schemas; sin token solo escucha en 127.0.0.1; `network`/`location`/`resize`
  en step runner; tests de auth/Origin/rate limit.

**P1.8 — Daemon `--session` + BiDi subset.**
- Archivos: nuevo `agent_session.blood`, `driver_bidi.blood`, `main.blood`,
  `sandbox_protocol.blood`.
- Entregable: socket Unix, `session.new/status`, `browsingContext.navigate/
  captureScreenshot/close`, `script.evaluate`, `input.performActions`;
  métodos fuera de scope devuelven `unsupported command` explícito.
- Aceptación: cliente WebSocket local driver recorre navigate+eval+click+
  screenshot; sesión sellada con token y Landlock/seccomp por worker.

**P1.9 — Distribución npm/Docker/MCP manifest.**
- Archivos: `packaging/npm/*`, `packaging/docker/Dockerfile`,
  `packaging/mcp/server.json`, `.github/workflows/release.yml`, `install.sh`.
- Aceptación: Docker `USER 65534`, `read_only`, `cap_drop: ALL`; `npx` arranca
  el binario release; manifest MCP válido; installer verifica SHA-256.

### Ola W15 — Fuentes vectoriales (mayor salto de paridad)

**P2.1 — `font_vector.blood`: outline → máscara cacheada.**
- Archivos: nuevos `blood/src/font_vector.blood`, `font_vector_tables.blood`,
  `font_mask_cache.blood` (≤400 cada uno), `font.blood`, `font_data.blood`,
  `font_advances.blood`, `raster.blood`/nuevos `glyph_mask.blood`,
  `font_vector_tests.blood`.
- Entregable: parseo TTF `cmap/head/hhea/hmtx/loca/glyf`, CFF/CFF2, TTC;
  `outline(face,glyph) -> Path` en unidades em; rasterizado AA a máscara 8-bit
  cacheada por `(face,glyph,size,quarter-pixel,contrast)` con tope 48 MB;
  autofit 26.6 para sizes pequeños; contraste de luminancia tipo Skia; LCD RGB
  opcional; adelantos siguen en `FONT_ADV_UNITS`.
- Aceptación: tests de outline (rectángulos, curvas, compuestos), caché LRU,
  tope de memoria, glifo faltante → `.notdef`; re-medición H5 con
  `tools/measure_h5.py` sube de 93,57/83,32 a ≥96/≥88 en `01-simple-article`
  y 7 fixtures simples; golden PNG actualizado con md5 viejo/nuevo en commit.

**P2.2 — `@font-face` y fuentes web.**
- Archivos: `style_cascade.blood`, `resource.blood`, `font_vector.blood`,
  nuevo `web_fonts.blood`, `web_fonts_tests.blood`.
- Entregable: descriptor `WebFace` (familia, peso/estilo, `unicode-range`,
  ascent/descent/size-adjust), indexado de metadatos perezoso, `declare_web →
  wanted_web → load_web/fail_web`, descompresión WOFF/WOFF2 capada 64 MiB,
  relayout al llegar la fuente, fallback por familia/peso/estilo.
- Aceptación: fixture con `@font-face` local y remoto servido por stub; sin
  red no bloquea el render; tope de bytes y glifos; tests de fallback.

### Ola W16 — Fidelidad de layout

**P2.3b — Grid maduro (CSS Grid §7–§12).**
- Archivos: dividir `grid.blood` en `grid_tracks.blood` + `grid_place.blood`
  (≤500), `layout.blood`, `style.blood`, `layout_block.blood`,
  `grid_layout_tests.blood`.
- Entregable: tracks en heap (sin tope 4), bitset de ocupación, colocación
  sparse/dense, line names y líneas negativas, `minmax()`, `auto-fit/auto-fill`,
  `fit-content`, dos pasadas columna→fila, spans multi-fila, subgrid básico.
- Aceptación: matriz de tests de tracks/colocación; nuevo fixture grid vs
  Chrome; `tools/measure_h5.py` sin regresión; rects grid ≥85% en suite propia.

**P2.4 — Intrinsic sizing cacheado.**
- Archivos: nuevo `layout_intrinsic.blood`, `layout_flex.blood`,
  `layout_block.blood`, `float_flow.blood`, `layout_table.blood`,
  `intrinsic_tests.blood`.
- Entregable: `(min_w,max_w)` cacheado por box con `NaN` = indefinido,
  `percent_chain`/`stretched_basis`, cuantización 1/64 px en la frontera
  intrínseca (no tras cada glifo), integración flex/grid/float/table.
- Aceptación: tests shrink-to-fit/min-max-content/porcentajes cíclicos;
  goldens estables; H5 sin regresión.

**P2.6 — `Pane`/stacking y clips.**
- Archivos: nuevos `scene.blood`, `stacking.blood`; `clip.blood`,
  `transform.blood`, `paint.blood`, `layout_position.blood`, tests.
- Entregable: posiciones absolutas, árbol de stacking items, `changes_canvas`
  (transform/opacity/filter/mask/clip), `reach` de tinta antes de pintar,
  replay de overflow clips, sticky/scroll básico.
- Aceptación: fixtures position/sticky/overflow/z-index; comparación vs Chrome
  de píxeles; sin regresión H5.

### Ola W17 — CSS, SVG, paint, PDF

**P2.5 — At-rules tipadas y capas.**
- Archivos: nuevos `css_conditional.blood`, `css_layers.blood`,
  `css_container.blood`, `css_scope.blood`; `css.blood`, `parser_entry.blood`,
  `style_cascade.blood`, tests.
- Entregable: `@supports`, `@layer` (orden y anidación), `@container`,
  `@scope`, `@keyframes`/animaciones basic, `@import` con orden; invalidación
  por `Effect::{None,Paint,Layout}`/versión de documento.
- Aceptación: fixture y tests por at-rule; cascada con capas; paridad sin
  regresión.

**P2.7 — SVG/path y paint avanzado.**
- Archivos: `svgpath.blood`, `svgshape.blood`, nuevos `svg_document.blood`,
  `paint_scene.blood`, `background_paint.blood`, tests.
- Entregable: caminos vectoriales analíticos (fill/stroke, clipping, masks),
  SVG inline/`<use>`/viewBox/transforms, gradientes radial/cónico completos,
  `background-clip: text`, filtros básicos.
- Aceptación: fixtures SVG/gradientes vs Chrome; tests de path; sin regresión.

**P2.8a — PDF vectorial (sin media).**
- Archivos: nuevo `pdf_writer.blood`, `pdf_tests.blood`.
- Entregable: export PDF de una página/escena con fuentes embebidas
  subconjuntadas, enlaces y tamaños de página; `cruor pdf URL -o out.pdf`.
- Aceptación: qpdf valida; texto extraíble; visual ≥95% en 10 fixtures.
- **No-objetivo:** decodificación de audio/video (BB tampoco lo tiene).

### Ola W18 — Event loop, Promise, async

**P3.3 — Scheduler tipado + microtasks + rAF + rejections.**
- Archivos: nuevo `event_loop.blood` (Task/Callback/Scheduler con
  deadlines/rank), `builtins_promise.blood` (`queueMicrotask`, thenable
  assimilation, unhandled/rejectionhandled), `js_timers.blood` (timers raíz,
  intervalos), `parser_expr.blood` (`await`), `interp*.blood`,
  `w5_script_host.blood`, `js_timers_tests.blood`/`event_loop_tests.blood`.
- Entregable: una cola de tareas + checkpoint de microtasks tras cada task,
  presupuesto 100k/deadline; `Timeout`/`setInterval`/`rAF` con timestamp
  compartido; `unhandledrejection` con resumen seguro; `wait` del step runner
  usa reloj real virtualizado.
- Aceptación: tests de orden microtask/timer/IO/rAF; rejection events;
  `wait <ms>` avanza timers reales virtuales; suite JS actual sin regresión.

### Ola W19 — VM bytecode pausable

**P3.9 — Bytecode con fuel y frames pausables.**
- Archivos: nuevos `js_bytecode.blood`, `js_vm.blood`, `js_vm_objects.blood`,
  `js_vm_tests.blood`; `interp.blood`/`interp_*.blood` detrás de feature
  `--vm`/`vm_enabled` hasta paridad.
- Entregable: compilación por función en primera llamada, instrucciones 32-bit
  + wide, inline caches por shape/epoch, value stack con frames (sin recursión
  del intérprete), GC mark-sweep en safepoints con `rt.no_gc`, límites de
  deadline/pasos/heap/profundidad, pausa de registers vivos para `await`/
  generadores, fast-path de `await` primitivo.
- Aceptación: runner test262 con pin externo (no vendorizado) ≥99,4% en
  todas las variantes; suite JS actual 100%; `--vm=0` conserva tree-walking
  como fallback temporal; benchmarks de arranque/memoria publicados.

### Ola W20 — Web platform y red

**P3.4 — `fetch`/Headers/Request/Response (GET/POST) puro + cola shell.**
- Archivos: nuevo `js_fetch.blood`, `w5_script_host.blood`, `agent_steps.blood`,
  `main.blood`, `js_fetch_tests.blood`.
- Entregable: descriptor puro de request/response con guards, BodyInit,
  AbortSignal, timeouts y tope de bytes; cola que el shell ejecuta con
  cookies/caché/egress; XHR después.
- Aceptación: tests deterministas con stub; JS nunca importa `http`; fixture
  fetch con cookie/redirect.

**P3.5 — `<script src>` externo con tope y orden.**
- Archivos: `js_dom.blood`, `w5_script_host.blood`, tests.
- Aceptación: fixture con dos scripts externos en orden, bloqueo/async/defer,
  tope de bytes y error de red sin trap.

**P3.6 — WebSocket (RFC 6455) + P3.7 HTTP/2 + TLS auditado.**
- Archivos: nuevo `ws.blood`, `net_policy.blood`, `nav.blood`, tests;
  `blood/package.blood` para h2; `docs/THREAT-MODEL.md`.
- Entregable: framing/masking/fragments/ping/pong/close con topes; WebSocket
  JS como máquina de estados; HTTP/2 puro (frames/HPACK límites) en `netio`;
  TLS 1.2/1.3 vía transporte auditado, sin copiar el TLS 1.2 de BB.
- Aceptación: eco WebSocket local; negociación ALPN h2 con servidor local;
  fuzz/matriz TLS documentada; sin regresión de red.

**P3.8 — WASM MVP con fuel.**
- Archivos: nuevos `wasm_decode.blood`, `wasm_validate.blood`,
  `wasm_exec.blood`, `wasm_api.blood`, `wasm_tests.blood`.
- Entregable: decode/validate/compile/execute MVP (Memory/Table/Global/Tag),
  `WebAssembly.*`, fuel y traps; runner spec externo pinneado.
- Aceptación: suite MVP + trap/fuel; `WebAssembly.Module` desde JS.

**P3.10 — WebCrypto + Canvas2D + Intl/Unicode (incremental).**
- Archivos: nuevos `webcrypto.blood`, `canvas2d.blood`, `intl.blood` (por
  partes ≤400); tests.
- Entregable: SHA-2/HMAC/AES-GCM/RSA/ECDSA/HKDF/PBKDF2/JWK; Canvas2D básico
  (rects/paths/text/images); `Intl` Collator/NumberFormat/DateTimeFormat.
- Aceptación: vectores de prueba propios; fixtures comparados vs Chrome.

### Ola W21 — Distribución, CI, conformidad y benchmarks (continuo)

**P4.6b — Release y packaging.**
- `install.sh` con verificación SHA-256 y `doctor`, Docker `USER 65534` +
  `read_only` + `cap_drop: ALL`, binario headless puro separado de `--ui`,
  tarball/AppImage/AUR/Flatpak/npm/npx, manifest MCP registry.
- Aceptación: release de prueba instala y ejecuta en limpio; `check_sizes` y
  hashes nativos verdes.

**P4.7 — CI endurecido.**
- Workflows: `pr-tests` sin path filters en gates, permisos `contents: read`,
  acciones pineadas por SHA, job `required` agregador (`if: always()`),
  matrix `check` + `test` + `deslop-please` + `blood lint` + CodeQL +
  Dependabot; build con `BLOOD_JOBS=1`/cgroup.
- Aceptación: PR de prueba muestra todos los checks y `required`; fork PR sin
  auto-aprobación de workflows.

**P4.11 — Conformidad y benchmarks reproducibles.**
- `tools/measure_h5.py` versionado; harness `tests/test262/` y `tests/wpt/`
  con pins externos (no vendorizados), scripts `tests/run`; benchmarks con
  regla de descarte >1% CPU ajena, cgroup y `raw.jsonl` + `results.md` (crawl
  933 páginas, screenshot, memoria RSS/PSS, tamaño binario).
- Aceptación: `docs/blood-port/CONFORMANCE.md` y `BENCHMARKS.md` con comandos,
  pins, exclusiones y artefactos; gates de frescura verdes.

## 6. Puertas por ola (todas obligatorias)

```
cd blood
BLOOD_TOOLCHAIN=0.0.19 BLOOD_CC=$HOME/.cache/cruor-deps/clang-wrap tools/blood1 check
BLOOD_TOOLCHAIN=0.0.19 BLOOD_CC=$HOME/.cache/cruor-deps/clang-wrap tools/blood1 test
BLOOD_TOOLCHAIN=0.0.19 BLOOD_CC=$HOME/.cache/cruor-deps/clang-wrap tools/blood1 build -o out
bash tools/check_sizes.sh ../blood/src
cd .. && python3 tools/check_docs_links.py && python3 tools/check_no_compile_gates.py
python3 tools/measure_h5.py
./blood/out --frame-probe && ./blood/out --cache-probe
```
- Cero warnings; tests previos 100%; goldens PNG solo con md5 viejo/nuevo;
  cada ola actualiza contadores de tests/docs y plan maestro §7.
- Ninguna ola reduce paridad H5/H6 ni apaga gates; los nuevos gates suben el
  total activo (objetivo ≥55).

## 7. Modelo de ejecución paralela (CEO + subagentes)

El detalle operativo está en
[`PARALLEL-EXECUTION-PLAYBOOK.md`](PARALLEL-EXECUTION-PLAYBOOK.md):
rondas `dispatch → sync → integrate → compile → test → build/gates → review →
commit`, con pipeline de dos carriles (mientras se compila la ola N, los
subagentes editan solo archivos disjuntos de la ola N+1).

1. **Orquestador (CEO):** no escribe código; publica la tabla de propiedad de
   archivos por ronda, lanza hasta 6 implementadores `hy4-flash` en paralelo,
   integra hooks en hotspots con un único stream integrador, compila **un
   batch por ola** con `tools/blood1` (cgroup 5 GB), corrige solo errores
   mecánicos triviales, ejecuta puertas, commit atómico `-s` y push.
2. **Contratos primero:** cada stream recibe en el prompt las firmas `pub`
   exactas que produce/consume; si hay dependencia, el productor crea primero
   el archivo con firmas y tests mínimos. Los hotspots (`main.blood`,
   `package.blood`, `workspace.blood`, `style_decl.blood`, `layout.blood`,
   `interp.blood`, `w5_script_host.blood`, `agent_steps.blood`, `ui.blood`,
   workflows, `tools/*`) tienen un solo dueño por ronda (tabla en el playbook).
3. **Subagentes:** nunca compilan/ejecutan Blood; TDD, ≤500 líneas/archivo,
   `// shortcut: <límite>, <cuándo subir>` + test, reporte con archivos +
   líneas, API, limitaciones por nombre y bloqueos.
4. **Fix paralelo:** los errores de `check`/`test` se agrupan por archivo dueño
   y se reparten en paralelo a los subagentes originales (follow-up); máximo 2
   rondas de fix por batch antes de dividir/revertir el WP.
5. **Revisión:** revisor solo lectura contra la puerta de aceptación de la ola
   y `deslop-please --allow .deslop-please.allow`; cero hallazgos nuevos.
6. **Licencia:** cada WP cita solo especificaciones (WHATWG/W3C/ECMA/RFC/
   OpenType/MCP); prohibido copiar de `$HOME/.cache/blood-browser-audit` o
   Hemoglobin; nota de clean-room en el commit cuando aplique.

## 8. Presupuesto de esfuerzo relativo y crítica

| Ola | Esfuerzo | Riesgo | Valor |
|---|---|---|---|
| W12 caps+egress | M | Medio (mover 522 archivos) | Fundacional |
| W13 proceso+IPC | L | Alto (procesos, C) | Seguridad/superación |
| W14 automatización | M/L | Bajo/Medio | ROI inmediato |
| W15 fuentes | M/L | Medio (goldens) | Paridad 96–97+ |
| W16 layout | L | Medio | Paridad grid/flex |
| W17 CSS/SVG/PDF | L | Medio | Cobertura |
| W18 scheduler/promise | M | Medio | JS moderno |
| W19 VM bytecode | L | Alto | test262/perf |
| W20 web/red | L | Medio/Alto (TLS) | Web platform |
| W21 distribución/CI | M | Bajo | Producto |

**Camino de menor tiempo a "equiparable":** W12 → W14 → W15 → W18 →
W13 → W16 → W19 → W20 → W17 → W21. Seguridad de base y automatización dan
impacto visible; fuentes y layout suben paridad; proceso y VM cierran la
brecha arquitectónica. Si hay que recortar, W20 (WebGL/AVIF/media) y W17
(PDF) son los últimos.

## 9. Riesgos y criterios de parada

| Riesgo | Mitigación |
|---|---|
| Mover a paquetes rompe imports/FFI | commits por capa, gate `check_caps_boundary`, fallback temporal aliases |
| Seccomp/Landlock en hijos rompen IPC/fuentes | allowlist probada en CI, `--no-sandbox` solo en tests, probe C obligatorio |
| Fuentes vectoriales rompen goldens/layout | mantener `FONT_ADV_UNITS`; H5 por fixture; commit con md5 viejo/nuevo |
| VM bytecode regresa JS | flag `--vm`, test262+suite actual antes de default; tree-walking fallback |
| Copiar sin querer código/datos no-MIT | revisión de licencia por WP; `$HOME/.cache/blood-browser-audit` solo lectura |
| Explosión de alcance | no-objetivos §2; WPs ≤500 líneas; una feature por WP |
| Sin auditoría de seguridad externa | no anunciar producción; `SECURITY.md` honesto y auditoría externa antes de release |
| Disco/RAM | `BLOOD_JOBS=1`, un build por ola, cgroup 5 GB, limpiar `out` |

**Criterio de parada/revisión:** si una ola supera 2 batches fallidos en
check/test o añade >5.000 líneas sin métrica verde, se divide o se revierte
el WP y se re-planifica en el master plan.

## 10. Primeros 3 batches concretos (arranque inmediato, en paralelo)

- **Batch D (W12, Ronda 1 con 5 streams):**
  - S1 `pkg_core`: `blood/pkg/{base,dom,html,css}/package.blood` + mover capa
    core/base/dom/html/css; dueño de `blood/workspace.blood` y
    `blood/package.blood`.
  - S2 `net_policy`: nuevo `blood/src/net/net_policy.blood` +
    `net_policy_tests.blood` (IANA/metadatos/IP resuelta), sin tocar aún
    nav/remote.
  - S3 `parity_tool`: `tools/measure_h5.py` + docs de paridad.
  - S4 `cap_gate`: `tools/check_caps_boundary.py` +
    `tools/check_no_compile_gates.py` (dueño único de gates).
  - S5 `arch_docs`: `docs/ARCHITECTURE.md` (histórico a `docs/archive/`),
    `docs/SUPPORT.md`, enlaces en `README.md`/`AGENTS.md`.
  - Integración (S6): hooks de `net_policy` + `--allow-origin`/
    `--allow-private-networks` en `nav.blood`, `remote.blood`,
    `agent_steps.blood`, `agent_mcp.blood`, `main.blood`.
- **Batch E (W12b/W13, en carril siguiente):** terminar P0.6 (mover capas
  restantes, grants estrechos, FFI allowlist) || P0.7a (protocolo `In`/`Out`
  puro, helpers C por hijo, `process_pool.blood`, launch/env) → integrador
  `main.blood` + tests E2E de crash aislado/escape + probe seccomp C.
- **Batch F (W14 || W15a):** catálogo de tools, `audit` cableado,
  `extract.blood`, `agent_http.blood`, `driver_bidi.blood`, emulación, docs
  npm/Docker/MCP (6 streams) || en otro carril S7 `font_vector_tables.blood`
  (parser TTF + tests de outline, archivos nuevos disjuntos).
