# Hoja de ruta de ingeniería de Cruor (documento vivo)

> **Estado**: 2026-12-25 · W11 batch A cerrado, batch B en curso.
> **Regla de verdad**: este documento resume **mediciones**; ante discrepancia
> mandan el código, sus tests y la salida pegada de los gates ([AGENTS.md](../../../AGENTS.md) §0).
> **Plan ejecutable**: [MASTER-IMPROVEMENT-PLAN-2026-12-25.md](../blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md).
> Está vivo: cada ola actualiza la línea base, el ledger de deuda y el log de decisiones.

## 1. Charter e invariantes

**Misión**: un motor web embebible, 100 % Blood, sin forks de Blink/WebKit/Gecko,
conformidad WHATWG/W3C/ECMA/OpenType y paridad **medida** frente a Chrome.

Invariantes no negociables ([AGENTS.md](../../../AGENTS.md) §2):

1. **Cero `unsafe` en el motor**, cero atributos de compilador Rust; verificación con `tools/blood1`.
2. **Propiedad lineal en Blood**: arena contigua `Vec<Node>` + `NodeId`, sin `Rc`/`RefCell`/`Weak`,
   sin estado global mutable ni variables globales compartidas; el estado fluye por `mut`/`move`.
3. **Cero dependencias de parseo HTML/CSS, layout o pintado**: solo `std` y dependencias
   de bajo nivel documentadas (`pkg/http`, `pkg/ui`, `wgpu-native`).
4. **DAG acíclico** ([ARCHITECTURE.md](../../ARCHITECTURE.md)): `net` nunca importa `js`; `js` nunca
   importa `net`/`layout`/`paint`/`render`; `layout` nunca importa `paint`/`display`/`render`;
   `ui` nunca importa `render`/`webview`/`js`/`net`/`browser`. Un edge nuevo exige PR de arquitectura.
5. **Honestidad de aislamiento**: declarar `enforced` solo donde aplica (hoy, renderer headless
   bajo Landlock V11); `--ui` no está bajo Landlock y no se anuncia como aislado.
6. **TDD con comportamiento observable**: test mínimo primero, falling por la razón esperada,
   arreglo más pequeño, cita de spec (`// WHATWG HTML §...`, `// RFC 6455 §5.2`).
7. **Atajos visibles**: todo límite deliberado lleva `// shortcut: <límite>, <cuándo subir>`
   y un test que fija el límite observable (AGENTS.md §5).
8. **Verificación antes de decir verde**: salida pegada de `check`, `test`, `build`, `check_sizes`,
   `check_docs_links`, `check_no_compile_gates` y `deslop-please` (AGENTS.md §6 y §8).

## 2. Línea base medida (2026-12-25)

