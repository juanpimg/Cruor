# Cruor — Hoja de ruta viva

Plan único y breve para llevar a Cruor de pre-alpha a un navegador web 100 %
funcional. Sin fechas inventadas: cada línea se marca cerrada cuando hay
medición reproducible y tests en verde.

## Línea base verificada

- **Motor:** 100 % Blood (`0.0.23`), sin árbol Rust.
- **Estructura:** 819 archivos `.blood` en 15 carpetas por capa (`blood/src/`),
  **0 violaciones congeladas del DAG** (`docs/architecture-baseline.toml`
  vacío), tope duro de 500 líneas por archivo.
- **Calidad:** 21/21 gates sin compilación activos y suite Blood (3 039+ tests)
  + sonda de aislamiento en CI.
- **Seguridad:** aislamiento por documento activo por defecto en `--ui`
  (Landlock + seccomp + rlimits); red y storage intermediados por el padre.
  TLS 1.3 pre-alpha sin auditar (ver [`../SECURITY.md`](../SECURITY.md)).
- **Medidas vigentes:**
  - Paridad visual H5 vs Chrome ([`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md)):
    **94.34** (8 fixtures) / **87.41** (3 sitios legacy) / **85.45** (20 sitios
    held-out, 2026-12-30).
  - Compatibilidad real ([`blood-port/SITE-COMPAT.md`](blood-port/SITE-COMPAT.md)):
    30 sitios públicos medidos con capturas y recuento honesto.
  - Caché/cookies/frames ([`blood-port/H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md)):
    persistencia en `.cruor-data`, revalidación `304`/`ETag` y `FrameBudget`.

## Track 1 — Compatibilidad web real (`SITE-COMPAT.md`)

Prioridades directas según los fallos medidos en los 30 sitios:

1. **Parser y runtime JS:** cerrar errores de sintaxis en sitios reales (7
   sitios afectados), resolución de módulos ES (4 sitios), `Invalid URL`,
   `Cannot find global object` y límites de ejecución en páginas pesadas.
2. **CSS / layout / paint:** reducir la brecha visual y de texto perdido frente
   a Chrome en sitios reales (18 sitios con diferencias de disposición/pintado).
3. **Red y estabilidad:** depurar errores de carga (`duckduckgo`, `amazon`) y
   contener el consumo de memoria (RSS) en páginas complejas.

## Track 2 — Frontera de capacidades por paquetes

1. Extraer paquetes `blood/pkg/*` con `caps: []` y sin FFI en el motor puro
   (`base`, `dom`, `html`, `css`, `raster`, `fonts`, `layout`, `paint`, `net`,
   `engine`).
2. Aislar autoridad OS en `netio` (red, TLS, cookies, caché) y `app` (CLI,
   ventana, FFI explícita con lista cerrada de símbolos).
3. Añadir un gate Python que verifique la frontera `caps: []`.

## Track 3 — Estándares y plataforma web

1. **JS:** ampliar conformidad con test262 ([`blood-port/JS-CONFORMANCE.md`](blood-port/JS-CONFORMANCE.md))
   y evolucionar el intérprete hacia bytecode pausable si el perfilado lo exige.
2. **WPT:** activar más suites en `tests/wpt/` ([`WPT.md`](WPT.md)).
3. **Fuentes y layout:** shaping/webfonts (`@font-face`/WOFF2) y Grid completo
   (subgrid, áreas nombradas).
4. **Red moderna:** evaluar Fetch/WebSocket/HTTP/2 junto con los riesgos de TLS
   ([`blood-port/HTTP2-TLS-RISK.md`](blood-port/HTTP2-TLS-RISK.md)).

## Track 4 — Shell diario, seguridad y releases

1. **Toolchain Blood:** planificar la subida del pin desde `0.0.23` hacia
   `0.0.30+` (`blood/workspace.blood`, `blood/package.lock` y `.github/workflows/ci.yml`
   a la vez).
2. **TLS y seguridad:** decidir estrategia de TLS auditado antes de retirar el
   aviso pre-alpha; mantener el sandbox en headless y `--ui`.
3. **Distribución Linux:** releases reproducibles (`release.yml`, AUR, Flatpak)
   y soporte en [`SUPPORT.md`](SUPPORT.md).
