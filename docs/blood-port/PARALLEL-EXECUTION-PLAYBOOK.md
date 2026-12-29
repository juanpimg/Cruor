# Playbook de ejecución paralela con subagentes (2026-12-26)

> Acompaña a [`CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`](CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md).
> Objetivo: maximizar velocidad manteniendo **un solo compilador** (RAM) y
> cero conflictos de archivos. El orquestador actúa como CEO: no escribe
> código; reparte, integra, compila por lotes, verifica y hace commit/push.

## 0. Reglas de oro

1. **Un archivo, un dueño por ronda.** Ningún archivo se edita por dos
   subagentes a la vez. El reparto se publica en una tabla de propiedad antes
   de lanzar la ronda.
2. **Contratos primero.** Cada stream declara las firmas `pub` exactas que
   produce y consume (`Interfaces` en el prompt). Si dos streams dependen uno
   del otro, el productor crea primero el archivo con las firmas y tests
   mínimos; el consumidor trabaja contra esas firmas aunque el cuerpo aún no
   exista.
3. **Los subagentes nunca compilan ni ejecutan Blood.** Solo el orquestador
   ejecuta `tools/blood1 check|test|build` (un build a la vez, cgroup 5 GB,
   `BLOOD_TOOLCHAIN=0.0.19`, `BLOOD_CC=/home/jp/.cache/cruor-deps/clang-wrap`).
4. **Un batch = una compilación base + como máximo 2 recompilaciones de
   arreglo.** Si tras 2 rondas de fixes no está verde, se divide o revierte el
   WP y se replanifica.
5. **Hotspots con integrador único.** Los archivos compartidos
   (`main.blood`, `package.blood`, `workspace.blood`, `style_decl.blood`,
   `layout.blood`, `interp.blood`, `w5_script_host.blood`, `agent_steps.blood`,
   `ui.blood`, workflows, `tools/*`) los toca **un solo stream integrador**
   por ronda; los demás exportan funciones `pub` en archivos propios y el
   integrador añade el call-site de una línea cuando el dueño termina.
6. **Licencia:** clean-room. Se leen los informes de auditoría y specs; nunca
   se copia código/comentarios/docs/tests/datos de
   `/home/jp/.cache/blood-browser-audit` ni de Hemoglobin. Cada archivo `.blood`
   ≤500 líneas (objetivo 400). Cada límite deliberado lleva
   `// shortcut: <límite>, <cuándo subir>` + test.
7. **TDD en cada stream:** test mínimo que falla + implementación mínima +
   refactor en verde. El orquestador solo arregla errores mecánicos triviales
   (`let mut`, `move`, `mut` en call-site, imports); todo lo demás vuelve al
   subagente dueño.
8. **Modelo de subagentes:** todos usan exactamente
   `openkodo/deepseek-v4.1-flash-1214` (DeepSeek V4.1 Flash 1214 vía OpenKodo),
   sin fallback; si no está disponible o da rate-limit, el orquestador se
   detiene y pregunta al dueño. El orquestador solo orquesta (reparte, compila,
   verifica, hace commit) y verifica `session_v2.model` de cada sesión hija:
   `{"id":"deepseek-v4.1-flash-1214","providerID":"openkodo"}`. Otro modelo se
   descarta.

## 1. Roles

| Rol | Quién | Puede editar | Puede compilar/ejecutar | Responsabilidad |
|---|---|---|---|---|
| **Orquestador (CEO)** | sesión principal | nada (solo parches mecánicos triviales y docs de estado) | sí, `tools/blood1` en serie | repartir, fijar propiedad, integrar, compilar, verificar, commit/push, reportar |
| **Implementador** | subagente (§0.8) | solo sus archivos asignados | nunca | tests + implementación + `// shortcut:` + reporte con archivos/líneas/limitaciones |
| **Integrador** | subagente (§0.8, 1 por ronda) | lista corta de hotspots asignada | nunca | hooks de una línea, wiring, resolver tipos entre streams |
| **Revisor** | subagente (§0.8, solo lectura) | ninguno | nunca | auditar contra la puerta de aceptación y `AGENTS.md`; hallazgos con `file:line` |
| **Fixer** | mismo subagente dueño (follow-up) | sus archivos | nunca | corregir errores de `check`/`test` reportados textualmente |

## 2. Ronda y pipeline (dos carriles)

