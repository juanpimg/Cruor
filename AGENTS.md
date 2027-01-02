# AGENTS.md — Reglas de arquitectura de Cruor

Eres un agente que trabaja en un motor web 100 % Blood, desde cero, con
vocación de ser embebible. **Este archivo es la ÚNICA fuente de reglas para
agentes**: si otra guía lo contradice, manda este archivo. Reglas obligatorias.
Si no puedes cumplirlas, para y pregunta. Mantén este archivo por debajo de 200 líneas.

## 0. Estrategia vigente

El motor es **100 % Blood**; el árbol Rust se retiró del repositorio (queda en el
historial de git). Hoja de ruta viva: [`docs/ROADMAP.md`](docs/ROADMAP.md).
Arquitectura: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
Soporte honesto: [`docs/SUPPORT.md`](docs/SUPPORT.md).

- Los números publicados sobre Blood son **medidos**, nunca planeados:
  - Paridad visual H5 ([`docs/blood-port/H5-PARITY.md`](docs/blood-port/H5-PARITY.md)):
    **94.34 fixtures / 87.41 sitios reales / 85.45 en 20 sitios held-out** (2026-12-30).
  - Compatibilidad real ([`docs/blood-port/SITE-COMPAT.md`](docs/blood-port/SITE-COMPAT.md)):
    30 sitios públicos medidos frente a Chrome.
  - Caché/cookies/frames ([`docs/blood-port/H6-CACHE-COOKIES-FRAMES.md`](docs/blood-port/H6-CACHE-COOKIES-FRAMES.md)).
- Todo `docs/archive/` es histórico: ninguna cifra, plan ni regla suya está
  vigente. Índice de lo vigente: [`docs/README.md`](docs/README.md).
- **Si un doc y el código discrepian, el código + sus tests son la verdad**
  (salvo decisión explícita del dueño) y se actualiza el doc en el mismo cambio.

## 1. Orientación antes de tocar nada
1. Lee la sección 0, `README.md`, `docs/ARCHITECTURE.md` y este archivo.
2. `git status --short`; NO pises cambios ajenos sin commitear.
3. Verifica el código y sus tests (`blood/src/` y `blood1 test`), no solo docs.
4. No edites `docs/archive/`.

## 2. Vetos absolutos (Blood)
- **Cero `unsafe`**: Blood no expone `unsafe` en el motor; la única FFI de bajo
  nivel es el wrapper de clang y `libwgpu_native` para la ventana, aislados en
  `blood/third_party/ui/package.blood` y la lista explícita en `blood/package.blood`.
- **Propiedad y ownership en Blood**: cero `Rc`/`RefCell`/`Weak`. Usa la arena
  contigua `Vec<Node>` con `NodeId` (índice + generación) y punteros intrusivos;
  el estado fluye por parámetros `mut`/`move`. **Sin estado global mutable.**
- **Cero dependencias que implementen parseo HTML/CSS, layout o pintado**: solo
  dependencias de bajo nivel (`pkg/http`, `pkg/ui`, `wgpu-native`).
- **Sandbox del renderer**: Landlock (ABI V11) está **enforced** en el renderer
  headless (`third_party/ui/linux/sandbox_linux.c`) y el shell `--ui` aísla cada
  documento en un hijo sandbox por defecto (`--no-isolation` usa un solo proceso
  sin Landlock con aviso explícito). No se anuncia aislamiento donde no existe.
- **Cero dependencias circulares** entre capas del DAG. Un edge nuevo requiere
  PR de arquitectura + actualización de `docs/architecture-deps.toml` y §3.

## 3. DAG: quién puede importar a quién
Fuente única legible por máquina: [`docs/architecture-deps.toml`](docs/architecture-deps.toml).

    core → html, css, net, js, image, fonts
    css + fonts → layout → paint → raster → render → webview → browser
    browser → core, js, sandbox (hoja), ui, webview
    image + fonts → svg → render; core → svg
    display (core + css + fonts + image) es el contrato de paint y raster.
    ui (core + css + display + fonts + layout + paint) es el shell UI.
    worker (core + js + render + sandbox + ui) es la capa IPC/renderer.

Prohibiciones clave:
- `net` NUNCA importa `js`.
- `js` NUNCA importa `net`, `layout`, `paint` ni `render`.
- `layout` NUNCA importa `paint`, `display` ni `render`.
- `paint` NUNCA importa `render`, `webview` ni UI; `raster` NUNCA importa `layout`.
- `webview` NUNCA importa UI; `ui` NUNCA importa `render`, `webview`, `js`, `net` ni `browser`.

