# Arquitectura de Cruor

> **Estado**: motor **100 % Blood**. El árbol Rust histórico vive archivado en
> `crates/_retired/` y no se compila ni se distribuye; el registro histórico está en
> [`archive/ARCHITECTURE-RUST.md`](archive/ARCHITECTURE-RUST.md). Este documento describe
> el diseño vigente y el objetivo de empaquetado. Paridad medida:
> [`blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md). Soporte honesto:
> [`SUPPORT.md`](SUPPORT.md).

## 1. Diseño vigente (Blood)

El código vive en un paquete Blood (`blood/package.blood`, entry `cruor.main`) con
módulos por capa en `blood/src`, y los ports completos por crate histórico en
`blood/lanes/*-port`. Las reglas de importación están en [`../AGENTS.md`](../AGENTS.md) §3
y en [`architecture-deps.toml`](architecture-deps.toml).

- **Motor**: HTML (tokenizador + tree builder), CSS (syntax, selectores, cascada,
  valores), layout (block, inline, tablas, flex, grid básico, floats, sticky),
  paint, raster, PNG, decodificadores de imagen, SVG básico, fuentes (atlas).
- **JavaScript**: intérprete ECMAScript con bridge DOM, eventos, timers y módulos.
- **Red**: `pkg/http` (HTTP/1.1, TLS 1.3 de `pkg/tls`) sobre `std.sys`, con caché
  y cookies persistentes en disco.
- **UI**: `pkg/ui` (ventana nativa con wgpu-native) para el shell de Cruor.
- **Verificación**: `tools/blood1 check|test|build`; corpus html5lib/WPT en `tests/`.

### 1.1 DAG

```
core → html, css, net, js, image, fonts
css + fonts → layout → paint → raster → render → webview → browser
browser → sandbox (hoja), ui
image + fonts → svg → render
```

Prohibiciones clave (ver [`../AGENTS.md`](../AGENTS.md) §3):

- `net` nunca importa `js`.
- `js` nunca importa `net`, `layout`, `paint` ni `render`.
- `layout` nunca importa `paint`, `display` ni `render`.
- `paint` nunca importa `render`, `webview` ni UI.
- `ui` nunca importa `render`, `webview`, `js`, `net` ni `browser`.

### 1.2 Contratos entre capas

- Tipos owned y `Copy` cuando sea posible; sin estado global mutable.
- Arena contigua `Vec<Node>` con `NodeId` (índice + generación) e enlaces
  intrusivos; sin `Rc`/`RefCell`/`Weak`.
- Interfaces congeladas en el consumidor; un edge nuevo requiere PR de
  arquitectura + actualización del DAG.

## 2. DAG y paquetes actuales

El workspace es un DAG acíclico de paquetes Blood especializados. El código actual
vive en `blood/src` (un solo paquete) y los ports por capa en `blood/lanes/*-port`.
La migración a paquetes con frontera de capacidades es el objetivo de la ola W12
(ver §4).

Paquetes lógicos actuales (resumen):

| Paquete lógico | Ruta principal | Seguridad |
|---|---|---|
| `blood/src/core` | Arena de nodos DOM con `NodeId` generacional | cero `unsafe` |
| `blood/src/html` | Tokenizador y árbol WHATWG HTML5 | cero `unsafe` |
| `blood/src/css` | Parser CSS, cascada, selectores | cero `unsafe` |
| `blood/src/layout` | BFC, IFC, grid básico, tablas, flex | cero `unsafe` |
| `blood/src/paint` / `raster` | Display list, raster 2D, PNG | cero `unsafe` |
| `blood/src/net` | HTTP/1.1, TLS, caché, cookies | cero `unsafe` |
| `blood/src/js` | Intérprete ECMAScript y bindings DOM | cero `unsafe` |
| `blood/src/browser` / `ui` | Shell `--ui` y vista pintada | cero `unsafe` |
| `blood/src/sandbox` | Landlock + seccomp en renderer headless | FFI aislada |

## 3. Dependencias de bajo nivel

### 3.1 Matriz autorizada (resumen)

Solo se autorizan dependencias de bajo nivel (transporte/cripto/ventana/
tipografía). La matriz completa y las decisiones ADR viven en
[`archive/ARCHITECTURE-RUST.md`](archive/ARCHITECTURE-RUST.md) (registro histórico).

| Subsistema | Dependencias autorizadas | Implementado en Cruor |
|---|---|---|
| Core DOM/HTML/CSS | ninguna (`std`) | arena DOM, tokenizer, parser, selectores |
| Red | `rustls`, `webpki-roots` (TLS); `brotli` (decodificación) | URL, HTTP/1.1, caché, cookies, MIME |
| Ventana/raster 2D | `rune` (shell, excepción temporal) | display list, raster, PNG propio |
| Tipografía | `ttf-parser`/`skrifa`, `rustybuzz`, `ab_glyph`, `woff2-patched` | shaping, fallback, métricas |
| Imagen | `avif-rust` (AVIF) | PNG/GIF/JPEG/WebP propios |
| JavaScript | motor propio | bindings DOM, eventos, timers |
| Aislamiento | `landlock`, `rustix` (Linux) | política por rol, sandbox headless |

Política PNG propia (decisión D3) y fuzzing como tooling separado: ver
[`archive/ARCHITECTURE-RUST.md`](archive/ARCHITECTURE-RUST.md).

## 4. Arquitectura objetivo (olas W12–W13)

Del plan vigente [`blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`](blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md):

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
    paint/     stacking, texto, imágenes, SVG           caps: []
    net/       Handle/Cmd/Event (sin autoridad)         caps: []
    netio/     I/O thread: sockets, TLS, cookies, caché caps: [.Clock,.Fs,.Net,.Process,.Env,.Random,.Scheduler]
    engine/    JS + web + DOM bindings + event loop     caps: []
    extract/   markdown, text, links, metadata, tablas  caps: []
    app/       CLI, servicio HTTP/MCP/CDP, agente, FFI  caps: [...] (único con FFI)
  third_party/ui/linux/sandbox_linux.c   (C mínimo, auditable)
```

Reglas duras (gate `tools/check_caps_boundary.py`, pendiente):

- `pkg/engine` y todo `pkg/*` puro declaran `caps: []` y `allow_ffi` ausente/false.
- Solo `netio` y `app` tienen caps/FFI.
- `pkg/app` declara `ffi: Ffi { symbols: [...] }` explícito, sin `allow_ffi: true`.

## 5. Modelo de seguridad

- **Landlock (ABI V11) enforced en el renderer headless**: deny-by-default salvo
  raíz de recursos y directorio de salida; seccomp-BPF + rlimits en el mismo
  proceso. Vía `blood/third_party/ui/linux/sandbox_linux.c`
  (`ui.Landlock`, `cruor_sandbox.apply_headless_sandbox`).
- **Shell `--ui` de un solo proceso no aplica Landlock**: necesita
  Wayland/GPU/fuentes del sistema. No se anuncia aislamiento donde no existe.
- macOS Seatbelt y Windows Job Object: `Unsupported` hasta M5.
- TLS pre-alpha sin auditar; no tratar Cruor como navegador seguro para
  producción.
- Cadena de suministro FFI: `libwgpu_native.so` opcional verificado por
  `tools/check_native_hashes.py`.

Detalles: [`../SECURITY.md`](../SECURITY.md) y
[`blood-port/REMEDIATION-PLAN.md`](blood-port/REMEDIATION-PLAN.md).

## 6. Comandos y verificación

```bash
cd blood
tools/blood1 check
tools/blood1 test
tools/blood1 build -o out
tools/check_sizes.sh ../blood/src
python3 ../tools/check_docs_links.py
```

Salida esperada: cero advertencias. Reportar cada comando con su código de salida.

## 7. Histórico y soporte

- Registro histórico completo (rondas Rust): [`archive/ARCHITECTURE-RUST.md`](archive/ARCHITECTURE-RUST.md).
- Capacidades soportadas / no soportadas: [`SUPPORT.md`](SUPPORT.md).
- Plan de catching-up: [`blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`](blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md).
- Playbook de ejecución: [`blood-port/PARALLEL-EXECUTION-PLAYBOOK.md`](blood-port/PARALLEL-EXECUTION-PLAYBOOK.md).