```
Ronda R:
  1. DISPATCH         orquestador lanza N implementadores en paralelo (archivos disjuntos)
  2. SYNC             esperar a que todos los de R terminen (no compilar aún)
  3. INTEGRATE        stream integrador (o follow-up de 1 línea) + revisión de propiedad (git diff)
  4. COMPILE          check (1 compilador)
  5. FIX (paralelo)   errores de check repartidos por área a los dueños; repetir COMPILE si hubo cambios
  6. TEST             blood1 test; fallos repartidos por archivo a los dueños; FIX paralelo
  7. BUILD + GATES    build -o out, sizes, docs links, gates, measure_h5, probes
  8. REVIEW           revisor solo lectura contra aceptación de la ola
  9. COMMIT/PUSH      commit atómico -s y push a main
 10. PIPELINE         mientras 4-9 corre para la ola N, los subagentes de la ola N+1
                      pueden editar SOLO archivos no presentes en los commits de N
```

**Pipeline de dos carriles:** el orquestador puede lanzar la edición de la
siguiente ronda mientras compila/verifica la actual, con la regla de que los
archivos de la siguiente ronda no se solapan con los pendientes de la actual.
Si la compilación actual falla por un problema arquitectónico (no mecánico),
se pausa el carril de edición y se prioriza resolver.

## 3. Límites de concurrencia

- **Máximo 6 implementadores simultáneos** en edición (más el integrador y el
  revisor si aplica), suficiente para saturar sin perder trazabilidad.
- **1 compilación/build a la vez**; entre `check` y `test`/`build` no se lanza
  otro trabajo Blood. Los subagentes pueden seguir editando archivos disjuntos
  mientras el orquestador compila.
- **Rondas de fix:** 1 ronda paralela por tipo de fallo (check, test); si un
  área concentra >50% de fallos, se divide antes de reintentar.
- **Tamaño de batch:** un batch agrupa 1 ola (3–6 WPs) o una fracción
  vertical coherente. Si el diff supera ~4.000 líneas, se parte en dos batches
  con la misma puerta.

## 4. Plantilla de prompt (implementador)

