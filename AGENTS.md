# AGENTS.md — Reglas de arquitectura de Cruor

Eres un agente que trabaja en un motor web 100 % Blood, desde cero, con
vocación de ser embebible. **Este archivo es la ÚNICA fuente de reglas para
agentes**: si otra guía lo contradice, manda este archivo. Reglas obligatorias.
Si no puedes cumplirlas, para y pregunta. Mantén este archivo por debajo de 200 líneas.

## 0. Estrategia vigente

El motor es **100 % Blood** (sin Rust activo; el árbol Rust está retirado en
`crates/_retired/`). El plan operativo vigente es
`docs/blood-port/REMEDIATION-PLAN.md`, con la auditoría en
`docs/blood-port/AUDIT-2026-12-24.md`, la paridad medida en
`docs/blood-port/H5-PARITY.md` y el estado de H6 en
`docs/blood-port/H6-CACHE-COOKIES-FRAMES.md`. `README.md` declara **Landlock
enforced en el renderer headless** (#33); el shell `--ui` sigue sin sandbox.
Plan de catching-up: `docs/blood-port/CATCH-UP-BLOOD-BROWSER-PLAN-2026-12-26.md`;
playbook: `docs/blood-port/PARALLEL-EXECUTION-PLAYBOOK.md`; soporte: `docs/SUPPORT.md`.

- **Los documentos de `docs/superpowers/` y `docs/AGENT-INDEX.md` son históricos
  (etapa Rust)**: conservan la barra de producción del spec §2 como referencia,
  pero ninguna cifra suya describe hoy el motor Blood. Los números publicados
  sobre Blood son **medidos** (H5-PARITY.md, H6-CACHE-COOKIES-FRAMES.md), nunca
  planeados: **93.57 fixtures / 83.32 sitios reales**, H5 **CERRADO CON
  RE-ESCOPO** (≥ 93 / ≥ 83) y H6 **CERRADO**.
- Los hitos **M0–M12** son **dependencias lógicas, sin fechas**. Un hito se
  cierra cuando su barra de aceptación está verde; otro puede empezar antes
  solo si no comparte archivos y su barra no depende del anterior.
- El trabajo se organiza en **work packages (WPs)**: esquema en
  `docs/work-packages/SCHEMA.md`, cola en `docs/work-packages/BOARD.md`
  (máx. 10 `in_progress`; se regenera sola; cada WP cerrado mueve una métrica).
- Los planes ejecutables están en `docs/superpowers/plans/`; el master plan
  hace de índice (sección «Mapa de planes»).
- **NINGUNA afirmación de la versión anterior es válida**: Q1–Q4,
  «anti-objetivos», «12 meses», topes como 25.000 subtests. Las carreras antes
  diferidas son hitos con condición de entrada (M5–M12), no renuncias.
- **Si un plan y el código discrepian, los planes/aprobación del dueño mandan
  sobre docs históricos; si el código y un doc histórico discrepian, el código
  manda.** Ante un plan vigente se actualiza el código; ante un doc histórico,
  el código + sus tests son la verdad y se abre issue para el doc.

## 1. Orientación antes de tocar nada
1. Lee la sección 0, `README.md`, `docs/ARCHITECTURE.md` (DAG y §3.1) y este archivo.
2. `git status --short`; NO pises cambios ajenos sin commitear. Trabaja en worktree.
3. Verifica el código y sus tests, no solo la documentación: la auditoría
   `docs/blood-port/AUDIT-2026-12-24.md`, `H5-PARITY.md` y
   `H6-CACHE-COOKIES-FRAMES.md` son resúmenes con evidencia; la verdad es
   `blood/src` y `blood1 test`. Abre issue si los docs están desactualizados.
4. No edites artefactos generados de la etapa Rust (`docs/status/*`,
   `docs/audit/FINDINGS.md`, `docs/work-packages/BOARD.md`).

## 2. Vetos absolutos (Blood)
- **Cero `unsafe`**: Blood no expone `unsafe` en el motor; la única FFI de bajo
  nivel es el wrapper de clang y `libwgpu_native` para la ventana, aislados en
  `blood/third_party/ui/package.blood`. No hay atributos de compilador Rust:
  el motor se verifica con `tools/blood1`.
- **Propiedad y ownership en Blood**: cero `Rc`/`RefCell`/`Weak` (no existen en
  Blood). Usa la arena contigua `Vec<Node>` con `NodeId` (índice + generación) y
  punteros intrusivos; el estado fluye por parámetros `mut`/`move` según el
  contrato de cada función. **Sin estado global mutable ni variables globales
  compartidas.**
- **Cero dependencias que implementen parseo HTML/CSS, layout o pintado**: todo
  se escribe en Blood sobre `std`; solo se permiten dependencias de bajo nivel
  (`pkg/http`, `pkg/ui`, `wgpu-native`), documentadas en `docs/ARCHITECTURE.md`.
- **Sandbox del renderer** (#33): Landlock (ABI V11) está **enforced** en el
  renderer headless vía `third_party/ui/linux/sandbox_linux.c`
  (`ui.Landlock`, `cruor_sandbox.apply_headless_sandbox`); el shell `--ui` de un
  solo proceso no aplica Landlock (Wayland/GPU/fuentes). No se anuncia
  aislamiento donde no existe.
- Cero dependencias circulares entre módulos del DAG. Un edge nuevo requiere PR
  de arquitectura + actualización del DAG.

## 3. DAG: quién puede importar a quién
    core → html, css, net, js, image, fonts
    css + fonts → layout → paint → raster → render → webview → browser; browser → sandbox (hoja), ui (ver docs/architecture-deps.toml), rune (shell temporal)
    image + fonts → svg → render
    display (core + fonts) es el contrato de paint y raster.
    ui (core + css + display + fonts + layout + paint) es el framework de UI del shell (blood/src/ui, aún no creado).
    rune (core → webview → rune) era el shell temporal del árbol Rust (retirado).
    worker (core + js + render + sandbox + ui) es la capa IPC/renderer (blood/src/worker_*.blood; worker_framing.blood pendiente).
Prohibiciones clave:
- `net` NUNCA importa `js` (usa providers).
- `js` NUNCA importa `net`, `layout`, `paint` ni `render` (usa providers).
- `layout` NUNCA importa `paint`, `display` ni `render`.
- `paint` NUNCA importa `render`, `webview` ni UI; `raster` es su dependencia de
  rasterización de bajo nivel y NUNCA importa `layout`.
- `webview` NUNCA importa UI; `browser` importa `webview`, `sandbox` y `ui`.
- `ui` NUNCA importa `render`, `webview`, `js`, `net` ni `browser` (reutiliza
  layout/paint/display del motor).
- `blood/lanes/*-port` y `blood/lanes/*/tests` son herramientas y ports: nadie
  del pipeline en `blood/src` depende de ellos.

## 4. Tamaño y forma de archivos
- Archivo `.blood` nuevo: **≤ 400 líneas** (objetivo) / **500 líneas** (tope duro).
- Modificar un archivo > 500 líneas: divide primero la sección que tocas en un
  submódulo (`# ARCH-EXCEPTION(#issue): motivo; plan de reducción en <issue>`
  solo si está documentado en un issue).
- Directorio de `blood/src`: objetivo ≤ 12.000 líneas; > 20.000 requiere plan de escisión.
- Un módulo público expone uno o pocos tipos relacionados.
- Contratos entre capas: tipos owned y `Copy` cuando sea posible, sin `Rc`/
  `RefCell`/préstamos con lifetime ni estado global. Las interfaces se congelan
  en el consumidor.

## 5. TDD — ley de hierro
1. Un test mínimo que compruebe comportamiento observable (no un mock).
2. `cd blood && tools/blood1 test -k "<nombre>"` y confirmar que FALLA por la
   razón esperada.
3. Implementar el arreglo más pequeño; refactorizar solo en verde.
4. Citar la norma: `// WHATWG HTML §13.2.6.4.7` / `// RFC 6455 §5.2`.
5. Cambios visuales: golden PNG byte-idéntico salvo decisión explícita con
   md5 antiguo y nuevo en el commit.

**Atajos conocidos (`// shortcut:`)**: todo límite o hueco deliberado se marca
junto al código con `// shortcut: <límite>, <cuándo subir>`: el límite ha de ser
medible y la condición concreta (p. ej. `// shortcut: atlas 16 px sin kerning,
subir con P2.1 fuentes vectoriales`). Un comentario sin límite ni condición no
documenta nada; cada shortcut nuevo lleva un test que fija el límite observable.

## 6. Verificación antes de reportar éxito (pega la salida)
    cd blood
    tools/blood1 check
    tools/blood1 test
    tools/blood1 build -o out
    tools/check_sizes.sh ../blood/src
    python3 ../tools/check_docs_links.py
    python3 ../tools/check_no_compile_gates.py   # gates puros Python; 45/45 activos, 16 históricos (#30)
Cero advertencias. Reporta cada comando con su código de salida. Nunca digas
"verde" sin salida pegada. Desde `cd blood`, los scripts Python de la raíz del
repo se invocan con `../tools/...` (no existen en `blood/tools/`).

Los gates de conformidad y cobertura (`tools/update_progress.py`,
`tools/update_coverage.py`, `tools/audit_coverage.py`) pertenecen al árbol Rust
retirado y quedan marcados como históricos (#30). Para cambios visuales o de
paridad, re-mide contra Chrome siguiendo `docs/blood-port/H5-PARITY.md`; para
caché/cookies/frames, usa los probes `--cache-probe` y `--frame-probe` de
`docs/blood-port/H6-CACHE-COOKIES-FRAMES.md`.

## 7. Dependencias, métricas y entrega
- Diseño de specs vivas (WHATWG/W3C/RFC); prohíbido inventar algoritmos.
- Dependencias Python de herramientas (ninguna compila el motor): `python3-pil`
  para `python3 ../tools/visual_parity.py` (desde `cd blood`; ver
  `docs/blood-port/H5-PARITY.md`).
- Nueva dependencia externa: solo transporte/cripto/ventana/tipografía de bajo
  nivel, previa lectura de `docs/ARCHITECTURE.md` y aprobación.
- `tools/audit_coverage.py --generate` y el ledger de cobertura pertenecen a la
  etapa Rust (#30); no los uses como gate del motor Blood.
- Commits atómicos, Conventional Commits en inglés, DCO (`git commit -s`).
- Entrega: (a) qué cambió y por qué, (b) comandos + códigos de salida,
  (c) salida del gate, (d) limitaciones conocidas por nombre.

## 8. Auditoría arquitectónica con deslop-please
- Antes de reportar verde, ejecuta `deslop-please --allow .deslop-please.allow`
  (workspace completo, configuración por defecto). Cero hallazgos nuevos.
- `.deslop-please.allow` congela la deuda preexistente; **no** es una lista de
  problemas resueltos. Nunca lo uses para esconder código nuevo.
- Los hallazgos se corrigen desde los principios (módulos profundos,
  interfaces estrechas), no con movimientos mecánicos: `field-leak` ⇒
  métodos del tipo; `shallow-module` ⇒ contraer la interfaz; ciclos ⇒
  reordenar capas de abstracción. Detalle y procedimiento en
  [`docs/DESLOP-AUDIT.md`](docs/DESLOP-AUDIT.md).
- Si el arreglo cruza capas, requiere PR de arquitectura y actualización del
  DAG (§3); no lo agrupes con otros cambios.
- Con el disco justo, `python3 ../tools/check_no_compile_gates.py` ejecuta los
  gates puros Python sin invocar `tools/blood1` (45/45 activos en verde; los 16
  gates históricos de Rust están excluidos en `HISTORICAL_GATES`, #30).

## 9. Recursos de Blood (todos los agentes)

- **Guía integrada**: `blood guide` (lenguaje y CLI), `blood guide std`
  (referencia de la biblioteca estándar), `blood guide ffi`, `blood guide ui`.
  Consúltala antes de escribir código: los mensajes del compilador citan la
  regla concreta.
- **Referencia del compilador**: `blood map --sig '<patrón>'` lista firmas;
  `blood show <símbolo>` muestra la definición.
- **Reglas de estilo del repo**: las de este `AGENTS.md` mandan sobre cualquier
  guía externa. Si una guía contradice un patrón del repo, abre issue.
- Cita la regla aplicada en el commit cuando sea pertinente.

## 10. Build local

- **Una compilación a la vez**: `blood/tools/blood1` (fija `BLOOD_JOBS=1` y
  limita cada build a 5 GB en su propio cgroup). No lances dos builds en
  paralelo.
- **Tiradas largas, una compilación final**: escribe varios módulos y sus tests,
  y compila al cerrar el batch.
- **UI de escritorio**: requiere el wrapper de clang que habilita el ensamblador
  GNU y `libwgpu_native` (define `BLOOD_CC` en tu entorno o sustituye el
  placeholder por la ruta local del wrapper):
  `BLOOD_CC="${BLOOD_CC:-/ruta/al/clang-wrap}" tools/blood1 build`.
- **Almacenes bajo `/home`** (`~/.cache/blood`), nunca en `/tmp` (tmpfs de RAM).
- **Subagentes**: todos usan exactamente `openkodo/deepseek-v4.1-flash-1214`
  (DeepSeek V4.1 Flash 1214 vía OpenKodo), sin fallback; si no está disponible
  o da rate-limit, el orquestador se detiene y pregunta al dueño. El
  orquestador solo orquesta y verifica `session_v2.model` de cada sesión hija:
  `{"id":"deepseek-v4.1-flash-1214","providerID":"openkodo"}`; otro modelo se descarta.