## 4. Tamaño y forma de archivos
- `blood/src/` está organizado en **15 carpetas por capa** (`agent`, `browser`,
  `core`, `css`, `fonts`, `html`, `image`, `isolation`, `js`, `layout`, `net`,
  `paint`, `raster`, `svg`, `ui`). Las carpetas no sustituyen al DAG declarado
  en `docs/architecture-deps.toml`.
- Archivo `.blood` nuevo o modificado: **≤ 400 líneas** (objetivo) / **500 líneas** (tope duro).
- Si necesitas editar un archivo cerca de 500 líneas, divide primero la sección
  que tocas en un submódulo.
- Carpeta de capa sin contar tests: objetivo ≤ 15.000 líneas.
- Un módulo público expone uno o pocos tipos relacionados; contratos owned y `Copy`
  cuando sea posible.

## 5. TDD — ley de hierro
1. Test mínimo que compruebe comportamiento observable (no un mock).
2. `cd blood && tools/blood1 test -k "<nombre>"` y confirmar que FALLA por la razón esperada.
3. Implementar el arreglo más pequeño; refactorizar solo en verde.
4. Citar la norma: `// WHATWG HTML §13.2.6.4.7` / `// RFC 6455 §5.2`.
5. Cambios visuales: golden PNG byte-idéntico salvo decisión explícita con md5
   antiguo y nuevo en el commit.
6. **Atajos conocidos (`// shortcut:`)**: todo límite deliberado lleva
   `// shortcut: <límite>, <cuándo subir>` con un test que fija el límite observable.

## 6. Verificación antes de reportar éxito (pega la salida)
    cd blood
    tools/blood1 check
    tools/blood1 test
    tools/blood1 build -o out
    tools/check_sizes.sh ../blood/src
    python3 ../tools/check_docs_links.py
    python3 ../tools/check_no_compile_gates.py
Cero advertencias. Reporta cada comando con su código de salida. Nunca digas
"verde" sin salida pegada. Los scripts Python de la raíz se invocan con
`../tools/...` desde `cd blood`.

## 7. Dependencias, métricas y entrega
- Diseño de specs vivas (WHATWG/W3C/RFC); prohibido inventar algoritmos.
- Nueva dependencia externa: solo transporte/cripto/ventana/tipografía de bajo
  nivel, previa lectura de `docs/ARCHITECTURE.md` y aprobación.
- Commits atómicos, Conventional Commits en inglés, DCO (`git commit -s`).
- Entrega: (a) qué cambió y por qué, (b) comandos + códigos de salida,
  (c) salida del gate, (d) limitaciones conocidas por nombre.

## 8. Auditoría arquitectónica (Blood)
- Antes de reportar verde, ejecuta `python3 ../tools/check_arch.py`,
  `tools/check_sizes.sh ../blood/src` y `python3 ../tools/check_no_compile_gates.py`
  (desde `cd blood`). Cero hallazgos nuevos.
- `docs/architecture-baseline.toml` está en **0 violaciones congeladas** y debe
  permanecer vacío (`[edges]` sin entradas).
- Corrige hallazgos desde principios (módulos profundos, utilidades en `core`,
  interfaces estrechas), no escondiéndolos en baseline.
- `deslop-please` (Rust/SCIP) se retiró con el árbol Rust; histórico en
  [`docs/DESLOP-AUDIT.md`](docs/DESLOP-AUDIT.md).

## 9. Recursos de Blood
- Guía integrada: `blood guide` / `blood guide std` / `blood guide ffi` / `blood guide ui`.
- Referencia: `blood map --sig '<patrón>'` y `blood show <símbolo>`.

## 10. Build local
- **Una compilación a la vez**: `blood/tools/blood1` (fija `BLOOD_JOBS=1` y
  limita cada build a 5 GB en su propio cgroup). No lances dos builds en paralelo.
- **Pin de toolchain**: si el `blood` del sistema es más nuevo que el pin de
  `blood/workspace.blood` (`0.0.23`), pasa `BLOOD_TOOLCHAIN=0.0.23`.
- **UI de escritorio / linkado con `libwgpu_native`**: usa
  `BLOOD_CC="$(pwd)/../packaging/linux/blood-cc-wrap.sh"` (y `CRUOR_CLANG=clang`
  si el sistema no tiene `clang-19`).
- **Almacenes bajo `/home`** (`~/.cache/blood`), nunca en `/tmp`.
