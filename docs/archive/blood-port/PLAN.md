# Cruor en Blood: plan maestro y workflow

Este documento es el índice operativo del proyecto. La rama de trabajo es
`blood-port` (worktree aislado); `main` y la rama `blood` del remoto son lo
único que se conserva del árbol antiguo.

## Destino

1. Las 20 piezas de Cruor como paquetes Blood con el mismo DAG.
2. El puente con Rust apagado y borrado.
3. Misma conformidad: html5lib, WPT (allowlist 0), test262, 100/100 sitios.
4. Rendimiento igual o mejor que la línea base Rust, medido.
5. Seguridad al día: fuzz, sandbox, TLS/cripto auditado.
6. Distribución nativa y WASM, embebible.

## Olas (puertas de interfaces, no calendario)

| Ola | Contenido | Puerta |
|---|---|---|
| 0 | Cimientos: workspace, puente ABI, arnés oráculo, CI, registro | Puente y vertical funcionando |
| 1 | Núcleo: `core`, `display`, `sandbox`, `test_harness`, `bench`, `fonts` | Cruor construye con el núcleo Blood |
| 2 | Analizadores y datos: `html`, `css`, `svg`, `image` | html5lib y suite CSS al nivel del oráculo |
| 3 | Motor: `layout`, `paint`, `raster`, `render` | PNG dorados idénticos o justificados |
| 4 | Anfitrión: `net`, `js`, `js-native`, `webview`, `browser`, shell | test262 y WPT |
| 5 | Corte: puente fuera, Rust borrado, conformidad, rendimiento, fuzz, docs | Aceptación final |

Regla de oro: un componente arranca cuando su interfaz está congelada, no
cuando termina el anterior.

## Reglas de trabajo en esta máquina

- **Tiradas largas de código y una sola compilación después.** El compilador
  de Blood es self-hosting y LLVM; 15 GB de RAM se comparten con la sesión.
- **Una compilación a la vez** (`blood/tools/blood1`, `BLOOD_JOBS=1`). Nunca
  dos builds de Blood en paralelo.
- **Un dueño por archivo.** Los agentes poseen archivos o carriles, nunca
  interfaces. Yo congelo interfaces e integro.
- **El oráculo manda.** La versión Rust se queda como juez hasta que la Blood
  pase exactamente las mismas pruebas.
- Nada se declara verde sin salida pegada o imagen.

## Flota

- **Carriles de coding** (`blood/lanes/<nombre>`): paquetes Blood aislados con
  copias congeladas de las interfaces compartidas. Un agente por carril; al
  estar verde, integro sus archivos en `blood/src/`.
- **Verificación**: agentes que construyen una vez, reutilizan el binario y
  comparan con Chrome headless (`PARITY-NN.md`).
- **Integración**: yo (commits, merges, gate final).

Estado actual de la flota: ver los commits recientes y `docs/blood-port/`.

## Métrica de migración

El **% de migración** que doy en cada actualización es el peso de las piezas
cerradas sobre el total:

- Peso de cada pieza = sus líneas de Rust (el mapa de migración las tiene).
- Una pieza cuenta como **cerrada** solo cuando: está portada a Blood, pasa la
  misma conformidad que el oráculo y el camino Rust se ha eliminado.
- El trabajo parcial **no** suma al %: se informa aparte (por ejemplo, paridad
  visual del motor nuevo), para no inflar el número.

Estado: **100 %** (20 de 20 piezas cerradas). El motor Blood es el único motor;
el árbol Rust se ha retirado a `crates/_retired/`. Verificación: `blood check` +
`blood build` + `blood test` (**2119/2119**) verdes; paridad medida frente a
Chrome **93.57 fixtures / 83.32 sitios reales** (H5 cerrado con re-escopo, H6
cerrado), detalle en [`H5-PARITY.md`](../../blood-port/H5-PARITY.md).

## Documentos

- `MIGRATION-MAP.md`: las 20 piezas con tamaño, dificultad, bloqueos y ola.
- `PARITY-01.md`: primera pasada de paridad visual contra Chrome.
- `REPORT.md`: informe de lo entregado y limitaciones (al cerrar cada etapa).
