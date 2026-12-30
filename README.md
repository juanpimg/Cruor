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

> **Pre-Alpha `v0.1.0`.** No lo uses como navegador seguro: TLS sin auditar y sandbox solo en Linux.

Cruor implementa desde cero el pipeline HTML → CSS → layout → paint → raster, más red,
JavaScript y shell de escritorio, todo en `blood/src`. Paridad frente a Chrome medida el
2026-12-24 sobre 8 fixtures y 3 páginas guardadas (no re-medida): 93.57 y 83.32
([`H5-PARITY.md`](docs/blood-port/H5-PARITY.md)). Compatibilidad en sitios reales:
[`SITE-COMPAT.md`](docs/blood-port/SITE-COMPAT.md). Límites: [`SUPPORT.md`](docs/SUPPORT.md).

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

## Repositorio

| Ruta | Contenido |
|---|---|
| `blood/` | motor y UI (`src/`, `third_party/`, `fixtures/`, `tools/`) |
| `docs/` | documentación vigente ([índice](docs/README.md)); `docs/archive/` es histórico |
| `tests/` | corpus y fixtures |
| `tools/` | gates sin compilación, paridad e instalación |
| `packaging/` | AUR, Flatpak, Linux |

## Instalar en Linux

Solo x86_64. `tools/install.sh ruta/al/cruor` instala en `~/.local`; ver
[`packaging/README.md`](packaging/README.md). Cómo contribuir: [`CONTRIBUTING.md`](CONTRIBUTING.md).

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
