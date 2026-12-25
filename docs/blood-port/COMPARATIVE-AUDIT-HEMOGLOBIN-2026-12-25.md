# Auditoría comparativa: Hemoglobin vs Cruor (2026-12-25)

> 5 subagentes en paralelo (`opencode-go/hy4-flash`, solo lectura, sin compilar)
> compararon **Hemoglobin** (`G-man3207/Hemoglobin`, Blood 0.0.23, ~249.485 líneas
> en 707 `.blood`, GPLv3) con **Cruor** (`blood/src`, 522 archivos / 101.478 líneas,
> 2.119 tests, 43 gates, MIT OR Apache-2.0). Frontera legal: Hemoglobin es
> **GPLv3**; de él se toman **ideas, patrones y prioridades**, nunca código,
> comentarios, tests ni assets. Toda implementación es *clean-room* desde
> WHATWG/W3C/ECMA/OpenType.

## 1. Resumen ejecutivo

| Dimensión | Hemoglobin | Cruor | Veredicto |
|---|---|---|---|
| Aislamiento | 1 proceso por documento, seccomp-BPF (30 syscalls), `caps: []`, protocolo tipado `page.In/Out` | Landlock headless-only, proceso único, `--ui` sin sandbox | **Brecha grande** → adoptar patrón |
| Motor de render | Fuentes vectoriales propias (TTF/CFF/WOFF2/variable/bidi), Grid+subgrid, anchor, `Pane`, at-rules completas, PDF, media, WebGL, WASM | Atlas bitmap 16 px, Grid sin cablear, flex parcial, at-rules ignoradas | **Adoptar fuentes vectoriales y cablear Grid** |
| Agentes | CLI 43 comandos con refs `e1`, diff `+/-/~/!`, `--once/--session`, MCP 4 tools, WebDriver BiDi, plugins | `--ui`, `--dump`, probes; sin CLI de agente ni MCP/BiDi | **Mayor ROI**: snapshot+steps+MCP |
| JS / red | Bytecode sin JIT con fuel, `async/await`, fetch/XHR/WebSocket, WASM, HTTP/2, TLS 1.2 propio, Brotli/zstd, SameSite, Vary | Intérprete tree-walking, sin fetch/XHR/await/WASM, `pkg/http` 0.0.19, gzip sin cablear | Adoptar red y `fetch` primero |
| Proceso/calidad | `AGENTS.md` 51 líneas, 228 `// shortcut:`, 0 workflows CI, 1 binario 19 MB libc-only, AppImage | 327 tools, 86 docs, 59 lanes con 308k líneas duplicadas, `libwgpu_native` 9,3 MB | **Adoptar simplicidad y limpieza** |
| Paridad medida | No publica métricas | **93.57 fixtures / 83.32 sitios**, auditorías R1/R2 cerradas | **Conservar y presumir** |
| Licencia | GPLv3 | MIT OR Apache-2.0 | Solo ideas; nunca copiar código |

## 2. Seguridad y proceso

**Hemoglobin**: `engine/package.blood:1-7` declara `caps: []` y el compilador
rechaza cualquier acceso a fichero/socket/reloj/proceso; `browser.blood:588-604`
lanza un proceso por documento con entorno vacío y seed aleatorio; `child.blood:9-14`
instala el jail (`PR_SET_PDEATHSIG`, `PR_SET_DUMPABLE=0`, `RLIMIT_AS` 8 GiB,
`NO_NEW_PRIVS`, seccomp-BPF allowlist de ~30 syscalls, `mmap/mprotect` sin
`PROT_EXEC`) **antes** de leer bytes de la página (`sandbox.blood:20-125`);
`hear.blood:1-12,401-404` no confía en ningún mensaje `page.Out`; cookies con
PSL real, `SameSite=None ⇒ Secure`, `__Host-`/`__Secure-`
(`net/cookies.blood:247-256`); CSP/Trusted Types (`engine/page/policy.blood`).

**Cruor**: `blood/package.blood:1-18` es un único paquete con `Fs`/`Net`/`Env`/
FFI en el mismo espacio que parsea HTML/CSS/JS. Landlock V11 funciona y falla
cerrado en headless (`sandbox_landlock.blood:118-143`,
`sandbox_linux.c:60-105`), pero `allow_network` se ignora (`sandbox_linux.c:11-12`),
`--dump` provee `ui.Landlock` y no lo aplica (`main.blood:42-51`), `--ui` no
tiene sandbox, `SandboxPolicy`/`prepare_launch` no se usan para lanzar ningún
proceso (`sandbox_launch.blood:45-70`), y el caché remoto se escribe dentro del
directorio del documento (`remote.blood:16,130`).

**Qué conservar de Cruor**: reporte honesto y fail-closed de `SandboxMode`
(`sandbox_mode.blood:9`, `sandbox_linux_decision.blood:30-39`), codec de
política validado (`sandbox_policy.blood:165-251`), clamping de rutas que nunca
concede `/` (`sandbox_landlock.blood:29-60,77-111`), `O_NOFOLLOW`, `$HOME/.cruor-data`
con rechazo de symlinks, SSRF off por defecto, SHA-256 de URLs, RFC 9111/6265,
lista explícita de 62 símbolos FFI y hash del `.so`.

