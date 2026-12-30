# H5 — Fidelidad del motor: medición real (2026-12-30, fase 4 + fusión de `next`)

> Método: `python3 tools/measure_h5.py` (script versionado; ya no vive en
> `/tmp/opencode`). Se renderiza el mismo fichero con **Cruor**
> (`./cruor page.html out.png W`) y con **Google Chrome headless**
> (`/opt/google/chrome/chrome --headless=new --no-sandbox --disable-gpu
> --hide-scrollbars --force-device-scale-factor=1 --window-size=W,H
> --virtual-time-budget=2000 --screenshot=...`), usando **la altura exacta del
> PNG de Cruor** para Chrome. Se compara píxel a píxel con
> `tools/visual_parity.py` (diferencia máxima por canal > 16 cuenta como píxel
> cambiado). Paridad = `100 - changed_pct`.
>
> Medición final: **2026-12-30**, Chrome **159.0.8154.112**, rama `next` en
> `ce1a91eef` (fusión de `phase2/net-security`, `phase2/ui-isolation`,
> `phase2/vector-fonts` y `phase2/js-runtime`). Datos crudos versionados en
> `docs/blood-port/measurements/parity-2026-12-30.json` (muestra antigua y nueva,
> antes/después, criterio y lista de sitios), frente a la medición anterior de
> `docs/blood-port/measurements/parity-2026-12-29.json` (**93.70 / 84.71**,
> rama `phase2/vector-fonts`).
>
> Aclaración sobre informes previos: la cifra **94.33 / 88.59** no está
> versionada en ningún commit ni JSON del repositorio; el primer componente
> coincide con la medición actual (**94.34**, diferencia de redondeo) y el
> segundo difiere de **87.41** en 1.18 puntos, por lo que corresponde a un
> binario intermedio distinto, no a una regresión de esta fusión. Tampoco hay
> regresión frente a la referencia versionada del 29-12 (**93.70 / 84.71**):
> la fusión mejora ambos agregados y deja idénticos los 20 sitios held-out.

## Muestra antigua: fixtures del motor (800 px; `showcase` a 1024 px)

| Fixture | Antes (W4) | Ahora | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---:|---|
| `10-flex` | 99.29 | **99.44** | 0.56 % | 0.30 | 800×576 |
| `02-colored-boxes` | 97.07 | **96.98** | 3.02 % | 2.11 | 800×402 |
| `03-nested-lists` | 96.53 | **97.08** | 2.92 % | 2.91 | 800×400 |
| `06-simple-table` | 95.15 | **95.87** | 4.13 % | 4.35 | 800×245 |
| `04-links-and-headings` | 92.24 | **93.03** | 6.97 % | 7.99 | 800×469 |
| `08-blog-page` | 90.99 | **92.31** | 7.69 % | 8.88 | 800×895 |
| `01-simple-article` | 89.80 | **92.10** | 7.90 % | 8.38 | 800×326 |
| `showcase` (complejo) | 25.05 | **87.91** | 12.09 % | 11.82 | 1024×809 |

**Media de los 8 fixtures: 94.34** (antes de W4: **85.76**; rondas anteriores:
93.57 y 93.70). Media sin el fixture complejo: **94.73**.

`showcase` pasó de **25.05 → 61.69 → 73.26 → 80.14 → 86.23 → 87.53 → 85.71 → 87.91**
al integrar `float`/`clear`, `background-image` relativo a la hoja y `@import`,
`var()`, `@media`, `list-style-image`, `<img>` de bloque,
`border-collapse`/`border-spacing`, `th` centrado y, en esta ronda, tamaño UA
de `code`/`pre`/`small`/`big`, `blockquote`, celdas con padding 1 px y
marcadores anidados.

## Muestra antigua: 3 sitios reales (1024 px)

| Sitio | Antes (W4) | Ahora | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---:|---|
| `arch_wiki` | 96.79 | **95.17** | 4.83 % | 6.67 | 1024×3567 |
| `debian_intro` | 87.42 | **85.24** | 14.76 % | 21.68 | 1024×3958 |
| `curl_se` | 54.24 | **81.83** | 18.17 % | 18.01 | 1024×1222 |

