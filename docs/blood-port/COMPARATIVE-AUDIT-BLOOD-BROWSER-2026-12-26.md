# Auditoría comparativa: Blood Browser vs Cruor (2026-12-26)

> Objeto: <https://github.com/context-dot-dev/blood-browser> clonado en solo
> lectura en `/home/jp/.cache/blood-browser-audit` (HEAD `4d93131`, 2026-12-26).
> Licencia **MIT** (© 2026 Context.dev y contribuidores); Cruor es
> **MIT OR Apache-2.0**. Compatible con atribución, pero se mantiene la política
> *clean-room*: solo ideas/patrones y algoritmos desde WHATWG/W3C/ECMA/RFC/MCP;
> no copiar `.blood`, comentarios, docs, tests, tablas ni assets (el material de
> terceros de Blood Browser — Unicode v3, OFL, MPL-2.0 PSL, AV1, W3C, WHATWG,
> Khronos — queda fuera en todo caso).

## 0. Tamaño y alcance

| | Blood Browser | Cruor |
|---|---|---|
| Lenguaje | Blood 0.0.21 (pin en `workspace.blood`) | Blood 0.0.19 (pin W11 B) |
| Código | 1.626 `.blood` / ~352k líneas (2.885 archivos) | 522 `.blood` / ~101k líneas |
| Paquetes | `pkg/*` (21): `engine` 184k, `app` 30k, `css` 27k, `layout` 25k, `fonts` 13k, … | un paquete `blood` con `src/*` |
| Tests | ~2.67k bloques `test` + WPT/test262/WebDriver/Playwright/Puppeteer/Selenium propios | 2.256 bloques `test` + 43 gates Python + paridad H5/H6 vs Chrome |
| Binario | ~26 MB, Linux/macOS/Windows x64 | shell Blood + `libwgpu_native.so` 9,3 MB |
| Modelo | navegador headless para scraping/automatización/servicio | motor web embebible + shell/CLI |

## 1. Lo que Blood Browser hace mejor (con evidencia)

1. **Frontera de capacidades verificada por el compilador**: `pkg/engine`
   (`caps: []`) → `pkg/net` (`caps: []`, solo mensajes/handle) → `pkg/netio`
   (`[.Clock,.Fs,.Net,.Process,.Env,.Random,.Scheduler]`); `workspace.blood`
   declara solo 2 grants estrechos y `package.lock` solo 4 deps con caps.
   `docs/ARCHITECTURE.md` §"Ideas": *"Pages hold no authority"*.
2. **Proceso por página/grupo**: servicio + pool de workers (`pkg/app/pool.blood`,
   `worker.blood`), `posix_spawn`/socket pair, `RLIMIT_CORE=0`,
   `PR_SET_PDEATHSIG`, `NO_NEW_PRIVS`, supervisor RSS; `--process-per-page`,
   fork-launcher experimental con `SO_PEERCRED`. Límite 20 ventanas por grupo.
3. **Motor de renderizado ancho**: grid 1150 líneas (bitset ocupación, 1024
   tracks, `minmax/fit-content/auto-repeat`, named lines, subgrid, dos pasadas),
   intrinsic sizing cacheado, fuentes sfnt/CFF/CFF2/WOFF/WOFF2/variables/COLR +
   shaping (GSUB/GPOS, shapers árabe/indic/SEA), `@font-face` perezoso, bidi
   UAX #9, linebreak UAX #14, pintura vectorial AA con máscaras 8-bit y caché
   48 MB, SVG inline, Canvas2D, WebGL1/2 software, AVIF puro-Blood, print/PDF
   vectorial con subconjunto de glifos, formularios.
4. **JS de alta fidelidad**: VM de bytecode por función, inline caches, GC
   mark-sweep con safepoints, `Promise`/`async`/`await`/`queueMicrotask`/
   unhandled rejections, scheduler tipado `Task`/`Callback` con checkpoint de
   microtasks y deadline de despertar, rAF con timestamp compartido,
   test262 **103.338/103.970 (99,39%)**, WPT testharness **71,01%**, reftests
   **66,63%**, crash **100%**.
