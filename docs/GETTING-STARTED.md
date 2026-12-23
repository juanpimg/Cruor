# Empezar con Cruor

Cruor es un motor de navegación web escrito desde cero en **Blood**. No hay Rust en
el proyecto: el código vive en `blood/src` y los ports por capa en `blood/lanes`.

## Requisitos

- **Blood 0.0.19+** (`blood` en `PATH`, o `BLOOD_BIN=/ruta/a/blood`).
- Linux con X11 o Wayland para la ventana; sin display funciona el modo headless.
- Opcional: `clang` con ensamblador GNU habilitado y `libwgpu_native.so` para la UI
  de escritorio (ver «UI de escritorio»).

## Compilar y probar

```bash
cd blood

# typecheck + ownership
tools/blood1 check

# tests (1895 bloques `test`)
tools/blood1 test

# binario
tools/blood1 build -o out
```

`tools/blood1` fija `BLOOD_JOBS=1` y limita cada compilación a 5 GB en su propio
cgroup: una compilación a la vez.

## Renderizar a PNG (headless)

```bash
tools/blood1 run -- fixtures/01-simple-article.html out.png 800
```

Ancho en píxeles CSS; la altura se deriva del layout. `--dump` imprime el árbol de
cajas en lugar de pintar.

## UI de escritorio

```bash
# compilar con el wrapper de clang (habilita GNU inline asm) y las libs de la UI
BLOOD_CC=/home/jp/.cache/cruor-deps/clang-wrap tools/blood1 build

# abrir la ventana
./cruor --ui
```

La ventana tiene barra de direcciones, Go/Quit y la página con scroll.

## Paquetes Blood

El paquete principal es `blood/package.blood` (entry `cruor.main`). Depende de:

- `http` (red real: HTTP/1.1, HTTP/2, TLS 1.3) — fuente `.Blood`.
- `ui` y `ui.app` (ventana nativa) — vendorizados en `blood/third_party` para poder
  incluir las cabeceras WebGPU y `libwgpu_native.so`.

Las capas del motor (`core`, `html`, `css`, `layout`, `display`, `paint`, `raster`,
`image`, `svg`, `fonts`, `net`, `js`, `browser`, `sandbox`) están en `blood/src`
con sus ports completos en `blood/lanes/*-port`.

## Estructura del repositorio

```
blood/            el motor y la UI, en Blood
  src/            módulos del motor
  lanes/          ports por capa (una lane por crate histórico)
  third_party/    paquetes ui.* vendorizados + webgpu
  tools/          blood1, check_sizes.sh, harness
docs/             especificaciones, arquitectura y planes
  blood-port/     informe de migración, paridad, rendimiento y hoja de ruta
tests/            corpus de conformidad (html5lib, WPT, test262, fixtures)
crates/_retired/  árbol Rust archivado (solo referencia histórica)
```

## Siguientes pasos

La hoja de ruta para convertirlo en un navegador completo está en
[`docs/blood-port/BROWSER-ROADMAP.md`](blood-port/BROWSER-ROADMAP.md): red por URL,
pintado en ventana, interacción (enlaces y scroll), historial y pestañas.
