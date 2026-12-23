# Puente ABI Blood ↔ Rust y plan de cutover (H5)

> Objetivo: pasar la métrica de migración de 0 % a 100 % retirando piezas Rust una a
> una, empezando por las hojas del DAG. Este documento es el diseño; la implementación
> va por PRs atómicos.

## 0. Principio

- El oráculo Rust se mantiene hasta que la pieza Blood pasa **exactamente** las
  mismas pruebas (conformidad, goldens byte-idénticos, tests).
- Una pieza cuenta como **cerrada** solo cuando: portada + conforme + camino Rust
  eliminado + gate verde.
- El puente es **temporal**: se borra en H5-final. No se añade funcionalidad nueva
  al puente; solo se expone lo mínimo para que Rust llame a Blood.

## 1. Estrategia ABI

### 1.1 Mecanismo
Blood compila a nativo (LLVM) y Rust compila a nativo. El puente usa la **ABI C**
(`extern "C"` en Rust, `extern`/`export` en Blood). Cada pieza retirada expone una
superficie C mínima.

### 1.2 Tipos cruzables
Solo tipos con representación C estable:
- Escalares: `i8..i64`, `u8..u64`, `f32`, `f64`, `bool` (como `u8`).
- Punteros opacos: `*mut c_void` para objetos owned por Blood; Rust solo los
  guarda y los pasa de vuelta.
- Structs `#[repr(C)]` con campos escalares (p. ej. `Rect { x, y, w, h }`).
- Buffers: puntero + longitud (`*const u8`, `u64`) para datos inmutables.

Prohibido cruzar: `Vec`, `String`/`str`, enums con payload complejo, closures,
`Result` con variantes ricas, referencias con lifetime. Se convierten en handles
opacos + funciones accessor.

### 1.3 Ownership
- **Blood es dueño** de todos los objetos que crea. Rust recibe un handle opaco y
  **nunca** lo libera directamente; llama a `cruor_<crate>_<type>_free(handle)`.
- Los datos que Rust necesita leer se exponen vía getters (`cruor_display_rect_x(h) -> i64`).
- Las mutaciones se hacen por funciones (`cruor_display_list_push(h, item)`).
- Transferencias de ownership: Rust entrega un buffer (puntero+longitud) que Blood
  copia; Blood entrega un handle que Rust guarda.

### 1.4 Manejo de errores
Blood no tiene excepciones cruzables. Las funciones de puente devuelven un código
`i32` (0 = ok, !=0 = error) y, cuando aplica, un handle. Los mensajes se leen
con `cruor_<crate>_last_error() -> *const c_char` (thread-local en Blood).

### 1.5 Threading
El puente es single-threaded por defecto (igual que el motor Rust actual con
`BLOOD_JOBS=1`). Las piezas que necesiten concurrencia (workers, sandbox) esperan
a Blood 1.0.

## 2. Orden de retiro (hojas del DAG primero)

| Orden | Pieza | LOC | Dependientes | Estrategia |
|---:|---|---:|---|---|
| 1 | `bench` | 3.925 | ninguno (binario) | swap de binario, sin FFI |
| 2 | `test_harness` | 6.624 | ninguno (tool) | swap de binario, sin FFI |
| 3 | `js-native` | 8.594 | `js` | FFI: funciones puras (números, bigint, regexp, texto) |
| 4 | `sandbox` | 1.316 | `browser` | FFI: política (Linux bloqueado, devuelve `Unsupported`) |
| 5 | `display` | 2.175 | paint, render, webview, browser, cruor-rune | FFI: handles opacos + getters |
| 6+ | core, html, css, layout, image, svg, raster, paint, render, webview, net, fonts, js, browser, cruor-rune | — | — | cascada; requiere FFI por crate |

Las piezas 1–2 no necesitan puente FFI: se sustituye el binario. Las piezas 3+
requieren FFI y se retiran cuando todos sus dependientes ya usan Blood.

## 3. Primera retirada: `bench` (prueba de concepto)

### 3.1 Acciones
1. Compilar Blood bench: `cd blood && tools/blood1 build -o out/cruor-bench` (entrada
   del lane `bench-port` integrado en `src/` o como lane-package).
2. Verificar que `out/cruor-bench --list` y `out/cruor-bench` reproducen las filas
   y presupuestos del binario Rust (`cargo run -p cruor-bench`).