5. **Automatización y protocolos**: CLI (`html/markdown/links/extract/tables/
   metadata/eval/screenshot/pdf` + ~50 flags), HTTP `/v1/*` + OpenAPI + token,
   MCP stdio y Streamable HTTP (24 tools con schemas/annotaciones/cuotas),
   CDP (Playwright/Puppeteer ~97–99,8%), WebDriver + BiDi (WPT classic 98,14% /
   BiDi 99,55%), npm/npx, Docker, plugin Claude.
6. **Red y egress**: HTTP/2 (HPACK con límites), WebSocket, TLS 1.2/1.3 con
   ALPN (TLS 1.2 propio **sin auditar**), bloqueo de IPs IANA especiales y
   metadatos cloud, comprobación de IP resuelta (anti-DNS-rebinding), proxies,
   cookies con PSL/`SameSite`/`__Host-`/`__Secure-`/CHIPS `Partitioned`.
7. **Ingeniería**: documentación viva corta (`ARCHITECTURE.md` 243 líneas con
   contratos "frozen"), `docs/TOOLS.md` como contrato único de tools,
   `docs/CONFORMANCE.md` y `docs/BENCHMARKS.md` con pins/comandos/exclusiones
   reproducibles, CI multi-workflow (PR matrix, builds cruzados, CodeQL,
   publish con npm/Docker/MCP registry), benchmarks con regla de descarte
   (>1% CPU ajena) y cgroup, Docker `read_only`/`cap_drop: ALL`, `install.sh`
   con SHA-256, conjunto de tests externos pineados y no vendorizados.

## 2. Donde Cruor es más fuerte (no perder)

1. **Aislamiento OS real en headless**: Landlock (FS + red TCP) y seccomp-BPF +
   `RLIMIT_AS/NOFILE/CORE` + `PR_SET_DUMPABLE=0`/`PDEATHSIG` fail-closed
   (`sandbox_linux.c`, P0.1/P0.2/P0.5). Blood Browser dice explícitamente en
   `SECURITY.md` que los workers **no son un sandbox** y que no hay auditoría.
2. **Paridad visual medida contra Chrome** en el pipeline completo: **93,57**
   fixtures / **83,32** sitios reales (H5 cerrado con re-escopo), H6
   caché/cookies/frames cerrado. Blood Browser mide suites WPT/geometría, no
   PNGs por página contra Chrome.
3. **Gobernanza y reproducibilidad del motor embebible**: `AGENTS.md` único
   (<200 líneas), DAG explícito y testeado, 43 gates Python, `deslop-please`,
   `BLOOD_JOBS=1` con cgroup de 5 GB, tope de 500 líneas/archivo, presupuestos
   de simplicidad, plan maestro y roadmap vivo con deuda y ADRs.
4. **Superficie contenida**: ~101k líneas y foco embebible vs 352k líneas con
   app/servicio/agent/Next.js; requisito de compilación 20 GB en BB.
5. **Honestidad de límites**: `// shortcut:` con test, `-parity` re-escopada,
   sandbox `--ui` declarado sin aislamiento, SECURITY con gaps por nombre.

## 3. Brechas reales de Cruor (ordenadas)

1. **P0.6 — `caps: []` real**: Cruor aún tiene un solo paquete Blood; la
   frontera DAG es convención/revisión, no garantía del compilador. Extraer
   pipeline puro HTML/CSS/JS/layout/paint a paquete sin caps y confinar
   Fs/Net/Clock/FFI al shell/I/O.
2. **P0.7 — proceso por documento con IPC tipado** reutilizando el sandbox
   actual por hijo; supervisor RSS, entorno vacío, `--process-per-page`.
3. **P3.3 — scheduler tipado y Promise/async/await**: cola única tareas +
   microtasks, temporizadores raíz, unhandled rejections, rAF; después async/
   await (hoy `await` no es operador).
4. **P3.4/P3.5 — `fetch`/Headers/Request/Response puro + `handle` al shell**,
   `<script src>` externo con tope y orden.
5. **P2.1/P2.2 — fuentes vectoriales**: `FontDb.outline → Path` en unidades em,
   máscara 8-bit cacheada `(face,glyph,size,quarter-pixel,contrast,synth)`,
   autofit 26.6 y `@font-face` perezoso; desbloquea 97+ de paridad H5.
