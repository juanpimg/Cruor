# PERF-02 · Rendimiento del motor Blood (12 fixtures)

**Fecha:** 2026-12-23 · **Binario:** `/tmp/opencode/cruor-perf3` · **Máquina:** 20 núcleos, 15 GB · **Worktree:** `blood-port`.

**Método.** Un solo build (`./tools/blood1 build -o /tmp/opencode/cruor-perf3`). 1 calentamiento + 5 ejecuciones por (fixture, ancho); tiempo de pared con `perf_counter`. No existe `/usr/bin/time -v` en esta máquina: el RSS pico es `VmHWM` leído de `/proc/<pid>/status` cada 0.5 ms (PERF-01 usó `getrusage`, el RSS no es comparable entre informes). `--dump` (ancho fijo 1024) descompone el front-end.

## Build
| medida | valor |
|---|---|
| tiempo de pared | 2.338 s |
| binario | 844.856 B (825 KiB) |

## Tiempos por fixture (ms; min / mediana / media) y RSS
| fixture | 800 | 1280 | RSS 800/1280 (MiB) | alto 800/1280 |
|---|---|---|---|---|
| 01-simple-article | 13.96 / 17.37 / 16.68 | 14.37 / 16.16 / 16.18 | 5.6 / 6.8 | 373 / 373 |
| 02-colored-boxes | 6.50 / 6.61 / 6.65 | 7.24 / 7.89 / 8.13 | 5.4 / 7.1 | 402 / 402 |
| 03-nested-lists | 6.67 / 8.32 / 8.10 | 7.94 / 8.61 / 9.04 | 5.5 / 7.3 | 415 / 415 |
| 04-links-and-headings | 14.42 / 16.73 / 16.41 | 14.52 / 18.16 / 17.36 | 6.2 / 7.8 | 494 / 475 |
| 05-nested-divs | 4.97 / 5.26 / 5.46 | 5.50 / 6.77 / 6.42 | 4.8 / 6.1 | 304 / 304 |
| 06-simple-table | 5.50 / 6.22 / 6.73 | 6.06 / 7.25 / 6.95 | 4.6 / 5.5 | 247 / 247 |
| 07-inline-formatting | 9.20 / 9.71 / 10.22 | 9.02 / 9.64 / 10.00 | 4.9 / 5.8 | 273 / 273 |
| 08-blog-page | 25.58 / 26.17 / 26.89 | 25.64 / 27.91 / 28.13 | 9.5 / 14.8 | 978 / 978 |
| 09-inline-block | 3.82 / 4.39 / 4.28 | 3.82 / 4.31 / 4.23 | 3.9 / 4.6 | 153 / 153 |
| 10-flex | 5.00 / 5.71 / 5.53 | 6.28 / 6.37 / 6.40 | 6.5 / 8.8 | 576 / 576 |
| 11-positioning | 3.32 / 4.36 / 4.08 | 4.37 / 4.42 / 4.62 | 4.8 / 5.7 | 282 / 282 |
| 12-percentages | 4.51 / 4.95 / 5.09 | 5.62 / 6.49 / 6.27 | 4.7 / 5.7 | 286 / 286 |

## Escalado (08-blog-page)
| ancho | alto | Mpx | min / med / mean (ms) | RSS (MiB) | PNG (KB) |
|---|---|---|---|---|---|
| 400 | 1264 | 0.51 | 24.96 / 25.74 / 26.14 | 7.4 | 79.3 |
| 800 | 978 | 0.78 | 26.75 / 27.30 / 27.52 | 9.3 | 75.5 |
| 1600 | 978 | 1.56 | 26.14 / 26.73 / 27.19 | 17.4 | 98.0 |
| 3200 | 978 | 3.13 | 29.01 / 30.88 / 30.18 | 27.5 | 125.6 |

De 800 a 3200 el área se multiplica por 4 y el tiempo por 1.10: ≈1.13 ns por píxel marginal (PERF-01: ≈17.5). A 400 el alto sube a 1264 y el tiempo no baja (26.14 vs 27.52): no manda solo el área. El RSS a 3200 (27.5 MiB) ≈ canvas (3200×978×4 = 12.5 MB) + la copia `raw` del PNG (12.5 MB) + base.

