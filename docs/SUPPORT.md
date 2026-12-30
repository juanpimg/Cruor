# Soporte y estado de Cruor

> Documento honesto de capacidades: qué funciona hoy (con evidencia) y qué aún no.
> El estado vivo de paridad y work packages está en
> [`blood-port/BROWSER-ROADMAP.md`](blood-port/BROWSER-ROADMAP.md),
> [`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md) y
> [`blood-port/H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md).
> Histórico Rust: [`archive/ARCHITECTURE-RUST.md`](archive/ARCHITECTURE-RUST.md).

## Funciona (con evidencia)

| Capacidad | Evidencia |
|---|---|
| HTML (tokenizador + árbol) | `../blood/src/html.blood`, `../blood/src/html_tests.blood`; conformidad medida en [`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md) |
| CSS (syntax, selectores, cascada, valores) | `../blood/src/css.blood`, `../blood/src/css_tests.blood` |
| Layout (block, inline, tablas, flex, grid básico) | `../blood/src/layout.blood`, `../blood/src/grid.blood`, `../blood/src/layout_tests.blood`, `../blood/src/grid_tests.blood` |
| Paint / raster / PNG determinista | `../blood/src/paint.blood`, `../blood/src/raster.blood`, `../blood/src/paint_tests.blood` |
| Paridad visual vs Chrome | **93.57** fixtures / **83.32** sitios reales (medición del 2026-12-24 sobre **8 fixtures y 3 páginas guardadas**; no re-medida); H5 cerrado con re-escopo (≥ 93 / ≥ 83) — [`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md) |
| Landlock + seccomp en renderer headless | `../blood/src/sandbox_landlock.blood`, `../blood/third_party/ui/linux/sandbox_linux.c`; `landlock: enforced` (#33); detalles en [`../SECURITY.md`](../SECURITY.md) |
| MCP (4 tools: `open`, `do`, `look`, `eval`) | `../blood/src/agent_mcp.blood`, `../blood/src/agent_mcp_tests.blood`; [`blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md`](archive/blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md) |
| Step runner (`--once`, `then`, `--json`) | `../blood/src/agent_cli.blood`, `../blood/src/agent_steps.blood`, `../blood/src/agent_cli_tests.blood` |
| Auditoría pura (`cruor audit`) | `../blood/src/audit.blood`, `../blood/src/audit_tests.blood` |
| gzip (RFC 1952) | `../blood/src/gzip.blood`, `../blood/src/gzip_tests.blood`, `../blood/src/p3_gzip_tests.blood` |
| Cookies por hop / persistencia | `../blood/src/cookie.blood`, `../blood/src/cookie_jar.blood`, `../blood/src/cookie_tests.blood`, `../blood/src/p0_cookie_tests.blood`; [`blood-port/H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md) |
| Grid básico (tracks, gaps, auto-placement) | `../blood/src/grid.blood`, `../blood/src/grid_tests.blood`, `../blood/src/grid_layout_tests.blood` |
| SVG (paths y shapes básicos) | `../blood/src/svgpath.blood`, `../blood/src/svgshape.blood`, `../blood/src/svgpath_tests.blood` |

## Aún no (limitaciones conocidas)

| Capacidad | Estado |
|---|---|
| Fuentes vectoriales / web fonts (WOFF2) | WOFF2 no implementado (sin decodificador); el render usa atlas bitmap 16 px y hay parser/rasterizador vectorial parcial (`font_vector_*.blood`) sin cablear al paint; ver [`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md) y [`../SECURITY.md`](../SECURITY.md) |
| Grid completo / subgrid | Solo MVP (tracks fixed/%/fr/auto, gaps, auto-placement); subgrid y áreas avanzadas pendientes |
| `fetch` API (JS), WASM, WebSocket, HTTP/2 | No implementado en producción; solo helpers de framing/HPACK en la etiqueta `archive/lanes-incubator` (fuera del pipeline); red HTTP/1.1 vía `pkg/http` |
| CDP / WebDriver / BiDi | No implementado (BiDi de texto existe, no protocolo); `navigate`, `performActions`, `subscribe` y la captura sin render responden `unsupported operation`; `hover` de MCP responde no soportado |
| TLS 1.2 | No soportado: solo TLS 1.3; ver [`blood-port/HTTP2-TLS-RISK.md`](blood-port/HTTP2-TLS-RISK.md) |
| Audio / video | Fuera de alcance actual |
| PDF | No implementado |
| WebGL / Canvas 2D | No implementado |
| Pestañas del shell (`--ui`) | Hasta 32 pestañas con estado en memoria aislado por pestaña (`TabSnapshot`); render en hijo sandbox por documento |
| Shell `--ui` aislado | Hijo por documento con Landlock deny-all + seccomp + rlimits; `--no-isolation` explícito con aviso |
| Proceso por documento | Activo por defecto en `--ui` (IPC tipado, fuentes/fetch/storage/timers por IPC; fetch con credentials/CSP/SRI/mixed/IP y Set-Cookie HttpOnly) |
| Límites de carga | Hasta 1000 imágenes por página, 128 MiB por carga y plazo global de 20 s; caché de disco LRU de 256 MiB (`CRUOR_DISK_CACHE_MB`, 0 la desactiva); 3000 cookies, 50 por dominio; Public Suffix List completa (`tools/update_psl.sh`) |
| Bloqueo opcional | Desactivado por defecto; `CRUOR_BLOCK_HOSTS=dominio,otro` bloquea esos hosts y sus subdominios |
| Shell diario | Sesión e historial persistentes, find/zoom, copiar/pegar, menú contextual, pestañas y atajos habituales |

## Comandos de verificación

```bash
cd blood
tools/blood1 check
tools/blood1 test
tools/blood1 build -o out
```

Véase [`../AGENTS.md`](../AGENTS.md) y [`ARCHITECTURE.md`](ARCHITECTURE.md) para el DAG y las reglas.
