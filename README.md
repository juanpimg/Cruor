<p align="center">
  <img src="docs/branding/logo/dragon-final-512.png" width="300" alt="Cruor, el dragón">
</p>

<h1 align="center">Cruor Web Engine</h1>

<p align="center">
  <strong>Un motor de navegación web open source, escrito desde cero en Blood.</strong><br>
  Sin forks de Blink, WebKit ni Gecko. Conformidad WHATWG/W3C verificada contra WPT.
</p>

<p align="center">
  <a href="https://github.com/anomalyco/blood"><img src="https://img.shields.io/badge/Blood-0.0.19-crimson.svg" alt="Blood"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg" alt="License"></a>
  <a href="PROGRESS.md"><img src="docs/status/badge-tests.svg" alt="Tests"></a>
  <a href="PROGRESS.md"><img src="docs/status/badge-conformance.svg" alt="Conformance"></a>
  <a href="PROGRESS.md"><img src="docs/status/badge-crates.svg" alt="Crates"></a>
  <a href="PROGRESS.md"><img src="docs/status/badge-unsafe.svg" alt="unsafe"></a>
</p>

<p align="center">
  <a href="PROGRESS.md"><strong>Estado vivo</strong></a> ·
  <a href="docs/GETTING-STARTED.md"><strong>Empezar</strong></a> ·
  <a href="docs/ARCHITECTURE.md"><strong>Arquitectura</strong></a> ·
  <a href="docs/AGENT-INDEX.md"><strong>Hoja de ruta</strong></a>
</p>

> **Pre-Alpha `v0.1.0`** · **20 paquetes Blood** · motor verde (`blood check`, `blood build`, `blood test` 1895/1895).
> La estrategia vigente es **M0–M12**; las cifras antiguas (Q1–Q4, «anti-objetivos», «12 meses», topes de subtests) no son válidas. Todo número publicado es **conseguido** y verificable en [`PROGRESS.md`](PROGRESS.md).

## ¿Qué es Cruor?

Cruor es un motor de navegación web moderno, open source e independiente, construido desde cero en **Blood**. No es un fork: implementa el pipeline completo —HTML, CSS, layout, paint, raster, red, JavaScript y shell de escritorio— con las especificaciones **WHATWG/W3C** como contrato y **WPT / `html5lib-tests`** como verificación continua.

- **Motor completo**: del tokenizador HTML al rasterizado, sin motores ajenos.
- **Conformidad medible**: HTML5 100 % (4 suites), CSS Syntax WPT 30/30, gate PASS.
- **Base sólida**: 20 paquetes Blood, cero `unsafe`, DAG acíclico y pruebas deterministas.

## Estado del proyecto

![Mapa de progreso M0–M12 (criterios verificados)](docs/status/progress.svg)

El estado vivo —tests, hitos cerrados y pendientes— está en **[`PROGRESS.md`](PROGRESS.md)**. La cobertura de capacidades es un informe aparte ([`coverage.html`](docs/status/coverage.html)); el aspecto real en webs se publica en **[`real-sites.html`](docs/status/real-sites.html)**. Historial de versiones: **[`CHANGELOG.md`](CHANGELOG.md)**.

> **Hoja de ruta vigente:** [estrategia y barra de producción](docs/superpowers/specs/2026-11-24-cruor-ambition-design.md) · [master plan M0–M12](docs/superpowers/plans/2026-11-24-cruor-ambition-master-plan.md) · [índice operativo](docs/AGENT-INDEX.md) · [tablero de work packages](docs/work-packages/BOARD.md).

## Empieza en 60 segundos

Requisitos: **Blood 0.0.19+**. Para la ventana gráfica, X11 o Wayland.

```bash
cd blood

# Compilar el motor y la UI
BLOOD_CC=/home/jp/.cache/cruor-deps/clang-wrap tools/blood1 build

# Abrir la ventana del navegador (campo de URL, Go, vista con scroll)
./cruor --ui

# Renderizar una página a PNG (modo headless)
tools/blood1 run -- fixtures/01-simple-article.html out.png 800

# Tests y gate de conformidad
tools/blood1 test
tools/blood1 check
```

> `cruor-rune` es el shell interactivo. `cruor-native` es el CLI headless (capturas, PDF, WebDriver e IPC); `cruor-browser` queda como librería de servicios.

Guía completa: [`docs/GETTING-STARTED.md`](docs/GETTING-STARTED.md).

## Visual

![Render determinista de una página de prueba](docs/images/showcase.png)

