# PERF-01 · Rendimiento del motor Blood

**Fecha:** 2026-12-23 · **Binario:** `/tmp/opencode/cruor-perf` (un solo `tools/blood1 build -o`) · **Máquina:** 20 núcleos, 15 GB.

**Método.** 8 fixtures de `blood/fixtures`, 1 calentamiento + 5 ejecuciones por (fixture, ancho). Tiempo de pared con `perf_counter`; RSS pico con `getrusage(RUSAGE_CHILDREN).ru_maxrss` (`/usr/bin/time` no existe aquí). `--dump` (parse + CSS + layout + volcado de cajas) se usa como descomposición del front-end.

## Tiempos por fixture (ms)

| fixture | 800 min / med / mean | 1280 min / med / mean | RSS 800/1280 | alto 800/1280 |
|---|---|---|---|---|
| 01-simple-article | 20.1 / 22.4 / 22.0 | 23.4 / 25.3 / 24.7 | 12.1 / 12.1 MiB | 373 / 373 |
| 02-colored-boxes | 13.0 / 14.2 / 14.1 | 15.7 / 17.4 / 17.4 | 12.0 / 11.8 MiB | 402 / 402 |
| 03-nested-lists | 12.7 / 14.0 / 13.9 | 16.7 / 18.6 / 18.1 | 12.0 / 11.9 MiB | 415 / 415 |
| 04-links-and-headings | 24.6 / 25.0 / 24.9 | 24.9 / 26.1 / 26.5 | 11.9 / 12.0 MiB | 494 / 475 |
| 05-nested-divs | 11.0 / 12.2 / 12.3 | 13.9 / 16.0 / 15.6 | 12.1 / 12.0 MiB | 304 / 304 |
| 06-simple-table | 10.1 / 11.2 / 11.4 | 11.9 / 12.2 / 12.9 | 12.1 / 11.9 MiB | 247 / 247 |
| 07-inline-formatting | 13.4 / 15.1 / 14.8 | 14.4 / 15.6 / 15.8 | 11.9 / 12.1 MiB | 273 / 273 |
| 08-blog-page | 41.5 / 46.9 / 45.5 | 46.3 / 52.0 / 52.0 | 12.0 / 14.7 MiB | 978 / 978 |

## Escalado con el ancho (08-blog-page)

| ancho | min / mediana (ms) | alto | Mpx | PNG | RSS |
|---|---|---|---|---|---|
| 400 | 37.1 / 41.0 | 1264 | 0.51 | 62 KB | 12.0 MiB |
| 800 | 40.8 / 43.1 | 978 | 0.78 | 60 KB | 11.9 MiB |
| 1600 | 50.2 / 58.0 | 978 | 1.57 | 67 KB | 17.2 MiB |
| 3200 | 74.8 / 84.3 | 978 | 3.13 | 76 KB | 27.3 MiB |

De 800 a 3200 el área se multiplica por 4 y el tiempo por 1.96: ≈17.5 ns por píxel marginal. A 400 el alto sube a 1264 por el reflow y el tiempo no baja (41 vs 43 ms): no manda solo el área. Páginas de control sintéticas blancas (800×1008 a 800×8008) dan ≈8.4 ns/px y ≈4.9 ms fijos: el coste es casi lineal en píxeles con un fijo grande.

## Descomposición del front-end (ancho 1024)

| fixture | `--dump` med | render med | front-end | chars texto | cajas texto |
|---|---|---|---|---|---|
| 01-simple-article | 0.7 | 21.4 | 3.4 % | 541 | 181 |
| 02-colored-boxes | 0.6 | 16.2 | 3.9 % | 218 | 67 |
| 03-nested-lists | 0.7 | 16.3 | 4.0 % | 261 | 73 |
| 04-links-and-headings | 0.7 | 23.1 | 3.1 % | 508 | 156 |
| 05-nested-divs | 0.7 | 12.2 | 5.5 % | 125 | 38 |
| 06-simple-table | 1.0 | 12.1 | 8.0 % | 240 | 88 |
| 07-inline-formatting | 0.8 | 14.1 | 5.7 % | 361 | 110 |
| 08-blog-page | 1.0 | 41.3 | 2.4 % | 1009 | 354 |