**Media de los 3: 87.41** (antes de W4: **79.48**; rondas anteriores: 83.32 y
84.71). `curl_se` sube 10.69 puntos respecto a la medición del 29-12;
`debian_intro` baja 2.52 puntos (deriva de altura de línea en mono, causa #1).

## Muestra nueva (held-out): 20 sitios reales (1024 px)

**Criterio fijado antes de medir** (2026-12-29): todos los `*.html` de
`tests/fixtures/real-sites/` ordenados alfabéticamente, excluidos los 3 legacy
(`arch_wiki`, `debian_intro`, `curl_se`), tomando cada 5.º (índices 0, 5, …, 95)
hasta 20 páginas. Lista y datos en `tools/measure_h5.py` (`EXTENDED_SITES`) y en
el JSON versionado; se reproduce con `python3 tools/measure_h5.py
--extended-only`.

| Sitio | Antes | Ahora | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---:|---|
| `68k_news` | 85.86 | **85.85** | 14.15 % | 17.83 | 1024×6124 |
| `fedora_docs` | 94.41 | **94.83** | 5.17 % | 7.47 | 1024×301 |
| `libsdl_org` | 92.46 | **92.46** | 7.54 % | 10.80 | 1024×749 |
| `nginx_docs` | 93.65 | **93.65** | 6.35 % | 7.47 | 1024×3781 |
| `openbsd_org` | 92.76 | **93.79** | 6.21 % | 7.87 | 1024×1258 |
| `postgres_docs` | 92.09 | **92.14** | 7.86 % | 9.64 | 1024×3085 |
| `rust_async` | 65.63 | **67.95** | 32.05 % | 74.41 | 1024×2077 |
| `rust_miri` | 72.11 | **71.65** | 28.35 % | 68.11 | 1024×1614 |
| `rust_std` | 90.19 | **89.63** | 10.37 % | 15.51 | 1024×10846 |
| `sqlite_atomic` | 78.67 | **78.64** | 21.36 % | 33.05 | 1024×14487 |
| `sqlite_faq` | 79.85 | **80.80** | 19.20 % | 28.38 | 1024×7123 |
| `sqlite_locking` | 77.92 | **77.71** | 22.29 % | 33.99 | 1024×5397 |
| `sqlite_testing` | 79.91 | **79.64** | 20.36 % | 31.25 | 1024×11225 |
| `torproject` | 90.03 | **90.03** | 9.97 % | 14.55 | 1024×2114 |
| `wiki_git` | 88.46 | **88.71** | 11.29 % | 14.20 | 1024×12151 |
| `wiki_jpeg` | 89.52 | **90.21** | 9.79 % | 13.72 | 1024×11466 |
| `wiki_quic_en` | 82.14 | **82.69** | 17.31 % | 22.73 | 1024×12466 |
| `wiki_tls` | 76.79 | **77.60** | 22.40 % | 21.83 | 1024×16384 |
| `wiki_webassembly` | 91.85 | **91.74** | 8.26 % | 10.15 | 1024×4782 |
| `zig_learn` | 89.21 | **89.28** | 10.72 % | 12.34 | 1024×16384 |

**Media de los 20: 85.18 → 85.45** (+0.27). **Peor caso: `rust_async`
65.63 → 67.95** (+2.32; sigue siendo el peor). Suben 10, bajan 7, empatan 3;
las mejoras se concentran en `rust_async`/`rust_miri` (SVG inline pintado y
placeholders de imagen rotos con width/height), `openbsd_org`/`sqlite_faq`
(celdas UA 1 px) y `wiki_git`/`wiki_jpeg`/`wiki_quic_en`/`wiki_tls` (tamaño UA
de `code`/`pre`/`small`, marcadores y padding de tabla). `rust_miri`,
`rust_std`, `sqlite_atomic`/`locking`/`testing` y `wiki_webassembly` bajan
décimas por antialiasing/altura de línea al cambiar el tamaño UA de mono.
`wiki_tls` y `zig_learn` se recortan a 16384 px por el tope `MAX_PIXELS` del
canvas (comportamiento aceptado, no un fallo de medición).

## Estado honesto de la puerta H5

**H5 CERRADO CON RE-ESCOPO (decisión del dueño, 2026-12-24).** La barra
re-escopada **≥ 93 fixtures / ≥ 83 sitios reales** sigue alcanzada en la
muestra antigua con la medición final **94.34 / 87.41**. La barra original
≥ 97 / ≥ 85 no se alcanza por el techo del atlas tipográfico (causa #1). La
muestra nueva held-out es diagnóstica: media **85.45** y peor caso **67.95**;
no se declara ninguna puerta sobre ella.

### Causas restantes (con evidencia)

1. **Rasterizado de texto (impacto global, ~5–10 % en fixtures simples)**:
   `tools/gen_font.py` genera atlas a 16 px desde Liberation Sans/Serif y Noto
   Sans Mono, pero el alpha bitmap de FreeType a 16 px difiere del
   antialiasing vectorial de Skia; las posiciones de tinta divergen dentro de
   cada palabra. Se mitiga con fuentes vectoriales (`font_vector_*.blood`),
   pero el atlas de 16 px sigue siendo el camino por defecto y los tamaños
   intermedios escalan con redondeos propios.
2. **SVG e imágenes rotas (`rust_async` 67.95, `rust_miri` 71.65)**: el CLI
   pinta SVG inline (`paint_inline_svgs`), pero el layout de `<svg>` no reserva
   caja de flujo (se revirtió el atom experimental que empeoraba la altura) y
   las imágenes remotas/rotas sin dimensiones explícitas siguen sin caja.
3. **Tablas wiki y `var(--…)`**: `rowspan`/`colspan` parciales, `@media` y
   line-height fraccionario acumulan deriva vertical en `wiki_quic_en` (82.69),
   `wiki_tls` (77.60) y `sqlite_*` (77–81).
4. **Efectos CSS parciales**: `transform` 2D, `box-shadow` (primera capa),
   `border-radius` por esquina, gradientes lineales y parseo de
   `transition`/`animation`/`@keyframes` están cableados; radial/conic,
   `transform-origin` distinto del centro, múltiples sombras, `inset` y
   animaciones en tiempo real no se pintan todavía.

### Ya cerrado en esta ronda (2026-12-29)

- Sandbox headless: allowlist seccomp incluye `getcwd`/`readlink` (SIGSYS).
- PNG de páginas altas: el alto usado al codificar es el del canvas ya
  recortado por `safe_canvas_dims`.
- CLI headless pinta SVG inline (`agent_outputs.blood`).
- Placeholder de `<img>` rota con `width`/`height` explícitos (borde 1 px
  `#c0c0c0` + icono + alt), padding UA de `td`/`th` a 1 px, marcadores
  `disc → circle → square` por anidamiento y `list-style-type`, tamaños UA de
  `code`/`kbd`/`samp`/`tt`/`pre` (13 px), `small` (13.33 px), `big` (19.2 px) y
  márgenes de `blockquote`/`pre`.
- Efectos: `transform` 2D (matriz + composición offscreen), `box-shadow`,
  `border-radius` por esquina, gradientes lineales (ya existentes) y parseo de
  duraciones/`@keyframes`.
- Fuentes: WOFF2 con tablas sin transformar (Brotli de primera parte) y
  OTF-CFF/Type2 con aplanado de cúbicas; tablas transformadas de WOFF2 se
  rechazan de forma segura.

### Ya cerrado en W7 (no vuelve a aparecer como hueco)

- `<script>` inline ejecutado + `setTimeout`/`setInterval`/`clearTimeout`/
  `clearInterval` + `DOMContentLoaded` (`src/js_timers.blood`, `src/w5_script_host.blood`).
- `background-repeat: space` y `round` (CSS Backgrounds 3 §2.4).
- Caché HTTP y jar de cookies persistidos en `.cruor-data`, y múltiples
  cabeceras `Set-Cookie` por respuesta (`src/http_disk.blood`, `src/nav.blood`).
- Flag CLI `--allow-private-ips` (opt-in, default `false`).

## Fase 4: texto, ajuste de línea y CSS (2026-12-30)

Antes y después medidos con el mismo Chrome sobre la rama que une seguridad y
maquetación.

| Muestra | Antes | Después |
|---|---|---|
| Fixtures | 94.34 | 94.85 |
| 3 sitios | 88.61 | 90.57 |
| 20 sitios | 86.51 | 85.91 |

Peor caso: `sqlite_locking` 75.97 (antes `wiki_tls` 77.61, ahora 77.63).
Tiempo de render, mejor de 5 sobre las 31 páginas: 2.64 s → 2.88 s (+9 %;
máximo por página `sqlite_faq`, 68 → 85 ms).

La bajada de los 20 sitios es real. En las páginas de Wikipedia los márgenes de
listas anidadas inflaban el índice lateral unos 500 px, y ese exceso compensaba
déficits que siguen abiertos; la suma del error de altura sobre las 31 páginas
pasa de 16405 a 17756 px. Los déficits son:

- la altura de línea no usa las métricas de la fuente de reserva de cada
  escritura;
- no hay columnas CSS (referencias);
- cajas de ficha e imágenes más bajas que en Chrome.

Además, los márgenes `em` de la hoja de estilo del agente no escalan con el
`font-size` del elemento, y `@container` sigue aplicándose sin condición.

Ojo con el método: `measure_h5.py` captura Chrome con la altura del PNG de
Cruor, así que su `size` no dice nada de la altura real en Chrome.

## Fase 4 (cierre): texto, tablas y fusión con `next` (2026-12-30)

Medición apareada con el mismo Chrome **159.0.8154.112**, umbral 16 y los
mismos 31 ficheros de las tres muestras. Antes: binario del CI de `next` en
verde, commit `d99cdf12f` (run `52765088685`). Después: `phase4/layout` en
`a768e622a` (run `52784329919`), tras fusionar `next` conservando ambos lados.
Datos crudos: `docs/blood-port/measurements/parity-2026-12-30-phase4.json`.

| Muestra | Antes | Después | Delta |
|---|---:|---:|---:|
| Fixtures (8) | 94.85 | **96.09** | +1.24 |
| 3 sitios | 90.57 | **90.63** | +0.06 |
| 20 sitios | 85.91 | **86.11** | +0.21 |

Peor caso: `sqlite_locking` **75.97 → 76.87** (+0.90). El mayor avance es
`showcase` **88.43 → 97.04** (+8.61) al añadir el `border-spacing` exterior
del modelo de bordes separados (CSS 2.2 §17.5.2.2), seguido de
`04-links-and-headings` **93.61 → 94.92**, `libsdl_org` **92.36 → 94.49**,
`nginx_docs` **92.47 → 93.20** y `wiki_tls` **77.63 → 77.95**. Cuatro páginas
bajan décimas por compensación de deriva vertical ya existente:
`postgres_docs` −0.25, `torproject` −0.20, `wiki_webassembly` −0.05 y
`wiki_jpeg` −0.04; el peor caso global mejora y ninguna muestra empeora.

Tiempo de render (mejor de 5 por página, suma sobre las 31 páginas, medición
intercalada antes/después para eliminar deriva de carga de la máquina):
**2280.6 ms → 1970.5 ms** (−13.6 %; peor página `zig_learn` 611.0 → 521.8 ms).
Tests en CI: **2991/2988 pasados, 0 fallos** (`picked=2991 executed=2991
passed=2991 failed=0`), `check` y gates en verde.

Limitaciones conocidas: JS de los fixtures no ejecutado en `sqlite_*` (menús de
`display:none`), sin fuentes CJK de reserva (`rust_miri`, `rust_async`), y
deriva vertical acumulada en tablas wiki y `line-height` fraccionario.

## Reproducir con el script versionado

```bash
python3 tools/measure_h5.py                       # fixtures + 3 sitios legacy
python3 tools/measure_h5.py --fixtures-only       # solo los 8 fixtures
python3 tools/measure_h5.py --sites-only          # solo los 3 sitios legacy
python3 tools/measure_h5.py --extended-only       # solo los 20 sitios held-out
python3 tools/measure_h5.py --out /tmp/measure-h5 --json report.json
```

Campos de salida por entrada: `changed_pct`, `changed_pixels`, `mean_abs_diff`,
`size`, `threshold`, `parity` (= `100 - changed_pct`). Agregados:
`aggregates.fixtures.mean_parity`, `aggregates.sites.mean_parity` y
`aggregates.extended_sites.mean_parity` (medición final: **94.34**, **87.41** y
**85.45**). El comando sale con código 0 si se produce una medición válida y con
código distinto de 0 (con error claro) si falta el binario de Cruor, Chrome o
algún fichero de entrada.

## Reproducir

```bash
cd blood
./cruor fixtures/10-flex.html /tmp/a.png 800
/opt/google/chrome/chrome --headless=new --no-sandbox --disable-gpu \
  --hide-scrollbars --force-device-scale-factor=1 \
  --window-size=800,$(python3 -c 'from PIL import Image;print(Image.open("/tmp/a.png").height)') \
  --virtual-time-budget=2000 --screenshot=/tmp/b.png \
  file://$PWD/fixtures/10-flex.html
python3 ../tools/visual_parity.py /tmp/b.png /tmp/a.png
```