Render determinista de una página compleja: CSS externo con `@import` y media queries, tablas, posicionamiento y PNG decodificado. Más capturas en [`docs/SHOWCASE.md`](docs/SHOWCASE.md).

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
    render --> net["blood/src/net (HTTP/2, TLS & Cache)"]
    render --> js["blood/src/js (JS Runtime & DOM Bindings)"]
    render --> fonts["blood/src/fonts (Tipografía & WOFF2)"]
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
| `blood/src/html` | Tokenizador y árbol WHATWG HTML5 con conformidad 100 %. | cero `unsafe` |
| `blood/src/css` | Parser CSS Syntax L3, Cascade Layers, Selectors L4 y Bloom pruning. | cero `unsafe` |
| `blood/src/layout` | Árbol de cajas, BFC, IFC, CSS Grid, Flexbox y Container Queries. | cero `unsafe` |
| `blood/src/display` | Contrato puro de DisplayList compartido por paint y raster. | cero `unsafe` |
| `blood/src/paint` | Construcción de DisplayList y orden de pintado CSS 2.2. | cero `unsafe` |
| `blood/src/raster` | Rasterizado 2D AA y codificación PNG determinista. | cero `unsafe` |
| `blood/src/webview` | API embebible sin ventana: load/frame/eventos/hit-test. | cero `unsafe` |
| `blood/src/image` | Decodificadores y codificador PNG, JPEG, GIF y WebP deterministas. | cero `unsafe` |
| `blood/src/fonts` | Shaping de texto, fuentes del sistema y WOFF2. | cero `unsafe` |
| `blood/src/svg` | Parser XML de SVG y rasterizador vectorial analítico scanline. | cero `unsafe` |
| `blood/src/net` | URL WHATWG, HTTP/1.1, HTTP/2 multiplexado y TLS puro. | cero `unsafe` |
| `blood/src/js` | Motor ECMAScript nativo, bindings DOM y Web Workers. | cero `unsafe` |
| `blood/src/main.blood` | Orquestador del pipeline completo de renderizado. | cero `unsafe` |
| `blood/src/browser` | Aplicación de escritorio con pestañas, address bar y hotkeys. | cero `unsafe` |
| `blood/src/sandbox` | Aislamiento del renderer (Landlock), hoja del DAG. | cero `unsafe` |
| `blood/lanes/bench-port` | Benchmarks reproducibles del pipeline. | cero `unsafe` |
| `blood/lanes/harness-port` | Runner de conformidad frente a WPT. | cero `unsafe` |

</details>

## Qué hay dentro

<details>
<summary><strong>HTML, CSS, red, JavaScript, render y shell</strong></summary>

- **HTML5 100 %**: tokenizador (7.050/7.050), árbol DOM (3.904/3.904) y serializador (230/230) verificados contra `html5lib-tests`.
- **CSS**: CSS Syntax WPT (30/30), Selectors L4 con Bloom pruning, Cascade Layers (`@layer`) y Container Queries (`@container`).
- **Red**: HTTP/1.1 y HTTP/2 sobre TLS 1.3 (`pkg/http` sobre `pkg/tls`), redirecciones acotadas y detección de charset. TLS es pre-alpha y sin auditar.
- **JavaScript**: motor ECMAScript nativo, bindings de DOM, eventos, temporizadores y Web Workers cooperativos.
- **Render**: arena DOM con `NodeId` generacional, rasterizado CPU con AA, codificador PNG propio, pipeline determinista y bajo consumo.
- **Shell**: ventana nativa X11/Wayland (`pkg/ui` sobre wgpu-native), barra de direcciones, navegación por URL, historial y la página pintada; modo screenshot headless con `cruor page.html out.png`.

</details>

## Documentación

**Empezar**
- [`docs/GETTING-STARTED.md`](docs/GETTING-STARTED.md) — instalación, compilación y primeros pasos.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — arquitectura, modelo de memoria del DOM y política de dependencias.
- [`docs/SHOWCASE.md`](docs/SHOWCASE.md) — galería de capturas y fixtures visuales.

**Estado y rendimiento**
- [`PROGRESS.md`](PROGRESS.md) — estado vivo, hitos y evidencia.
- [`docs/AGENT-INDEX.md`](docs/AGENT-INDEX.md) — índice operativo M0–M12 y planes.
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
- [`docs/AGENT-INDEX.md`](docs/AGENT-INDEX.md) — hitos, planes y orden de lectura.

Para elegir trabajo: `python3 tools/wp_plan.py --board --profile light` (o `heavy`). Si la cola está vacía, `python3 tools/wp_generate.py --all` la rellena desde los artefactos. Los agentes preparan PRs, nunca fusionan.

## Seguridad

Para reportar vulnerabilidades, **no abras un issue público**. Usa un aviso de seguridad privado en GitHub o consulta [`SECURITY.md`](SECURITY.md):

- [Abrir aviso privado](https://github.com/juanpimg/Cruor/security/advisories/new)
- Política, severidad (CVSS 3.1) y plazos de divulgación en [`SECURITY.md`](SECURITY.md).

## Licencia

Cruor se distribuye bajo doble licencia, a tu elección:

- **MIT** — [`LICENSE-MIT`](LICENSE-MIT)
- **Apache 2.0** — [`LICENSE-APACHE`](LICENSE-APACHE)

*(La fuente DejaVu Sans incluida en los recursos de pruebas conserva su propia licencia en `blood/src/fonts/tests/fixtures/LICENSE-DejaVu.txt`).*
