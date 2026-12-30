# Navegador 100 % funcional - Plan practico

> **Aviso (2026-12): documento histórico de la etapa Rust.** Cruor es hoy 100 %
> Blood (`blood/src`); el árbol Rust está retirado. Este plan se conserva como
> registro de la estrategia de producción de aquella etapa. Los comandos `cargo`
> y las rutas `crates/*` que aparecen abajo ya no existen; la hoja de ruta
> vigente es [`docs/blood-port/BROWSER-ROADMAP.md`](../../../../blood-port/BROWSER-ROADMAP.md).


> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Llevar Megi de "pinta paginas" a navegador plenamente usable priorizando sitios reales, sin perseguir pedanteria de especificacion cuando una web se ve y funciona bien.

**Architecture:** El trabajo se organiza por impacto en el usuario y no por capitulo de spec: (A) corpus de sitios reales, (B) huecos de JS/DOM que rompen scripts, (C) desarchivar suites, (D) interactividad de navegador, (E) estabilidad/seguridad, (F) rendimiento, (G) distribucion. Cada tarea mide algo publicable (sitios PASS, suites verdes, bytes, ms, MB) y no se cierra sin salida pegada.

**Tech Stack:** Rust Edicion 2024, motor JS propio (`crates/js`), raster propio, shell `megi-rune`; herramientas de medida existentes (`tools/real_site_check.py`, `tools/production_gate.py`, `megi-test-harness`, `cargo nextest`).

**Spec:** `docs/superpowers/specs/2026-11-24-megi-ambition-design.md` seccion 2 (barra de produccion) y `tests/fixtures/real-sites/` (corpus).

## Punto de partida medido (2026-12-22, commit 0d464582)

- Corpus real: **122 sitios declarados, 51 PASS** (`docs/status/real-sites.json`).
- Barra de produccion `--strict`: **8/10**; faltan `real_sites_100` y `sandbox_3os_enforced`.
- Suites archivadas tras `boa-tests`: **62 archivos** de test.
- Gate de conformidad: PASS (WPT 596/596, Test262 224/227, allowlist 0); workspace `cargo test`: verde.
- Cola de work packages WP-SITE: **75** en `docs/work-packages/BOARD.md`.

## Global Constraints

- Politica practica: si una web se ve y funciona bien, se acepta; no se anade complejidad solo por pureza de spec (decision vigente del dueno).
- No negociables (AGENTS.md): cero `unsafe`, cero `Rc`, sin dependencias externas de parseo HTML/CSS/layout/paint, DAG de crates intacto, .rs <= 500 lineas.
- Cada numero publicado es **conseguido y verificable** (comando + salida en el commit).
- Un cambio de pixeles en goldens solo se restampa con md5 antiguo->nuevo y diff de pixeles (bbox y %), nunca "a ciegas".
- Nunca se baja la barra: `production_gate.py --strict` manda.

## Review Focus

1. **Pagina en blanco por script que falla a medias** -> el motor debe capturar, reportar y seguir pintando, no abortar la pagina entera.
2. **Layout que revienta con CSS real** (grid/flex anidados, floats, tablas) -> caja visible y texto legible antes que exactitud matematica.
3. **Colgado por bucle infinito de la pagina** -> presupuesto por script y watchdog que cancele la generacion.
4. **Memoria creciente con muchas imagenes/pestanas** -> RSS <= 100 MB en el corpus.
5. **Fuente ausente o glifo raro** -> fallback visible, nunca cajas vacias ni texto invisible.

---

## Fase A - Sitios reales primero (acerca la barra `real_sites_100`)

### Task A1: Triage automatico del corpus (empezar aqui)

**Files:**
- Modify: `tools/real_site_check.py` (modo `--triage`: clasifica cada sitio)
- Create: `docs/status/real-sites-triage.md` (generado)
- Test: `tools/test_real_site_check.py`

**Interfaces:**
- Produces: por sitio `{result: PASS|VISUAL|SCRIPT_ERROR|TIMEOUT|NETWORK, console_errors: N, top_error: String, missing_resources: N}` y un resumen por causa que ordena la cola.
- Consumes: `tests/fixtures/real-sites/` snapshots y el render existente.

- [ ] **Step 1: Write the failing test** - `test_real_site_check.py`: un snapshot con un script invalido se clasifica `SCRIPT_ERROR` con su mensaje, y uno correcto `PASS`.
- [ ] **Step 2: Run it** (`python3 -m unittest tools.test_real_site_check`) y confirmar el rojo.
- [ ] **Step 3: Implementar `--triage`** agrupando por causa (mismo error de JS en varios sitios = un solo arreglo).
- [ ] **Step 4: Ejecutar sobre los 122**: `python3 tools/real_site_check.py --release --triage` y publicar el top de causas.
- [ ] **Step 5: Commit** con la salida pegada (`51/122 PASS`, causas top).

### Task A2: Arreglar las causas compartidas del top-10

**Files:** los modulos del motor que el triage senale (se decide por evidencia), tests en `crates/js/tests/` o `crates/render/tests/`.

**Interfaces:**
- Consumes: `docs/status/real-sites-triage.md` de A1.
- Produces: sitios que pasan de fallo a PASS; el triage se re-ejecuta tras cada lote.