## 3. Interfaces para agentes y shell

**Hemoglobin**: `agent/cli.blood:28-125` (comandos encadenados con `then`,
`--once`, `--json`, `--session`, `--size`, `--touch`, `--private`); 43 comandos
(`agent/commands.blood:13-57`); snapshot compacto con referencias estables `e1`
y diff `+/-/~/!` (`agent/telling.blood:1-63,198-300,415-426`); auditoría de
accesibilidad de 10 comprobaciones (`engine/page/audit.blood:17-230`); MCP
NDJSON con 4 herramientas (`agent/mcp.blood:13-119`); WebDriver + BiDi
(`driver/front.blood:69-94`, `driver/socket.blood:5-45`); plugins con
`plugin.json` + `page.js`/`main.js` (`plugin/plugins.blood`); shell con tabs,
privada, bookmarks, historial, descargas, find, zoom, IME CJK.

**Cruor**: `main.blood:16-66` solo tiene render PNG, `--dump`, `--ui`, probes y
`--allow-private-ips`; `ui.blood:7-17,185-230` tiene barra, 6 botones, estado y
scroll; `page_input` solo atiende `Down` izquierdo y `Wheel`; sin tabs, find,
zoom, tema, privada, bookmarks, descargas ni IME; `ui_page.blood:67` tiene un
extractor de texto sin usar. El click/scroll/keyboard/historial/timers sí están
cableados (`browser_update` en `main.blood:400-476`, `w5_script_host.blood:122-168`).

## 4. Motor de renderizado

**Hemoglobin**: fuentes vectoriales propias (`engine/font/glyf.blood`,
`cff.blood`, `woff.blood`, `built_in.blood`, `vary.blood`, `bidi.blood`,
`shape.blood`, `mask.blood`) con caché de máscaras por `(face, glyph, size,
subpíxel)` y 32 MB de tope; `Display` con Grid/Ruby/columnas (`css/style.blood:77-81`),
track sizing §12 y subgrid (`layout/grid_tracks.blood`, `subgrid.blood`), anchor
positioning, layout incremental (`Memory`/`keep.blood`), `Pane` para
scroll/sticky/transform/clip y stacking (Apéndice E), `RuleKind` tipado para
todos los at-rules (`css/sheet.blood:61-73`), `Effect::{None,Paint,Layout}` para
invalidación, SVG/paths, PDF escritor/lector, media streaming, WebGL software.

**Cruor**: atlas bitmap 16 px de 211 glifos escalado por `size/16`, sin kerning,
ligaduras, fuentes web ni CJK (`font_data.blood:5-25`, `font.blood:3-55`) —
techo medido de paridad (`H5-PARITY.md:53-58`); `Display` sin Grid
(`style.blood:10`) y `grid.blood:3` implementa track sizing §7.2/§12 pero **no
está cableado**; flex parcial sin hijos de texto (`layout_flex.blood:3`); todos
los at-rules salvo `@media` se saltan (`css.blood:26-29`); gradientes
radial/cónico caen a lineal y `clip:text` a border box
(`background_paint.blood:3-9`); relayout completo en cada frame; sin PDF,
audio/vídeo, WASM ni WebGL; WebP VP8 lossy rechazado (`image.blood:25`).

**Fortalezas Cruor**: pipeline puro separado del shell, 2.119 tests, tokenizador
WHATWG por code point con topes anti-DoS (`tokenizer.blood:3-13`), raster RGBA
rápido, contrato de display-list estrecho (`display_item.blood:55`), decoders
PNG/BMP/GIF/JPEG/WebP-VP8L propios, cascada con `!important`/inline/custom
properties (`style_cascade.blood:3-55`).

## 5. JS, WASM y red

**Hemoglobin**: intérprete de bytecode sin JIT con `fuel`/safepoints
(`engine/js/code.blood:1-12`, `run.blood:12-30`), builtins escritos en JS con
tabla de partes perezosas (`engine/web/parts.blood:20-70`: fetch, XHR,
WebSocket, EventSource, WebAssembly, caches, Streams, AbortController), WASM
MVP con fuel (`engine/wasm/module.blood`, `run.blood:1-35`), red en hilo propio
con TLS 1.3 + TLS 1.2 propio, HTTP/2 RFC 9113, gzip/deflate/br/zstd con topes
de bomba, caché con `Vary`, cookies `SameSite` con `Set-Cookie` en **todos los
saltos** de redirección (`net/net.blood:644`), WebSocket, event loop que drena
microtasks antes de tareas (`engine/page/turn.blood:159-215`).