## Comparación con PERF-01 (800)
El motor cambió desde PERF-01 (fuentes con 6 atlas, layout nuevo, JPEG): cuentan tanto las mejoras como las regresiones. Contra la tabla medida de PERF-01:
| fixture | PERF-01 | PERF-02 | Δ | % |
|---|---|---|---|---|
| 01-simple-article | 22.0 | 16.68 | −5.32 | −24 % |
| 02-colored-boxes | 14.1 | 6.65 | −7.45 | −53 % |
| 03-nested-lists | 13.9 | 8.10 | −5.80 | −42 % |
| 04-links-and-headings | 24.9 | 16.41 | −8.49 | −34 % |
| 05-nested-divs | 12.3 | 5.46 | −6.84 | −56 % |
| 06-simple-table | 11.4 | 6.73 | −4.67 | −41 % |
| 07-inline-formatting | 14.8 | 10.22 | −4.58 | −31 % |
| 08-blog-page | 45.5 | 26.89 | −18.61 | −41 % |
| media (8) | 19.86 | 12.14 | −7.72 | −39 % |

PERF-01 publica 18.08 ms de media y 13.03 tras la optimización de raster/PNG; la media de su tabla es 19.86. Ninguna de las 8 fixtures comunes empeora; 02 y 05 son las que más bajan. Con las 12 fixtures actuales la media a 800 es 9.68 ms. 01/04 siguen siendo las más caras por texto tras 08, y 04 no baja a 1280 (16.41 → 17.36) aunque su alto baja (494 → 475).

## Cuellos de botella (de mayor a menor)
1. **Pintado de texto** (`src/font.blood`). El tiempo sigue al texto: 08 (354 cajas de texto, 981 chars) = 26.89 ms; 11 (21 cajas, 86 chars) = 4.08 ms; el front-end es ≤1.40 ms en todas. `draw_run` decodifica el atlas y la tabla de glifos en cada llamada (comentario del módulo: «The atlas is decoded on every call») y cada píxel de tinta pasa por `fill_rect(..., 1, 1, ...)`.
2. **Canvas + PNG** (`src/raster.blood`, `src/png.blood`). El coste marginal es ≈1.13 ns/px (≈3.5 ms por 3.1 Mpx a 3200) y el RSS crece con el área. `encode_png` reconstruye una copia `raw` entera del canvas con filtro 0 fijo y comprime a nivel 1.
3. **Coste fijo por ejecución**. 09/11/12 (153-286 px de alto, poco texto) tardan 4.08-5.09 ms: arranque + inicialización + render mínimo. `Canvas.new` ya rellena de blanco y `main` vuelve a llamar `clear`.
4. **Layout / CSS**. ≤1.40 ms (08, 5 %); solo pesa en fixtures pequeñas (11: 0.77 de 4.08 ms, 19 %).

## 5 propuestas de optimización
1. **Cachear el atlas decodificado por (cara, bold)** una vez por proceso y pasarlo a `paint`, en vez de decodificarlo en cada `draw_run` (08: 354 decodificaciones). Archivo: `src/font.blood` (+ `src/paint.blood`).
2. **Blit de glifos por spans** escrito directamente en el canvas, sin `fill_rect` de 1×1 por píxel de tinta. Archivo: `src/font.blood` (+ `src/raster.blood`).
3. **`fill_alpha` por tramos**, con la división por 255 hoisteada o por desplazamiento, y extender el camino rápido opaco a spans cortos (<64 B) y de una fila. Archivo: `src/raster.blood`.
4. **PNG por filas sin duplicar el canvas**: alimentar el deflate fila a fila, probar filtro Sub/Up y quitar el `clear` redundante de `main`. Archivos: `src/png.blood`, `src/main.blood`.
5. **Evitar clones en pintado** (`b.children.clone()` por caja) y medir layout con temporizadores por etapa (`--stages`). Archivos: `src/paint.blood`, `src/main.blood`.

## Limitaciones
- CPU compartida: la dispersión mediana-mínima llega a ~25 % (01 a 800: mín 13.96, mediana 17.37); se cita la mediana como referencia.
- Sin `perf`/`valgrind`: la atribución es indirecta (`--dump` + RSS).