- [ ] **Step 1:** tomar las 10 causas con mas sitios afectados.
- [ ] **Step 2:** por causa: test minimo que reproduce (fixture del sitio), arreglo, `cargo test` del crate afectado, re-render del sitio.
- [ ] **Step 3:** re-ejecutar triage y anotar el delta de PASS.
- [ ] **Step 4: Commit por causa** (uno por arreglo raiz, no por sitio).

### Task A3: Cerrar los WP-SITE de la cola por lotes de 10

- [ ] Tomar 10 WP del BOARD, renderizar, arreglar, marcar `done` con evidencia; repetir hasta que `real_sites_100` pase.

## Fase B - JavaScript que las webs usan de verdad

### Task B1: Top errores de JS en el corpus

- [ ] Del triage, listar los `top_error` unicos (p. ej. `X is not a function`, destructuring anidado, `String.replace` con funcion...).
- [ ] Por cada uno: test en `crates/js/tests/js_tests.rs`, arreglo en el modulo del VM correspondiente, cap <=500 lineas (si se pasa, extraer a modulo hermano como `exec_string_replace.rs`).
- [ ] Criterio de cierre: ningun sitio del corpus falla con `ReferenceError`/`TypeError` de builtin propio.

## Fase C - Desarchivar las 62 suites

- [ ] `cargo nextest run -p megi-js --features js,boa-tests` -> inventario actual (medido antes: ~658/921 pasan).
- [ ] Por cluster (workers, dom_edges, gap_apis, parent_node, document_fonts, wpt_conformance, timers, WebGL...): arreglar, quitar `boa-tests` del `cfg`, commit por cluster.
- [ ] Cierre: `grep -l boa-tests crates/js/tests/*.rs` vacio (o cada uno con issue justificada).

## Fase D - Interactividad de navegador usable

- [ ] Formularios completos (submit real, file inputs, selects, validacion minima).
- [ ] Sesion e historial persistentes; restaurar pestanas tras reinicio.
- [ ] Descargas, portapapeles, impresion y guardar pagina.
- [ ] A11y: publicar el arbol AccessKit desde `megi-rune` (ya hay `TreeUpdate` incremental).
- [ ] DevTools minimas sobre WebDriver BiDi (ya hay servidor).

## Fase E - Estabilidad y seguridad

- [ ] `sandbox_3os_enforced`: Landlock en Linux ya esta; anadir backends macOS/Windows o declarar degradacion medida y documentada (la barra exige enforced en los tres).
- [ ] Campana de fuzz continuada (ya hay `fuzz-nightly`) sin crashes de 1 M ejecuciones por target.
- [ ] Watchdog de generacion de render colgada (cancelable) con test de timeout.
- [ ] Auditoria externa publicada.

## Fase F - Rendimiento y tamano

- [ ] p95 de render frio <=250 ms en el corpus (medir con el CLI `--json` que ya reporta tiempos).
- [ ] RSS <=100 MB (el harness ya emite el warning de presupuesto; usarlo como test).
- [ ] Binario <=40 MB o justificacion publicada (mold + perfil release ya configurados).

## Fase G - Distribucion

- [ ] Flatpak, .deb, .rpm, AppImage (Linux) con CI que los genere.
- [ ] DMG notarizado (macOS) e instalador firmado (Windows).
- [ ] Canales stable/beta/continuous con verificacion criptografica (ya hay release verificada).

---

## Como se ejecuta (rapido y practico)

1. **Ahora:** Task A1 (triage) sola, para saber donde duele de verdad.
2. **Despues:** A2 en paralelo por causas independientes (un subagente por causa, con archivos disjuntos), y B1 en paralelo por error de JS.
3. C y D cuando A deje de rendir; E/F/G al final de cada hito.
4. Cada lote: gate completo antes de pushear a `main`.

Evitar: reescribir el parser por pureza de spec, optimizar sin perfil, restampar goldens sin diff de pixeles.

## Estado 2026-12-22

- **A1 hecho**: `--triage` en `tools/real_site_check.py` con tests; informe en `docs/status/real-sites-triage.md`.
- **A2 en curso, dos causas raiz cerradas**:
  - El presupuesto JS por pagina se cargaba por *grant* de cada script en vez de por uso real: 41 sitios avisaban "loop-iteration budget exhausted". Corregido (`charged_loops`, `JsRuntime::steps_used`): **58 -> 99 PASS**.
  - Falta `Element.toggleAttribute` (DOM §4.9), que rompia el script de cabecera de nixos.org: implementado con test. **Snapshot: 100/100 PASS**.
- **B1 avanzado, jQuery 3.5.1 compatible (10/10, suite desarchivada)**: tres bugs de nucleo corregidos
  - `fn[key] = v` sobre objetos funcion se descartaba (SetIndex solo manejaba objetos): rompia `jQuery.extend`, que asigna sus estaticos asi.
  - `x["0"]` (claves string que produce `for-in`) no llegaba a los elementos del array en lectura ni escritura.
  - Faltaban APIs de plataforma: `RegExp.prototype.source/flags/global...`, `String.prototype.concat`, `document.implementation.createHTMLDocument/hasFeature`, `Element.firstElementChild` y `Node.compareDocumentPosition`.
- **B1 mas**: `Function.length` (arity) implementado: underscore.js pasa de `RangeError: Invalid array length` a cargar y funcionar. `location` se convierte a su href (arregla `Invalid URL: [object Object]`).
- **Pendiente**: corrida live (la barra `real_sites_100` exige modo live con 0 warnings) relanzada tras los arreglos; `sandbox_3os_enforced` sigue bloqueado por falta de runners macOS/Windows reales.