6. **P2.3–P2.7 — grid maduro** (tracks en heap, named lines, auto-fit,
   dos pasadas), intrinsic sizing compartido, `Pane`/stacking, at-rules
   (`@supports/@layer/@container/@scope`), SVG/path vectorial.
7. **P1.3/P1.4/P1.7 — catálogo único de tools**: `audit.blood` sin cablear a
   CLI/MCP; MCP con 4 tools opacas; añadir catálogo con schemas/annotaciones,
   `--tools` allowlist, `nextOffset` con tope de bytes, `--allow-origin`,
   `--clock-ms`/`--seed`, extracción pura markdown/text/links/metadata,
   `--json`/`--timings`; corregir `look` sin repaint y `do.sequence`.
8. **P0.9 — política de egress**: bloques IANA/metadatos, comprobación de IP
   resuelta en dial, proxies, CHIPS/particionado.
9. **P4.6/P4.7 — distribución y CI**: `install.sh` SHA-256, Docker
   `read_only`/`cap_drop`, npm/npx + MCP manifest, job `required` agregador,
   CodeQL, etc. (Cruor ya tiene tarball/AppImage/AUR/Flatpak).
10. **Docs**: versionar script de paridad en `tools/` (sigue pendiente),
    `ARCHITECTURE.md` con histórico Rust aparte, `SUPPORT` público honesto.

## 4. Adopciones recomendadas (sin copiar código)

| Prioridad | WP | Adopción (idea de BB) |
|---|---|---|
| 1 | P0.6 | `caps: []` en motor + `net` puro vs `netio` con autoridad; `test_caps` solo en tests |
| 2 | P0.7 | proceso por documento/grupo, pool secuencial, supervisor RSS, entorno vacío |
| 3 | P2.1/P2.2 | fuentes vectoriales con caché de máscaras y `@font-face` perezoso |
| 4 | P3.3 | `Task`/`Callback` scheduler con microtasks, timers raíz, rAF, rejection summary |
| 5 | P1.3/P1.4 | catálogo único de tools, auditoría cableada, `nextOffset`, allowlist, repaint en `look` |
| 6 | P0.9 | egress por IP resuelta + IANA/metadatos + CHIPS |
| 7 | P3.4/P3.5 | fetch puro con descriptor y ejecución en shell; `<script src>` externo |
| 8 | P2.3–P2.7 | tracks heap + named lines/auto-fit, intrinsic cache, Pane/stacking, at-rules |
| 9 | P4.6/P4.7 | installers SHA-256, Docker endurecido, CI `required` + CodeQL |
| 10 | P1.8/P3.7 | token `ct_eq` + Origin/loopback, TLS de transporte auditado (no copiar TLS 1.2 propio) |

## 5. Riesgos y límites a evitar

- **No copiar** el TLS 1.2/stack propio de BB (marcado "Unaudited. Not for
  production"); usar transporte auditado.
- **No adoptar** el proceso-per-page como sandbox: en BB los workers no son
  frontera de seguridad; Cruor debe sumar su Landlock+seccomp por hijo.
- **No copiar** el alcance completo (352k líneas, app/servicio/agent/WebGL) ni
  los datos con licencia de terceros de BB.
- **Límites honestos de BB**: sin audio/video (`play()` lanza
  `NotSupportedError`), WPT reftests 66,63%, grid 70% de rects, PDF visual
  96,37%, AVIF primer frame y 4–7× más lento, formularios aproximados, sin
  scrollbars, WebGL software.
- **Licencia**: si algún día se reutilizara texto/código literal MIT, añadir
  aviso de copyright y limitar esa parte a la opción MIT (no Apache-2.0-only);
  por defecto, clean-room y cita de especificaciones.

## 6. Veredicto

Blood Browser es la **referencia de alcance y arquitectura de producto** para
Cruor en automatización, fuentes/JS y modelo de capacidades. Cruor sigue siendo
la **referencia de seguridad OS y paridad visual medida** y debe conservar su
núcleo embebible pequeño. El siguiente salto de Cruor no es añadir protocolos:
es cerrar **P0.6 (caps: []) + P0.7 (proceso) + P2.1/P2.2 (fuentes)** y cablear
el catálogo de tools/auditoría, tomando de BB las ideas aquí listadas sin
copiar una línea.
