<p align="center">
  <img src="docs/branding/logo/dragon-final-512.png" width="300" alt="Cruor, el dragón">
</p>

<h1 align="center">Cruor Web Engine</h1>

<p align="center">
  <strong>Un motor de navegación web open source, escrito íntegramente en Blood (sin Rust).</strong><br>
  Sin forks de Blink, WebKit ni Gecko. Especificaciones WHATWG/W3C como objetivo;
  paridad real medida frente a Chrome en <a href="docs/blood-port/H5-PARITY.md">H5-PARITY.md</a>.
</p>

<p align="center">
  <a href="https://github.com/anomalyco/blood"><img src="https://img.shields.io/badge/Blood-0.0.23-crimson.svg" alt="Blood"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="docs/blood-port/H5-PARITY.md"><strong>Paridad medida</strong></a> ·
  <a href="docs/blood-port/BROWSER-ROADMAP.md"><strong>Hoja de ruta</strong></a> ·
  <a href="docs/GETTING-STARTED.md"><strong>Empezar</strong></a> ·
  <a href="docs/AGENT-INDEX.md"><strong>Índice (histórico Rust)</strong></a>
</p>

> **Pre-Alpha `v0.1.0`** · **motor 100 % Blood, sin Rust** (el árbol Rust está retirado en `crates/_retired/`).
> `tools/blood1 check`, `tools/blood1 build` y `tools/blood1 test` (**2696** bloques `test` en
> `blood/src/*.blood`; ver gate vigente). **Landlock FFI activo en el renderer headless**
> (hallazgo #33: `landlock: enforced` vía `third_party/ui/linux/sandbox_linux.c`); el shell
> `--ui` aísla por documento en un hijo con Landlock+seccomp por defecto
> (`--no-isolation` vuelve al proceso único con aviso). Caché HTTP y cookies persisten en disco
> (`.cruor-data`) y están conectados a `--ui` ([`H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md)).
> Paridad medida vs Chrome (2026-12-24, **8 fixtures y 3 páginas guardadas**; no re-medida): **93.57** en fixtures y **83.32** en sitios reales;
> **H5 CERRADO CON RE-ESCOPO** (≥ 93 / ≥ 83) y **H6 CERRADO**
> ([`H5-PARITY.md`](docs/blood-port/H5-PARITY.md),
> [`H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md)).

## ¿Qué es Cruor?

Cruor es un motor de navegación web moderno, open source e independiente, construido desde cero en **Blood**. No es un fork ni contiene Rust activo: implementa el pipeline completo —HTML, CSS, layout, paint, raster, red, JavaScript y shell de escritorio— con las especificaciones **WHATWG/W3C** como contrato.

- **Motor completo**: del tokenizador HTML al rasterizado, sin motores ajenos.
- **Paridad medida, no prometida**: 93.57 en fixtures y 83.32 en sitios reales frente a Chrome (medición del 2026-12-24 sobre 8 fixtures y 3 páginas guardadas; no re-medida) ([`H5-PARITY.md`](docs/blood-port/H5-PARITY.md)); H5 cerrado con re-escopo (≥ 93 / ≥ 83) y H6 cerrado.
- **Base Blood**: cero `unsafe`, arena de nodos con `NodeId`, DAG acíclico y pruebas deterministas.

## Estado del proyecto

El estado vivo —paridad medida, limitaciones y work packages abiertos— está en
[`docs/blood-port/BROWSER-ROADMAP.md`](docs/blood-port/BROWSER-ROADMAP.md),
[`H5-PARITY.md`](docs/blood-port/H5-PARITY.md) y
[`H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md).

Historial de versiones: **[`CHANGELOG.md`](CHANGELOG.md)**. El plan operativo de remediación es
[`docs/blood-port/REMEDIATION-PLAN.md`](docs/blood-port/REMEDIATION-PLAN.md), con la auditoría en
[`AUDIT-2026-12-24.md`](docs/blood-port/AUDIT-2026-12-24.md).

> **Documentos históricos (etapa Rust, retirada):** [`PROGRESS.md`](PROGRESS.md) (cabecera vigente,
> cuerpo histórico), [`docs/AGENT-INDEX.md`](docs/AGENT-INDEX.md),
> [spec v2](docs/superpowers/specs/2026-11-24-cruor-ambition-design.md) y
> [master plan M0–M12](docs/superpowers/plans/2026-11-24-cruor-ambition-master-plan.md).

## Empieza en 60 segundos

Requisitos: **Blood 0.0.23** (fijado en `blood/workspace.blood` y `blood/package.lock`;
el CLI cambia de toolchain automáticamente según ese pin). Para la ventana gráfica, X11 o Wayland.

```bash
cd blood

# Compilar el motor y la UI (BLOOD_CC opcional: wrapper de clang con
# ensamblador GNU y libwgpu_native; se respeta el valor del entorno si existe)
BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 build

# Abrir la ventana del navegador (campo de URL, Go, vista con scroll)
./cruor --ui

# Renderizar una página a PNG (modo headless)
tools/blood1 run -- fixtures/01-simple-article.html out.png 800

# Tests y comprobación estática
tools/blood1 test
tools/blood1 check
```

> `./cruor --ui` es la ventana del navegador y `./cruor page.html out.png W` el render headless a PNG.
> `cruor-rune`, `cruor-native` y `cruor-browser` son nombres del árbol Rust retirado.
> Los `<script>` inline, timers y `DOMContentLoaded` se ejecutan durante la navegación;
> la caché HTTP y las cookies persisten en `.cruor-data` y están conectadas a `--ui`
> ([`H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md)).

