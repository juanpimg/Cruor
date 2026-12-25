# Servo Pattern Transfer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Transferir a Cruor, módulo por módulo, los patrones de diseño de Servo que aceleran el desarrollo, produciendo **solo código** (sin compilar, sin commitear) mediante subagentes con conjuntos de archivos disjuntos.

**Architecture:** Cada work package posee un conjunto exclusivo de archivos y entrega código + tests escritos. El orquestador revisa estáticamente; la verificación con `cargo` queda diferida a un frente posterior. Los patrones se adaptan, no se copian: se respetan el DAG, el veto de dependencias y el límite de 500 líneas.

**Tech Stack:** Rust Edición 2024, `std` puro donde sea posible, crates existentes de Cruor; documentación de diseño de Servo como material de referencia.

**Spec:** `docs/superpowers/specs/2026-11-24-cruor-ambition-design.md` §2 (barra de producción). Referencias Servo: `https://book.servo.org/design-documentation/{script,microtasks,style,layout,compositor,accessibility,webxr,webgpu,servodriver}.html` y `https://servo.org/blog/2026/12/11/servo-0.9.0-release/`.

## Global Constraints

Copiadas literalmente de `AGENTS.md` (se aplican a todas las tareas):

- `#![forbid(unsafe_code)]` en los 18 crates de biblioteca (20 en el workspace; `cruor-bench` es binario). Cero `unsafe`.
- Cero `Rc<`, `Rc<RefCell<`, `Weak<` en código nuevo. Usar `NodeId` + arena, `Arc<T>` solo para payload inmutable `Send + Sync`, o `mpsc` para mutación.
- Cero lifetimes propios ('a) en tipos públicos que crucen crates.
- Archivo `.rs` nuevo: **≤ 400 líneas** (objetivo) / **500 líneas** (tope duro). Modificar un archivo > 500 requiere dividir primero la sección tocada.
- Cero dependencias que implementen parseo HTML/CSS, layout o pintado.
- TDD: escribir un test mínimo de comportamiento observable antes del código. **El usuario ha prohibido compilar**: los tests se escriben pero no se ejecutan; se marcan como pendientes de verificación.
- **No ejecutar `cargo` / `git commit` / `git push` desde los subagentes.** Solo editar archivos.
- Worktree: `/home/jp/opencode-worktrees/no-boa-media`, rama `roadmap/no-boa`, HEAD `2254c3f2` sincronizado con `origin/main`.
- No editar artefactos generados: `PROGRESS.md`, `docs/status/*`, `docs/work-packages/BOARD.md`.
- Antes de tocar Rust, invocar la skill `rust-skills` (AGENTS.md §9) y aplicar sus reglas.
- Citar la norma o patrón en comentarios cuando aporte contexto (p. ej. `// WHATWG HTML §4.11.3`, `// Servo Book: MicrotaskQueue`).

## Review Focus

1. **Ids nativos duplicados o sin ruta host** → cada新增 id debe aparecer en el registro y en la tabla de despacho; test estático en Task 1.
2. **Checkpoint de microtareas que olvida una cola** (regresión real ya sufrida con `879c3eb4`) → test que enumera todas las fuentes en Task 2.
3. **Feature parcial filtrándose al gate por defecto** → pref experimental con tabla pública; test en Task 3.
4. **Árbol de accesibilidad desincronizado del DOM** → `TreeUpdate` incremental; test en Task 6.
5. **Orden de pintado / fragmentos posicionados** → fragment tree con placeholders; test en Task 5.

---

## File ownership (wave 1)

| Task | Archivos que posee (exclusivos) |
|---|---|
| 1 | `crates/js/src/vm/native_ids.rs` (nuevo), `crates/js/src/vm/mod.rs`, `tools/check_native_ids.py`, `crates/js/tests/native_ids_tests.rs` |
| 2 | `crates/js/src/vm/exec.rs`, `crates/js/src/vm/exec_async.rs`, `crates/js/src/vm/dom_runtime.rs`, `crates/js/tests/checkpoint_tests.rs` |
| 3 | `crates/js/src/prefs.rs` (nuevo), `crates/js/src/lib.rs`, `crates/browser/src/cli/args.rs`, `crates/render/src/pipeline/options.rs`, `crates/js/tests/prefs_tests.rs` |
| 4 | `crates/js/src/vm/dom_style.rs`, `crates/css/src/properties.rs`, `tools/gen_css_properties.py`, `crates/js/tests/style_property_tests.rs` |
| 5 | `crates/layout/src/**`, `crates/layout/tests/**` |
| 6 | `crates/browser/src/a11y/**`, `crates/cruor-rune/src/**`, `crates/browser/tests/**` |

---

### Task 1: Registro central de ids nativos + auditoría estática

**Files:**
- Create: `crates/js/src/vm/native_ids.rs`, `tools/check_native_ids.py`, `crates/js/tests/native_ids_tests.rs`
- Modify: `crates/js/src/vm/mod.rs`

**Interfaces:**
- Produces: `pub(super) const NATIVE_IDS: NativeIdRegistry` y `pub(super) fn route_owner(id: u16) -> Option<&'static str>`; `check_native_ids.py` imprime duplicados, huecos y rutas host ausentes y sale 1 si los hay.
- Consumes: tablas de despacho ya existentes en `exec_builtins.rs` y `dom_vm_host.rs` (solo lectura).

- [ ] **Step 1: Write the failing test** — `native_ids_tests.rs` declara que `route_owner(470)`, `route_owner(1081)` y `route_owner(1116)` son `Some(...)`, que no hay dos ids con el mismo dueño y que todo id en `NATIVE_IDS` aparece en algún `match` de `dom_vm_host.rs`.
- [ ] **Step 2: No ejecutar el test** — dejar constancia `// PENDING_VERIFY: cargo test -p cruor-js --test native_ids_tests`.
- [ ] **Step 3: Implementar el registro** con un `const` array de `(u16, &'static str, &'static str)` y búsqueda lineal; sin `unsafe`, sin `Rc`, ≤400 líneas.
- [ ] **Step 4: Implementar `tools/check_native_ids.py`** con `stdlib` (regex sobre archivos `.rs`), sin tocar artefactos generados.
- [ ] **Step 5: Static review** — el orquestador revisa que el registro cubre los ids 350..=1157 y que el script no depende de Python externo.

### Task 2: Checkpoint de microtareas con registro de fuentes

**Files:**
- Modify: `crates/js/src/vm/exec.rs`, `crates/js/src/vm/exec_async.rs`, `crates/js/src/vm/dom_runtime.rs`
- Create: `crates/js/tests/checkpoint_tests.rs`

**Interfaces:**
- Produces: `Vm::checkpoint_sources() -> &'static [CheckpointSource]` (enum de fuentes) y `Vm::run_microtasks_with_checkpoint()` con guard de reentrancia; `DomRuntime::run_microtasks()` consulta la misma lista.
- Consumes: `Vm.pending_callbacks`, `Vm.microtasks`, `NativeHostState` colas ya existentes.

- [ ] **Step 1: Write the failing test** — `checkpoint_tests.rs` comprueba que `checkpoint_sources()` incluye `VmMicrotasks`, `HostCallbacks`, `PendingFetch`, `PendingXhr`, `XrFrames`, `MutationObserver`, `CustomReactions`, `Intersection`, `Dialog`, `Media`, y que el fast-path no puede construirse sin pasar por la lista.
- [ ] **Step 2: No ejecutar el test** — `// PENDING_VERIFY: cargo test -p cruor-js --test checkpoint_tests`.
- [ ] **Step 3: Implementar el enum y el guard** documentando el patrón `MicroTaskQueue` de Servo (cola por event-loop + bandera anti-reentrancia).
- [ ] **Step 4: Reescribir el fast-path** de `DomRuntime::run_microtasks` para derivar su condition de `checkpoint_sources()`; ninguna cola queda fuera.
- [ ] **Step 5: Static review** — comprobar que no hay `return` anticipado que omita una fuente.

### Task 3: Prefs runtime + bandera experimental

**Files:**
- Create: `crates/js/src/prefs.rs`
- Modify: `crates/js/src/lib.rs`, `crates/browser/src/cli/args.rs`, `crates/render/src/pipeline/options.rs`

**Interfaces:**
- Produces: `pub struct Prefs` con `get(&self, key: &str) -> bool`, `set(&mut self, key: &str, value: bool)`, `pub const EXPERIMENTAL_FEATURES: &[(&str, &str)]` (feature, tracking issue); `RenderOptions` carries `prefs: Prefs`.
- Consumes: `RenderOptions` existente y CLI de `cruor-native`.

- [ ] **Step 1: Write the failing test** en `crates/js/tests/prefs_tests.rs`: `Prefs::default()` tiene todas las features experimentales en `false`; `--enable-experimental-web-platform-features` las activa; `get` sobre clave desconocida devuelve `false`.
- [ ] **Step 2: No ejecutar el test** — `// PENDING_VERIFY: cargo test -p cruor-js --test prefs_tests`.
- [ ] **Step 3: Implementar `Prefs`** con `HashMap<String,bool>` + tabla const, documentando el patrón `config` de Servo (`opts` inmutables vs `prefs` runtime).
- [ ] **Step 4: Cablear flag en CLI y `RenderOptions`** sin cambiar el valor por defecto de ningún gate.
- [ ] **Step 5: Static review** — el orquestador verifica que el flag no altera la barra §2 ni los números publicados.

### Task 4: Metadatos de propiedades CSS desde una sola tabla

**Files:**
- Modify: `crates/js/src/vm/dom_style.rs`, `crates/css/src/properties.rs`
- Create: `tools/gen_css_properties.py`, `crates/js/tests/style_property_tests.rs`

**Interfaces:**
- Produces: `STYLE_PROPERTIES` generado con `(js_name, dashed_name)` y `style_property_for(name: &str) -> Option<&'static str>`; el generador emite código Rust deterministic.
- Consumes: tabla actual `STYLE_PROPS` (ids 800/1000) y el parser CSS existente.

- [ ] **Step 1: Write the failing test** — `style_property_tests.rs` exige que `webkitMaskImage -> -webkit-mask-image`, `cssFloat -> float`, `borderTopLeftRadius -> border-top-left-radius`, y que nombres ya dashed pasan intactos.
- [ ] **Step 2: No ejecutar el test** — `// PENDING_VERIFY: cargo test -p cruor-js --test style_property_tests`.
- [ ] **Step 3: Implementar el generador** con Python stdlib leyendo una tabla canónica y escribiendo código Rust; sin ejecutarlo (se entrega el script y el archivo generado como código).
- [ ] **Step 4: Refactorizar `dom_style.rs`** para usar la tabla generada en vez de la lista manual, preservando los ids 800/1000.
- [ ] **Step 5: Static review** — comprobar que no se añade dependencia externa y que el archivo sigue ≤500 líneas.

### Task 5: Fragment tree con placeholders de posicionamiento absoluto

**Files:**
- Modify/Create: `crates/layout/src/**` (nuevo `fragment.rs` y su declaración en `crates/layout/src/lib.rs`), `crates/layout/tests/fragment_tests.rs`

**Interfaces:**
- Produces: `pub(crate) struct FragmentTree { nodes: Vec<Fragment> }` con `Fragment::split(...)` y `Fragment::AbsposPlaceholder`; el productor de display list consume el árbol.
- Consumes: `box_tree` y `display` existentes (solo lectura desde layout).

- [ ] **Step 1: Write the failing test** — `fragment_tests.rs` comprueba que un elemento partido por salto de línea produce dos fragmentos y que un hijo `position:absolute` deja un placeholder en su posición original para conservar el orden de pintado.
- [ ] **Step 2: No ejecutar el test** — `// PENDING_VERIFY: cargo test -p cruor-layout --test fragment_tests`.
- [ ] **Step 3: Implementar el fragment tree** siguiendo el patrón Layout 2020 de Servo (box tree → fragment tree → display list), con el mismo código para ruta paralela y serie.
- [ ] **Step 4: Conectar el productor de display list** al fragment tree sin cambiar la API pública de `cruor-display`.
- [ ] **Step 5: Static review** — comprobar que no se rompe el DAG `layout → display` (prohibido: layout no debe importar display).

### Task 6: AccessKit TreeUpdate incremental

**Files:**
- Modify: `crates/browser/src/a11y/nodes.rs`, `crates/browser/src/a11y/snapshot.rs`
- Create/Modify: `crates/browser/src/a11y/update.rs` (y su declaración en el módulo, propiedad de esta tarea), `crates/cruor-rune/src/a11y.rs` si aplica, `crates/browser/tests/a11y_update_tests.rs`

**Interfaces:**
- Produces: `A11yUpdate { tree_id, focused, nodes: Vec<(NodeId, A11yNode)> }` y `fn diff(old: &AccessibilityTree, new: &AccessibilityTree) -> A11yUpdate`.
- Consumes: `A11yNode`, `AccessibilityTree`, `window.__cruorAccessibilityTree()` ya existentes y `docs/ACCESSIBILITY-STRATEGY.md`.

- [ ] **Step 1: Write the failing test** — `a11y_update_tests.rs` comprueba que un cambio de nombre en un nodo genera un `TreeUpdate` con **solo ese nodo**, y que añadir un hijo incluye el nodo completo.
- [ ] **Step 2: No ejecutar el test** — `// PENDING_VERIFY: cargo test -p cruor-browser --test a11y_update_tests`.
- [ ] **Step 3: Implementar `diff`** siguiendo el patrón AccessKit (`TreeUpdate` incremental con caché central), feature-gateado, sin backend OS todavía.
- [ ] **Step 4: Documentar en `docs/ACCESSIBILITY-STRATEGY.md`** el siguiente paso (backend en `cruor-rune`).
- [ ] **Step 5: Static review** — comprobar que no se añade `unsafe`, `Rc` ni dependencia no autorizada.

---

## Wave 2 (después de revisar wave 1)

- Task 7: `servodriver`-style WPT sobre WebDriver BiDi en `crates/test_harness/src/wpt/**`.
- Task 8: WebGPU DOM↔device split y WebXR discovery objects en los archivos `dom_webgpu*`/`dom_xr.rs`.
- Task 9: `cruor-metrics` (crate hoja) + p95/RSS, requiere PR de arquitectura para el DAG.

## Handoff

El usuario ya fijó el método de ejecución: **subagentes**, sin compilación, con el orquestador únicamente revisando. No se solicita confirmación adicional; se delega wave 1 tras guardar este plan.