```
Trabaja en Cruor (/home/jp/Escritorio/Proyectos/Cruor). NO compiles ni ejecutes
Blood/ blood1. Edita EXCLUSIVAMENTE: <lista exacta de archivos>.
NO edites ningún otro archivo; si necesitas un cambio fuera, repórtalo.

WP <id> — <objetivo>. Specs: <WHATWG/W3C/ECMA/RFC §>. Clean-room: no copies
de /home/jp/.cache/blood-browser-audit ni Hemoglobin.
Interfaces que consumes: <firmas>/archivos existentes>.
Interfaces que produces: <firmas pub exactas>.
Tests obligatorios: <nombres de test y asserts concretos>.
Reglas: ≤500 líneas/archivo; `// shortcut: <límite>, <cuándo subir>` + test;
TDD; sin unsafe; sin estado global; sigue el estilo de blood/src.
Reporte final: archivos + líneas, API pública, shortcuts, limitaciones por
nombre, y cualquier bloqueo.
```

Para **integrador**: lista de hooks exactos (`archivo:línea`, llamada de una
línea) y verificación de que solo toca sus hotspots. Para **revisor**: solo
lectura, checklist de aceptación de la ola + `git diff --stat` + reglas
`AGENTS.md`.

## 5. Olas, streams paralelos y puntos de sincronización

> `||` = en paralelo en la misma ronda; `→` = siguiente ronda del batch.

### W12 — Capacidades + egress + docs (Batch D)
- **Ronda 1 (5 streams):**
  - S1 `pkg_core`: `blood/pkg/{base,dom,html,css}/package.blood` + mover capa core/base/dom/html/css; `blood/workspace.blood`, `blood/package.blood` (dueño único de hotspots de build).
  - S2 `net_policy`: `blood/src/net_policy.blood` nuevo + `net_policy_tests.blood`; tabla IANA/metadatos/IP resuelta; sin tocar nav/remote todavía.
  - S3 `parity_tool`: `tools/measure_h5.py` + docs `H5-PARITY.md`/`README` refs; solo `tools/` y `docs/`.
  - S4 `cap_gate`: `tools/check_caps_boundary.py` nuevo + `tools/check_no_compile_gates.py` (dueño único); lee layout objetivo de S1.
  - S5 `arch_docs`: `docs/ARCHITECTURE.md` → histórico a `docs/archive/ARCHITECTURE-RUST.md`; `docs/SUPPORT.md` nuevo; `README.md`/`AGENTS.md` enlaces (solo docs).
- **Ronda 2 (integración):** S6 integrador toca `nav.blood`, `remote.blood`, `agent_steps.blood`, `agent_mcp.blood`, `main.blood` (hooks `net_policy` + `--allow-origin`/`--allow-private-networks`); S1/S2/S3/S4 corrigen en paralelo si check/test falla.

### W13 — Proceso por documento (Batch E)
- **Ronda 1 (4 streams):** S1 `sandbox_protocol.blood` puro + tests; S2 C `sandbox_linux.c/.h` per-child hardening helpers + tests Blood de decisión; S3 `process_pool.blood` (spawn/pool/supervisor) + tests; S4 `sandbox_launch.blood` env allowlist/policy + tests.
- **Ronda 2:** S5 integrador `main.blood` + `agent_mcp.blood` + `state`/servicio; S6 tests E2E de crash aislado/escape; fixers en paralelo. Verificación C con probe seccomp obligatoria.

### W14 — Automatización (Batch F, se solapa con W15 en otro carril)
- **Ronda 1 (6 streams):** S1 `agent_tools.blood` catálogo ≥24 tools + schemas/tests; S2 `extract.blood` puro + tests; S3 `agent_http.blood` servicio/OpenAPI/auth + tests; S4 `driver_bidi.blood` + `agent_session.blood`; S5 `net_log.blood` + `emulation.blood`; S6 packaging npm/Docker/MCP manifest/CI release.
- **Ronda 2:** integrador `main.blood`/`agent_mcp.blood`/`agent_cli.blood`/`agent_steps.blood` (catálogo único, `audit` cableado, HTTP/MCP/CLI); tests E2E por tool; revisor.
- **Carril paralelo W15a:** S7 `font_vector_tables.blood` (TTF cmap/head/hhea/hmtx/loca/glyf) + tests outline, archivos nuevos sin solape.

### W15 — Fuentes vectoriales (Batch G)
- **Ronda 1 (5 streams):** S1 `font_vector.blood` + `font_vector_tables.blood` (outline, CFF/CFF2/TTC); S2 `glyph_mask.blood` + `font_mask_cache.blood` (máscara 8-bit, LRU 48 MB, autofit); S3 `web_fonts.blood` (`@font-face` model, WOFF/WOFF2); S4 `font_advances`/`font_data` tests; S5 integrador `font.blood` + `raster.blood` + `style_cascade.blood`/`resource.blood` hooks + `style_decl` (fuentes web).
- **Ronda 2:** medición H5 versionada + goldens con md5 viejo/nuevo; revisión de parity.

### W16 — Layout (Batch H) || W17 CSS/SVG (carril parcial)
- **W16 Ronda 1:** S1 `grid_tracks.blood`; S2 `grid_place.blood`; S3 `layout_intrinsic.blood`; S4 `scene.blood`/`stacking.blood` + `clip` tests; S5 integrador `grid.blood`/`layout.blood`/`style.blood`/`layout_block.blood`/`paint.blood` hooks.
- **W16 Ronda 2:** tests de layout vs Chrome + `measure_h5.py`; revisor.
- **W17 Ronda 1 (disjunto):** S6 `css_conditional/layers/container/scope`; S7 `pdf_writer.blood`+tests; (SVG/paint en ronda siguiente por solape con `paint.blood`).

### W18 — Event loop/Promise (Batch I) || W19 preparación
- **Ronda 1:** S1 `event_loop.blood` (Task/Callback/Scheduler) + tests; S2 `builtins_promise.blood` (queueMicrotask/assimilation/rejections) + tests; S3 `js_timers.blood` (timers raíz/rAF); S4 `parser_expr`/`interp` `await` (dueño único de `interp*.blood`); S5 integrador `w5_script_host.blood` + `agent_steps.blood` (wait real virtual) + `main.blood`.
- **W19 paralelo:** S6 `js_bytecode.blood` formato/compilador puro + tests; S7 `js_vm.blood` esqueleto de frames/fuel + tests.

### W19 — VM completa (Batch J)
- **Ronda 1:** S1 `js_bytecode` (wide/inline caches); S2 `js_vm_objects` + GC safepoints; S3 `interp` flag `--vm`/fallback + tests de paridad; S4 `tests/test262` runner pinneado + `tools` (sin vendorizar) + scripts; S5 revisor/bench arranque-memoria.
- **Ronda 2:** activar default solo con test262 ≥99,4% y suite actual 100%.

### W20 — Web platform/red (Batch K, 2 batches si hace falta)
- **Ronda 1 (6 streams):** S1 `js_fetch.blood` (descriptor puro GET/POST/AbortSignal) + tests; S2 `js_dom`/`w5_script_host` `<script src>` (dueño único de host); S3 `ws.blood` framing RFC 6455 + tests; S4 h2 cliente puro + ALPN/TLS auditado en `netio`; S5 `wasm_decode/validate/exec` MVP + tests; S6 `webcrypto` + `canvas2d` + `intl` inicial.
- **Ronda 2:** integrador `main.blood`/`agent_steps.blood` (cola fetch/scripts/ws), tests E2E con stubs/servidores locales, fuzz TLS/WASM, revisor.

### W21 — Distribución/CI/conformidad (carril continuo en paralelo)
- **Ronda continua (4 streams):** S1 `install.sh`/Docker/npm/npx/MCP manifest; S2 workflows CI `required`/CodeQL/Dependabot; S3 `tools/tests/test262|wpt` harness pinneado + `docs/blood-port/CONFORMANCE.md`; S4 `bench/` cgroup + `raw.jsonl` + `docs/blood-port/BENCHMARKS.md`.
- Se ejecuta en solape con W14–W20 mientras no toque archivos de `blood/src` en edición.

## 6. Tabla de propiedad de hotspots por ola

| Hotspot | Ola W12 | W13 | W14 | W15 | W16 | W17 | W18 | W19 | W20 | W21 |
|---|---|---|---|---|---|---|---|---|---|---|
| `blood/workspace.blood`, `package.blood` | S1 | — | — | — | — | — | — | — | — | — |
| `blood/src/main.blood` | S6 | S5 | integrador | — | — | — | S5 | — | integrador | — |
| `style_decl.blood` | — | — | — | integrador | — | integrador | — | — | — | — |
| `style.blood` / `layout_block.blood` | — | — | — | — | integrador | integrador | — | — | — | — |
| `layout.blood` | — | — | — | — | integrador | — | — | — | — | — |
| `interp*.blood` | — | — | — | — | — | — | S4 | S3 | — | — |
| `w5_script_host.blood` | — | — | — | — | — | — | S5 | — | S2 | — |
| `agent_steps.blood`/`agent_mcp.blood` | S6 | S5 | integrador | — | — | — | — | — | S6 | — |
| `ui.blood` | — | — | — | — | — | — | — | — | — | — |
| `tools/*` | S3/S4 | — | S6* | S5* | — | — | — | S4 | — | S1/S3/S4 |
| `.github/*` | — | — | S6* | — | — | — | — | — | — | S2 |
| `docs/*` | S5/S3 | — | S6 | S5* | — | — | — | S4 | — | S3/S4 |

`*` = ese stream solo toca esos archivos de tools/docs/CI, no código del motor.
Cada ronda debe publicar en el prompt la lista exacta de archivos y el
orquestador comprueba `git status --short` antes de compilar que nadie salió
de su propiedad.

## 7. Integración, commits y manejo de fallos

- **Integración:** al cerrar SYNC, el orquestador revisa `git diff --stat` y
  `git diff` de hotspots; si hay solape fuera de propiedad, se revierte el
  archivo y se pide al dueño. Los hooks de una línea se aplican en INTEGRATE
  antes de `check`.
- **Commits:** uno por batch cuando todos los WPs comparten prueba; si un WP
  queda verde de forma independiente, commit atómico por WP (mismo mensaje
  Conventional Commits + DCO `-s`) antes de seguir. Push a `main` tras cada
  batch verificado; nunca pushear en rojo.
- **Fallo de check:** parsear salida y agrupar por archivo dueño; dispatch
  paralelo de fixers con el mensaje literal y límites. Triviales (`let mut`,
  `move`, `mut` en call-site) los corrige el orquestador.
- **Fallo de test:** mismo reparto por archivo (shell/MCP/grid/cookies/...);
  el fixer lee el test y la implementación. Si el fallo es de expectativa de
  test, ajustar el test y anotar por qué; si es de implementación, corregir.
- **Revisión final:** revisor solo lectura contra la puerta de aceptación de
  la ola (`check`, `test`, `build`, sizes, docs links, gates, measure_h5,
  probes) y `deslop-please --allow .deslop-please.allow`; cero hallazgos
  nuevos. Reportar limitaciones por nombre y actualizar plan maestro §7,
  roadmap y contadores.

## 8. Cuadro de mando por ronda (plantilla de estado)

```
Ola: W12 | Batch: D | Ronda: 1
Propiedad:
  S1 pkg_core:    blood/pkg/{base,dom,html,css}/package.blood, workspace, package
  S2 net_policy:  blood/src/net_policy*.blood
  S3 parity_tool: tools/measure_h5.py, docs/H5-PARITY.md
  S4 cap_gate:    tools/check_caps_boundary.py, tools/check_no_compile_gates.py
  S5 arch_docs:   docs/ARCHITECTURE.md, docs/archive/*, docs/SUPPORT.md, README, AGENTS
Estado: dispatch → sync → integrate → compile → test → build/gates → review → commit
Bloqueos: (ninguno)
Compilaciones usadas: 0/3
```

## 9. Primera acción al aprobar este diseño

Lanzar la **Ronda 1 de W12 (Batch D)** con los 5 streams de §5 en paralelo,
con `S1` como dueño de `workspace.blood`/`package.blood` y `S4` como dueño de
los gates. Los subagentes editan sin compilar; al cerrar los 5, el
orquestador integra `S2` en nav/remote/CLI (`S6`), ejecuta `check`, reparte
fallos y sigue el pipeline.