Guía completa: [`docs/GETTING-STARTED.md`](docs/GETTING-STARTED.md).

## Instalar en Linux

Estado: **pre-alpha**, solo x86_64, sin releases empaquetadas verificadas. Con un
binario ya compilado, `tools/install.sh ruta/al/cruor` lo instala en `~/.local`
sin sudo y `tools/uninstall.sh` lo retira conservando el perfil. Requisitos,
compilación redistribuible y limitaciones: [`packaging/README.md`](packaging/README.md).

## Visual

![Render determinista de una página de prueba](docs/images/showcase.png)

Captura histórica. El fixture complejo `showcase` pasó de **25.05 → 86.23** frente
a Chrome al integrar `float`, `background-image`, `var()` y `@media`; ver
[`H5-PARITY.md`](docs/blood-port/H5-PARITY.md). Más capturas en [`docs/SHOWCASE.md`](docs/SHOWCASE.md).

## Arquitectura

El workspace es un **DAG acíclico de paquetes Blood** especializados. Cada capa tiene un contrato estrecho y se verifica de forma independiente; el código vive en `blood/src` y los ports por capa en `blood/lanes`.

```mermaid
graph TD
    render["blood/src (pipeline) (Pipeline Orquestador)"]
    render --> html["blood/src/html (Parser WHATWG)"]
    render --> css["blood/src/css (Syntax, Cascade & Layers)"]
    render --> layout["blood/src/layout (BFC, IFC, Grid & Tables)"]
    render --> display["blood/src/display (Contrato de Display List)"]
    render --> raster["blood/src/raster (Rasterizador & PNG)"]
    render --> paint["blood/src/paint (Construcción de Display List)"]
    render --> net["blood/src/net (HTTP/1.1, TLS & Cache)"]
    render --> js["blood/src/js (JS Runtime & DOM Bindings)"]
    render --> fonts["blood/src/fonts (Tipografía, atlas 16 px)"]
    render --> image["blood/src/image (PNG, JPEG, GIF, WebP)"]
    render --> svg["blood/src/svg (Parser & Rasterizer)"]

    webview["blood/src/webview (API embebible)"] --> render
    browser["blood/src/browser (UI & Ventana)"] --> webview & sandbox["blood/src/sandbox (Aislamiento del renderer)"]
    html --> dom["blood/src/core (Arena de Nodos)"]
    layout --> dom
    paint --> image
```

<details>
<summary><strong>Ver los paquetes y sus responsabilidades</strong></summary>