3. Mover `crates/bench` a `crates/_retired/bench` (o borrar) en un commit dedicado.
4. Actualizar CI/docs para invocar el binario Blood.
5. Actualizar `docs/blood-port/MIGRATION-MAP.md` (bench → cerrado) y el %.

### 3.2 Criterio de cierre
- Binario Blood bench pasa las mismas filas y presupuestos.
- `crates/bench` retirado.
- Gate de conformidad sin regresión.
- % migración > 0.

### 3.3 Riesgos
- Bench usa `Meta::capture` (git/rustc/cpu/clock) que es proceso; Blood no lo
  expresa. Se documenta como omisión (ya en NOTES.md del lane).

## 4. Segunda retirada: `test_harness`

Igual que bench: swap de binario. Requiere que el harness Blood reproduzca el gate
(html5lib 3.904/3.904, WPT CSS). El lane `harness-port` ya porta el runner; falta
integrarlo en `src/` y validar.

## 5. Tercera retirada: `js-native`

Requiere FFI porque `crates/js` (Rust) llama a js-native. Plan:
1. Integrar `js-port` lane en `src/` (solo el front-end puro).
2. Exponer las funciones puras de js-native como `extern "C"` en Blood.
3. En Rust, reemplazar `crates/js-native` por declaraciones `extern "C"` + un
   shim que convierte tipos.
4. Retirar `crates/js-native`.
5. Verificar suite de js-native y conformidad.

## 6. Retirada de `display` (primera pieza del motor)

Display es el primer crate del motor (no tool). Requiere FFI con handles opacos.

### 6.1 Superficie mínima a exportar (Blood → Rust)
```
// Tipos C
typedef struct { int64_t x, y; uint64_t w, h; } CruorRect;
typedef struct { uint64_t index; } CruorSpatialId, CruorClipId;

// Handles opacos
typedef void* CruorDisplayList;
typedef void* CruorDisplayItem;

// Ciclo de vida
CruorDisplayList cruor_display_list_new(void);
void cruor_display_list_free(CruorDisplayList);
CruorDisplayList cruor_display_list_clone(CruorDisplayList);

// Mutación
int cruor_display_list_push(CruorDisplayList, CruorDisplayItem); // 0 ok
uint64_t cruor_display_list_len(CruorDisplayList);

// Items
CruorDisplayItem cruor_display_item_new_rect(CruorRect, uint32_t color);
void cruor_display_item_free(CruorDisplayItem);

// Hit testing
int cruor_display_hit_test(CruorDisplayList, int64_t x, int64_t y, CruorRect* out);

// RasterScale
CruorRect cruor_raster_scale_apply(CruorRect, double factor);
```

### 6.2 Migración de consumidores Rust
- `crates/paint`, `crates/render`, `crates/webview`, `crates/browser`,
  `crates/cruor-rune` usan `crates/display`. Se cambian sus imports a las
  declaraciones `extern "C"` + shim.
- Los goldens byte-idénticos se comparan contra la salida Blood.

### 6.3 Criterio de cierre
- 19 tests de display pasan en Blood (ya pasan).
- Goldens de paint/render byte-idénticos.
- `crates/display` retirado.
- % migración incluye 2.175 LOC.

## 7. Verificación por retirada

Para cada pieza:
1. `blood check` + `blood test` + `blood build` verdes.
2. Goldens byte-idénticos (md5 antiguo/nuevo documentado si cambia).
3. `python3 tools/check_arch.py` verde (DAG actualizado).
4. `python3 tools/audit_coverage.py --check --strict` verde.
5. Commit atómico con DCO + Conventional Commits.
6. Actualizar `MIGRATION-MAP.md` (pieza → cerrada) y el %.

## 8. Riesgos y bloqueos

- **FFI de Blood**: verificar que Blood 0.0.19 soporta `export`/`extern "C"` y
  handles opacos. Si no, este diseño se pospone y se retiran solo tools (bench,
  test_harness) hasta Blood 1.0.
- **Ownership cruzada**: los objetos Blood deben vivir mientras Rust los usa;
  Rust no puede liberarlos. Riesgo de leaks si Rust olvida `_free`. Mitigación:
  wrappers Rust con `Drop`.
- **Threading**: sandbox y workers quedan bloqueados.
- **TLS/cripto, WOFF2, AVIF, Landlock, rune+wgpu**: siguen bloqueados (ver
  MIGRATION-MAP.md).

## 9. Primer paso inmediato

Retirar `bench` (sin FFI) para validar el flujo de cutover y mover el % por
encima de 0. Luego `test_harness`. Ambos son binarios independientes.