## Cuellos de botella (de mayor a menor)

1. **Pintado de texto** (`src/font.blood`). El front-end es ≤1.0 ms (2-8 %): casi todo es `paint` + PNG. El tiempo sigue al texto, no al HTML ni a las cajas: 06 (2121 B, 131 cajas, 240 chars) es el más rápido (11.2 ms) y 08 (1009 chars, 354 cajas de texto) el más lento (46.9 ms). `draw_text` decodifica el atlas hex y la tabla de glifos **en cada llamada** (lo dice el comentario del módulo) y dibuja cada píxel de tinta con `fill_rect` (límites + rama de alpha por píxel). 04 tarda igual a 1280 que a 800 aunque su alto baja (475 vs 494): h1-h6 escalan el glifo y el área de tinta crece. Confirmaría: temporizadores por etapa en `main.blood` (`--stages`); `perf` no está disponible (`perf_event_paranoid=2`).
2. **Codificación PNG + inicialización del canvas** (`src/png.blood`, `src/raster.blood`). Con los 8.4 ns/px del control: ≈11 ms de los 43 ms de 08 a 800 (≈26 %) y ≈31 ms de 84 a 3200 (mínimo, el contenido real comprime peor). El RSS a 3200 (27 MiB) es canvas (12.5 MB) + buffer `raw` (12.5 MB) + deflate. Confirmaría: contabilizar bytes y tiempo del encode por etapa.
3. **Relleno de fondos y bordes** (`src/raster.blood`): el control con fondo sólido añade ≈3 ns/px al blanco (2.9 ms por 0.81 Mpx); `fill_rect` comprueba límites y ramifica por píxel.
4. **HTML / CSS / layout**: descartado, ≤1.0 ms en todas las fixtures.

## 5 propuestas de optimización

1. **Cachear el atlas de fuente** decodificado una vez por `paint` en vez de por caja de texto. Archivo: `src/font.blood`. Impacto: alto; 08 hace 354 decodificaciones completas (medidas con `--dump`) y pasaría a 1. Ataca el cuello #1.
2. **Blit de glifos por spans** escrito directamente en el canvas, sin `fill_rect` por píxel de tinta. Archivo: `src/font.blood` (apoyo `src/raster.blood`). Impacto: alto en 01/04/08; quita una llamada y dos ramas por píxel de tinta.
3. **Camino rápido opaco en `fill_rect`** (relleno de fila por span en vez de píxel a píxel). Archivo: `src/raster.blood`. Impacto: medio; aplica a fondos (≈3 ns/px medidos), bordes y glifos opacos.
4. **PNG por filas sin duplicar el canvas**: alimentar el deflate fila a fila en vez de reconstruir `raw`, y no repetir la inicialización (`Canvas.new` ya deja blanco y `main` vuelve a `clear`). Archivos: `src/png.blood`, `src/main.blood`, `src/raster.blood`. Impacto: medio-alto a anchos grandes (encode O(px); RSS 27 MiB a 3200).
5. **Filtro PNG por fila** (Sub/Up) en lugar del filtro 0 fijo. Archivo: `src/png.blood`. Impacto: menos bytes de entrada al deflate en zonas blancas (PNG de 08: 60-76 KB con área ×4) y PNG más pequeño.

## Limitaciones

- CPU compartida: la dispersión mediana-mínima llega al ~20 %; se cita la mediana como referencia.
- Sin `perf`/`valgrind`/`strace`: la atribución por etapas es indirecta (control sintético + `--dump`).
- El RSS es el pico del proceso hijo, sin desglose por etapa.