| Paquete | Responsabilidad | Seguridad |
|---|---|:---:|
| `blood/src/core` | Arena de nodos DOM contigua con `NodeId` generacional libre de ciclos. | cero `unsafe` |
| `blood/src/html` | Tokenizador y árbol WHATWG HTML5 (conformidad en medición, ver `H5-PARITY.md`). | cero `unsafe` |
| `blood/src/css` | Parser CSS Syntax L3, Cascade Layers, Selectors L4 y Bloom pruning. | cero `unsafe` |
| `blood/src/layout` | Árbol de cajas, BFC, IFC, CSS Grid, Flexbox y Container Queries. | cero `unsafe` |
| `blood/src/display` | Contrato puro de DisplayList compartido por paint y raster. | cero `unsafe` |
| `blood/src/paint` | Construcción de DisplayList y orden de pintado CSS 2.2. | cero `unsafe` |
| `blood/src/raster` | Rasterizado 2D AA y codificación PNG determinista. | cero `unsafe` |
| `blood/src/webview` | API embebible sin ventana: load/frame/eventos/hit-test. | cero `unsafe` |
| `blood/src/image` | Decodificadores y codificador PNG, JPEG, GIF y WebP deterministas. | cero `unsafe` |
| `blood/src/fonts` | Atlas bitmap 16 px y carga de fuentes del sistema; sin shaping ni WOFF2. | cero `unsafe` |
| `blood/src/svg` | Parser XML de SVG y rasterizador vectorial analítico scanline. | cero `unsafe` |
| `blood/src/net` | URL WHATWG, HTTP/1.1 vía `pkg/http`, caché, cookies y TLS puro; sin HTTP/2. | cero `unsafe` |
| `blood/src/js` | Motor ECMAScript nativo, bindings DOM y Web Workers. | cero `unsafe` |
| `blood/src/main.blood` | Orquestador del pipeline completo de renderizado. | cero `unsafe` |
| `blood/src/browser` | Ventana `--ui` con barra de direcciones, pestañas (máx. 32, estado en memoria por pestaña) y vista pintada. | cero `unsafe` |
| `blood/src/sandbox` | Landlock FFI en `sandbox_landlock.blood` + `sandbox_linux.c`: **enforced** en renderer headless; `--ui` aislado por defecto en hijo sandbox; `--no-isolation` explícito (#33). | cero `unsafe` |
| `blood/lanes/bench-port` | Benchmarks reproducibles del pipeline. | cero `unsafe` |
| `blood/lanes/harness-port` | Runner de conformidad frente a WPT. | cero `unsafe` |

</details>

## Qué hay dentro

<details>
<summary><strong>HTML, CSS, red, JavaScript, render y shell</strong></summary>

- **HTML/CSS**: tokenizador, árbol DOM y cascada propios; `float`, `background-image`, `var()`, `@media` con comas y `<details>` colapsado implementados; la brecha residual es de rasterizado tipográfico (atlas bitmap 16 px vs Skia, ver [`H5-PARITY.md`](docs/blood-port/H5-PARITY.md)).
- **Red**: HTTP sobre `pkg/http` y `pkg/tls`, detección de charset, caché HTTP y cookies **persistidas en disco (`.cruor-data`) y conectadas a `--ui`** ([`H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md)).
- **JavaScript**: motor ECMAScript e intérprete con bindings de DOM; `<script>` inline, timers (`setTimeout`/`setInterval`) y `DOMContentLoaded` se ejecutan durante la navegación.
- **Render**: arena DOM con `NodeId` generacional, rasterizado CPU con AA y codificador PNG propio; `FrameBudget` evita repintados redundantes en `--ui`.
- **Shell**: ventana `--ui` (barra de direcciones, navegación, historial y página pintada), con Landlock en el renderer headless (#33) y modo headless `./cruor page.html out.png W`.

</details>

## Documentación

**Empezar**
- [`docs/GETTING-STARTED.md`](docs/GETTING-STARTED.md) — instalación, compilación y primeros pasos.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — arquitectura, modelo de memoria del DOM y política de dependencias.
- [`docs/SUPPORT.md`](docs/SUPPORT.md) — capacidades soportadas y limitaciones conocidas.
- [`docs/SHOWCASE.md`](docs/SHOWCASE.md) — galería de capturas y fixtures visuales.

**Estado y remediación (vigente)**
- [`docs/blood-port/BROWSER-ROADMAP.md`](docs/blood-port/BROWSER-ROADMAP.md) — hitos H1–H6 y Estado abierto/verde.
- [`docs/blood-port/H5-PARITY.md`](docs/blood-port/H5-PARITY.md) — paridad medida frente a Chrome.
- [`docs/blood-port/H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md) — caché, cookies y frame budget.
- [`docs/blood-port/REMEDIATION-PLAN.md`](docs/blood-port/REMEDIATION-PLAN.md) — plan de remediación de la auditoría.
- [`docs/blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`](docs/blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md) — plan de catching-up y superación.
- [`docs/blood-port/PARALLEL-EXECUTION-PLAYBOOK.md`](docs/blood-port/PARALLEL-EXECUTION-PLAYBOOK.md) — playbook de ejecución paralela.

**Documentación histórica (etapa Rust)**
- [`PROGRESS.md`](PROGRESS.md) — cabecera vigente y cuerpo generado por el árbol Rust retirado.
- [`docs/AGENT-INDEX.md`](docs/AGENT-INDEX.md) — índice histórico M0–M12.
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) — metodología de benchmarks.
- [`docs/FUZZING.md`](docs/FUZZING.md) — fuzzing continuo y triaje.

**Comunidad**
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — convenciones, DCO, TDD y gates.
- [`docs/AI-QUICKSTART.md`](docs/AI-QUICKSTART.md) — arranque para agentes de IA.
- [`SECURITY.md`](SECURITY.md) — modelo de seguridad y reporte de vulnerabilidades.
- [`CHANGELOG.md`](CHANGELOG.md) — historial de versiones.

## Marca y mascota

La mascota oficial de Cruor es un dragón curioso y valiente. La ficha de marca, los archivos y las variantes están en [`docs/branding/README.md`](docs/branding/README.md).

## Contribuir

Cruor es pre-alpha y el trabajo se organiza en **work packages (WPs)** atómicos y verificables:

- [`docs/work-packages/BOARD.md`](docs/work-packages/BOARD.md) — cola priorizada por impacto × frecuencia.
- [`docs/work-packages/SCHEMA.md`](docs/work-packages/SCHEMA.md) — campos, criterio de aceptación y comando de verificación.
- [`docs/blood-port/REMEDIATION-PLAN.md`](docs/blood-port/REMEDIATION-PLAN.md) — work streams W1–W6 con puertas de aceptación.

Para elegir trabajo: `python3 tools/wp_plan.py --board --profile light` (o `heavy`, heredado de la etapa Rust). Los agentes preparan PRs, nunca fusionan.

## Seguridad / limitaciones

**Sandbox (#33):** Landlock (ABI V11) está **enforced** en el renderer headless (`landlock: enforced`, deny-by-default salvo raíz de recursos y directorio de salida) y en el hijo por documento del shell `--ui` por defecto (Landlock deny-all + seccomp + rlimits; fuentes enviadas por IPC). `--no-isolation` es explícito y avisa. macOS Seatbelt y Windows Job Object siguen `Unsupported`. TLS es pre-alpha sin auditar. No trates Cruor como un navegador seguro para navegación de producción.

**Cadena de suministro FFI (#34):** `blood/third_party/ui/lib/libwgpu_native.so` es un binario **opcional de escritorio** (~9,7 MB, solo necesario para `--ui`). Su SHA-256 está registrado en `blood/third_party/ui/lib/libwgpu_native.so.sha256` y **verificado automáticamente** por `tools/check_native_hashes.py` (gate activo `native_hashes` en `tools/check_no_compile_gates.py`); `package.lock` no admite aún hashes de artefactos nativos. El hardening ELF (`RELRO`, `NOW`, stack protector) proviene de la **política de linker por defecto de Blood**. Ver [`REMEDIATION-PLAN.md`](docs/blood-port/REMEDIATION-PLAN.md).

Para reportar vulnerabilidades, **no abras un issue público**. Usa un aviso de seguridad privado en GitHub o consulta [`SECURITY.md`](SECURITY.md):

- [Abrir aviso privado](https://github.com/juanpimg/Cruor/security/advisories/new)
- Política, severidad (CVSS 3.1) y plazos de divulgación en [`SECURITY.md`](SECURITY.md).

## Licencia

Cruor se distribuye bajo doble licencia, a tu elección:

- **MIT** — [`LICENSE-MIT`](LICENSE-MIT)
- **Apache 2.0** — [`LICENSE-APACHE`](LICENSE-APACHE)

*(La fuente DejaVu Sans incluida en los recursos de pruebas conserva su propia licencia en `blood/src/fonts/tests/fixtures/LICENSE-DejaVu.txt`).*