| Métrica | Valor medido | Fuente |
|---|---|---|
| Toolchain | `0.0.19` fijado en `blood/workspace.blood` y `blood/package.lock` | `blood/workspace.blood`, `.github/workflows/docs.yml` |
| Motor | `blood/src`: **522 archivos / 101.478 líneas** (mediana 170, p90 381, tope 500) | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 |
| Tests Blood | **2519** bloques `test` tras W18-W20 batch G (2119 en W10) | `blood/src/*.blood`, commit batch G |
| Gates Python | **45/45 activos**, **16 históricos** excluidos en `HISTORICAL_GATES` (#30) | `tools/check_no_compile_gates.py`, [REMEDIATION-PLAN.md](../../blood-port/REMEDIATION-PLAN.md) |
| Paridad Chrome | **93.57** fixtures / **83.32** sitios reales; H5 cerrado con re-escopo (≥93/≥83), H6 cerrado | [H5-PARITY.md](../../blood-port/H5-PARITY.md), [H6-CACHE-COOKIES-FRAMES.md](../../blood-port/H6-CACHE-COOKIES-FRAMES.md) |
| Seguridad | Landlock V11 `enforced` en renderer headless; `--ui` sin sandbox | [REMEDIATION-PLAN.md](../../blood-port/REMEDIATION-PLAN.md) (#33) |
| FFI | 62 símbolos `ui`, `libwgpu_native.so` **9,3 MB** con SHA-256 verificado | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 |
| Duplicación | 59 lanes / 536.605 líneas, **308.515 líneas idénticas** (1.760 archivos, 407 grupos md5) | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 |
| Herramientas | 327 archivos en `tools/`, 86 docs, 7 workflows | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 |

La paridad no sube hasta que existan fuentes vectoriales (P2.1): el techo actual
es el atlas bitmap de 16 px / 211 glifos escalado por `size/16`, sin kerning,
ligaduras ni CJK.

## 3. Ledger de deuda (visible, con WP asignado)

| Deuda | Evidencia | WP | Estado |
|---|---|---|---|
| `allow_network` ignorado en `sandbox_linux.c`; `enforcement_mode` real | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §2 | P0.1 | **Hecho W11 A** (verificar en batch final) |
| Caché remoto escrito dentro del directorio del documento | `remote.blood`, `http_disk.blood` | P0.3 | **Hecho W11 A** |
| Cookies sin `SameSite`, `__Host-`/`__Secure-`, PSL real | `cookie.blood`, `cookie_jar.blood` | P0.4 | **Hecho W11 A** |
| `--dump` provee `ui.Landlock` pero no lo aplica; aviso «NO SANDBOX» obsoleto | `main.blood`, `sandbox_launch.blood` | P0.2 | **En curso W11 B** |
| `--ui` sin sandbox, sin seccomp-BPF/`RLIMIT_AS`, `caps: []` no separado | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §2 | P0.5–P0.8 | Abierto |
| Sin snapshot estable ni CLI de agente, MCP ni auditoría | `main.blood`, `ui.blood` | P1.1 / P1.2–P1.4 | P1.1 **Hecho W11 A**; resto **En curso W11 B** |
| Grid implementado en `grid.blood` pero no cableado; at-rules salvo `@media` | `style.blood`, `css.blood` | P2.3–P2.7 | Abierto |
| `Set-Cookie` solo del salto final; sin `Accept-Encoding: gzip`; `gzip.blood` sin caller | `nav.blood`, `gzip.blood` | P3.1 / P3.2 | P3.2 **En curso W11 B** |
| JS tree-walking sin `async/await`, `fetch`, `<script src>`, WASM | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §5 | P3.3–P3.9 | Abierto |
| 59 lanes con 308.515 líneas duplicadas | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 | P4.1 | Abierto |
| 17 candidatos a borrar y ~30 módulos sin callers | [DEAD-MODULES.md](../../blood-port/DEAD-MODULES.md) | P4.2 | Abierto |
| 16 gates históricos y 327 tools | `tools/check_no_compile_gates.py` | P4.5 | Abierto (excluidos, no retirados) |
| `libwgpu_native.so` 9,3 MB y 62 símbolos FFI impiden binario libc-only | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 | P4.6 | Abierto |
| Atajos conocidos sin anotar en `blood/src` | AGENTS.md §5 | P4.4 | Convención **Hecha**; anotaciones en código pendientes |
| `docs/AI-QUICKSTART.md`: «14 históricos» y «46 activos» | `docs/AI-QUICKSTART.md:50` | P4.3 | Pendiente (fuera de propiedad W11 B) |
| Paridad medida con `/tmp/opencode/measure_h5.py` (no versionado) | [MASTER-IMPROVEMENT-PLAN-2026-12-25.md](../blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md) §3 | P4 | **Pendiente**: script versionado equivalente |

## 4. Presupuestos de simplicidad

Los presupuestos son **topes duros** o **objetivos medidos**, nunca excusas para
subir un umbral sin medición reproducible ([AGENTS.md](../../../AGENTS.md) §4):

| Presupuesto | Tope / objetivo | Aplicación |
|---|---|---|
| Archivo `.blood` nuevo | ≤ 400 líneas objetivo / **500 tope duro** | Si se excede, dividir antes de tocar |
| Módulo público | uno o pocos tipos relacionados; interfaces estrechas y `Copy` | Contratos congelados en el consumidor |
| Directorio `blood/src` | objetivo ≤ 12.000 líneas; > 20.000 exige plan de escisión | Hoy 101.478: deuda histórica a reducir con P4.2 |
| Duplicados exactos | **0** (1.760 archivos idénticos hoy) | Gate P4.1 |
| Deuda `// shortcut:` | toda excepción marcada con límite + condición + test | AGENTS.md §5 |
| JS por página | `max_steps=1M`, `max_call_depth=256`, `doc_write_bytes`, 64 scripts / 1 MiB | [AUDIT-2026-12-24-R2.md](../../blood-port/AUDIT-2026-12-24-R2.md) |
| DOM e imágenes | `MAX_DOM_DEPTH=256`, 16 Mi px / 64 MiB por imagen + presupuesto global | [AUDIT-2026-12-24-R2.md](../../blood-port/AUDIT-2026-12-24-R2.md) |
| Timers y caché de glifos | 64 entradas de timer; caché de máscaras ≤ 32 MB al adoptar fuentes vectoriales | [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md) §6 |
| FFI / binario | reducir 62 símbolos `ui` y `libwgpu_native` 9,3 MB; meta binario headless ~19 MB libc-only | P4.6 |
| Coste de contexto de agente | snapshot refs `e1` + diff `+/-/~/!`, 4 tools MCP (no un tool por comando) | P1.1, P1.3 |

## 5. Épicas P0–P4

Plan detallado, archivos y barras de aceptación:
[MASTER-IMPROVEMENT-PLAN-2026-12-25.md](../blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md).

| Épica | Objetivo | estado |
|---|---|---|
| **P0 — Seguridad y aislamiento** | Landlock de red, `--dump` bajo sandbox, caché fuera del documento, cookies RFC 6265bis, seccomp/rlimits, `caps: []`, proceso por documento, CSP/Trusted Types | P0.1/P0.3/P0.4 hechos; P0.2 en curso; P0.5–P0.8 abiertos |
| **P1 — Agentes y shell** | snapshot estable + diff, step runner `--once`/`then`/`--json`, MCP NDJSON, auditoría de accesibilidad, tabs/find/zoom, privada, sesión/BiDi mínimo | P1.1 hecho; P1.2/P1.4 en curso; resto abierto |
| **P2 — Fidelidad (H5 → 97+)** | fuentes vectoriales propias, `@font-face`/WOFF2, cablear Grid, intrinsic sizing, at-rules tipadas, `Pane`, SVG/gradientes, PDF/media | Abierto; P2.1 desbloquea la subida de paridad |
| **P3 — JS, WASM, red** | `Set-Cookie` por salto, gzip/Brotli, `Promise`/`async`/`await`, `fetch` con descriptor puro, `<script src>`, WebSocket, HTTP/2, WASM MVP, VM pausable | P3.2 en curso; resto abierto |
| **P4 — Proceso y gobernanza** | colapsar lanes, borrar muertos, pin de toolchain + docs, `// shortcut:`, simplificar tooling, packaging libc-only, CI `lint`/`deslop-please`, gobernanza, este roadmap | P4.3/P4.4/P4.9 en curso; resto abierto |

**Modelo de dirección**: el orquestador (CEO) no escribe código; divide por
propiedad exclusiva de archivos, subagentes en paralelo **sin compilar**, una
compilación por ola con `blood/tools/blood1` (RAM protegida). Toda entrega lleva
qué cambió, comandos + códigos de salida, gate pegado y limitaciones por nombre.

## 6. Log de decisiones (ADR)

| # | Decisión | Motivo / evidencia |
|---|---|---|
| ADR-001 | Motor **100 % Blood**; árbol Rust retirado a `crates/_retired/` | [REMEDIATION-PLAN.md](../../blood-port/REMEDIATION-PLAN.md), [README.md](../../../README.md) |
| ADR-002 | H5 **cerrado con re-escopo** ≥93 fixtures / ≥83 sitios; medido 93.57 / 83.32 | Techo del atlas bitmap 16 px; decisión del dueño 2026-12-24, [H5-PARITY.md](../../blood-port/H5-PARITY.md) |
| ADR-003 | Landlock V11 **enforced** en renderer headless, con PR de arquitectura para el edge `ui.Landlock`; `--ui` sigue sin sandbox | #33, [REMEDIATION-PLAN.md](../../blood-port/REMEDIATION-PLAN.md) |
| ADR-004 | 16 gates Rust-era excluidos en `HISTORICAL_GATES` (#30); 45 activos sin compilar | `tools/check_no_compile_gates.py`, AGENTS.md §6 |
| ADR-005 | Pin `toolchain: "0.0.19"` en `blood/workspace.blood`; CI deriva la versión del pin | `blood/package.lock` (v0.0.19), `.github/workflows/docs.yml`; la idea de pin en `workspace.blood` viene de Hemoglobin, no su valor `0.0.23` |
| ADR-006 | Clean-room frente a Hemoglobin; **no** copiar código, comentarios, docs, tests ni assets | Ver §7 |
| ADR-007 | Delegación CEO: subagentes sin compilar, un batch por ola | [MASTER-IMPROVEMENT-PLAN-2026-12-25.md](../blood-port/MASTER-IMPROVEMENT-PLAN-2026-12-25.md) §4 |
| ADR-008 | Convención `// shortcut: <límite>, <cuándo subir>` para huecos conocidos | AGENTS.md §5; deuda visible y contrastable con tests |

## 7. Frontera de licencia (GPLv3 / MIT)

- **Cruor**: `MIT OR Apache-2.0` ([LICENSE](../../../LICENSE)).
- **Hemoglobin**: `GPLv3` (referencia en [COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md](../blood-port/COMPARATIVE-AUDIT-HEMOGLOBIN-2026-12-25.md)).
- **Permitido**: ideas, patrones, prioridades, criterios de simplicidad y
  convenciones de proceso; atribuir la idea sin reproducir prosa.
- **Prohibido**: copiar, traducir o adaptar cualquier línea de código, comentario,
  documentación, test o asset de Hemoglobin. Cada implementación nace de specs
  vivas (WHATWG/W3C/ECMA/OpenType) y tests propios, citando la norma aplicada.
- **Verificación**: revisión de licencia en cada PR; los conceptos adoptados se
  registran en el ADR correspondiente antes de escribir código.

## 8. Cómo mantener este documento

1. Al cerrar una ola, actualizar §2 (línea base **medida**), §3 (ledger), §5 (estado
   de épicas) y §6 (nuevos ADR), con comandos + salida pegada.
2. Si un número aquí y el código discrepan, el código y sus tests mandan: corregir
   este documento y abrir issue si la fuente está desactualizada.
3. Nunca publicar cifras planeadas como medidas; las barras pendientes van en §3/§5.