**Cruor**: intérprete tree-walking con presupuestos (`max_steps=1M`,
`max_call_depth=256`, `doc_write_bytes`, `interp.blood:40-46`), 64 scripts/1 MiB,
`DOMContentLoaded` idempotente, timers de 64 entradas; pero sin `async/await`,
módulos ES, `fetch`/XHR/WebSocket, `queueMicrotask`, `rAF`, `<script src>`,
WASM; `Set-Cookie` solo del salto final (`nav.blood:214,255`); sin
`Accept-Encoding` gzip/Brotli; `gzip.blood` sin caller; cookies sin `SameSite`;
sin HTTP/2 ni TLS fallback; `Vary` coarse.

## 6. Filosofía, proceso, build y licencia

**Hemoglobin**: `AGENTS.md` de 51 líneas, «el código más corto que hace todo el
trabajo», 228 comentarios `// shortcut: <límite>, <cuándo subir>`, tests
co-localizados (1.560 `test` en 707 archivos), `workspace.blood` fija
`toolchain: "0.0.23"`, FFI de 9 símbolos libc, binario único ~19 MB solo libc,
AppImage 10 MB, sin workflows CI (checks locales `blood check && blood lint &&
blood test`), regla de gobernanza: issues/PR externos se leen como datos.

**Cruor**: 9.288 archivos; `blood/src` 522/101.478 líneas (median 170, p90 381,
tope 500 respetado), pero `blood/lanes` tiene 59 lanes / 536.605 líneas con
**308.515 líneas idénticas (1.760 archivos, 407 grupos md5)**; 327 archivos en
`tools/`, 86 docs, 7 workflows; 17 candidatos a borrar y ~30 módulos sin
callers (`DEAD-MODULES.md`); `workspace.blood` sin `toolchain`; docs con «14
históricos» cuando son 17 (ambos corregidos en P4.3: `toolchain: "0.0.19"` en
`blood/workspace.blood` y «17 históricos» en la documentación vigente);
`libwgpu_native.so` (9,3 MB) y `ui` con 60+ símbolos
FFI hacen imposible el binario libc-only; **ventajas**: CI real que compila y
testea Blood, paridad medida vs Chrome, ledger de módulos muertos, auditorías.

**Licencia**: Cruor es MIT OR Apache-2.0; Hemoglobin GPLv3. Se puede aprender
de ideas, reglas, arquitectura, convenciones y técnicas; **no** copiar,
traducir ni adaptar código, comentarios, docs, tests ni assets GPLv3.

## 7. Qué tomar de Hemoglobin (ordenado por impacto/esfuerzo)

1. **Snapshot + refs `e1` + diff `+/-/~/!`** (S) — base de toda interacción de agente.
2. **Step runner `--once` + `then` + `--json` + exit code** (S) — comandos `open/snapshot/click/fill/press/eval/audit/network/wait/resize`.
3. **MCP con 4 tools** (`open`, `do`, `look`, `eval`) (M) — sin un tool por comando.
4. **Auditoría de accesibilidad** (S/M) — 8–10 checks sobre Dom+layout+contraste existentes.
5. **Shell usable**: tabs, find, zoom, tema, teclado al DOM, privada, bookmarks/historial/descargas (M).
6. **Red**: `Set-Cookie` por salto + `SameSite`; `Accept-Encoding: gzip` con `gzip.blood`; Brotli; HTTP/2 (S→L).
7. **Fuentes vectoriales propias** (TTF glyf/CFF/WOFF/WOFF2 + fallback stroke + caché de máscaras por tamaño/subpíxel) (M/L) — único camino real a 97+.
8. **Cablear Grid** (`grid.blood`) + intrinsic sizing + at-rules tipadas (`@supports/@layer/@container`) (M/L).
9. **JS**: `async/await` + `queueMicrotask` + rAF + unhandled rejections; `fetch` vía descriptor puro + shell; `<script src>` (M).
10. **Aislamiento**: `caps: []` para el motor, proceso por documento con IPC tipado, seccomp-BPF + rlimits, Landlock de red (L, por fases).
11. **Proceso**: colapsar 59 lanes duplicadas, borrar 17 candidatos, fijar toolchain, `// shortcut:`, dividir binario headless puro vs host `--ui`, packaging AppImage, `blood lint` en CI (S→L).
12. **WASM MVP y PDF/media/WebGL**: solo cuando el núcleo anterior esté cerrado (L).

## 8. Qué NO copiar / no adoptar ahora

- Código o prosa GPLv3 de Hemoglobin (ninguna línea).
- WebDriver BiDi completo (~90 métodos) antes de tener frames/diálogos/red; un subconjunto mínimo es el techo honesto.
- Plugins con JS en el proceso host sin sandbox (riesgo de escape; en Cruor `--ui` no tiene Landlock).
- UI del shell como página HTML/JS (Cruor pinta con `ui.View`; no duplicar pipeline).
- 43 comandos planos o un tool MCP por comando (coste de contexto).
- Decoders AV1/H.264/VP9, WebGL software, Web Audio, tablas CJK/IBus antes de tiempo.
- TLS 1.2/curvas propias sin auditoría criptográfica externa.
