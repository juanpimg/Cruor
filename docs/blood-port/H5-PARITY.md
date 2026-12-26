# H5 — Fidelidad del motor: medición real (2026-12-24, tras W4/W5/W7/W8)

> Método: `python3 /tmp/opencode/measure_h5.py`. Se renderiza el mismo fichero
> con **Cruor** (`./cruor page.html out.png W`) y con **Google Chrome headless**
> (`/opt/google/chrome/chrome --headless=new --no-sandbox --disable-gpu
> --hide-scrollbars --force-device-scale-factor=1 --window-size=W,H
> --virtual-time-budget=2000 --screenshot=...`), usando **la altura exacta del
> PNG de Cruor** para Chrome. Se compara píxel a píxel con
> `tools/visual_parity.py` (diferencia máxima por canal > 16 cuenta como píxel
> cambiado). Paridad = `100 - changed_pct`.

## Fixtures del motor (800 px; `showcase` a 1024 px)

| Fixture | Antes | Ahora | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---:|---|
| `10-flex` | 99.29 | **99.29** | 0.71 % | 0.48 | 800×576 |
| `02-colored-boxes` | 97.07 | **97.07** | 2.93 % | 2.04 | 800×402 |
| `03-nested-lists` | 96.53 | **96.52** | 3.48 % | 3.94 | 800×400 |
| `06-simple-table` | 95.15 | **95.15** | 4.85 % | 5.38 | 800×245 |
| `04-links-and-headings` | 92.24 | **92.24** | 7.76 % | 8.87 | 800×469 |
| `08-blog-page` | 90.99 | **90.99** | 9.01 % | 10.76 | 800×895 |
| `01-simple-article` | 89.80 | **89.80** | 10.20 % | 11.90 | 800×326 |
| `showcase` (complejo) | 25.05 | **87.53** | 12.47 % | 12.41 | 1024×809 |

**Media de los 8 fixtures: 93.57** (antes de W4: **85.76**).
Media sin el fixture complejo: **94.44** (sin cambios).

`showcase` pasó de **25.05 → 61.69 → 73.26 → 80.14 → 86.23 → 87.53** al integrar:
`float`/`clear`, `background-image` con resolución relativa a la hoja de estilos
y `@import`, `var()`, `@media`, `list-style-image`, `<img>` en flujo de bloque,
`border-collapse`/`border-spacing` y `th` centrado.

## Sitios reales (1024 px)

| Sitio | Antes | Ahora | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---:|---|
| `arch_wiki` | 96.79 | **95.62** | 4.38 % | 5.51 | 1024×3447 |
| `debian_intro` | 87.42 | **83.33** | 16.67 % | 24.12 | 1024×3899 |
| `curl_se` | 54.24 | **71.00** | 29.00 % | 29.27 | 1024×1207 |

**Media de los 3: 83.32** (antes de W4: **79.48**).

## Estado honesto de la puerta H5

**H5 CERRADO CON RE-ESCOPO (decisión del dueño, 2026-12-24).** La barra
re-escopada **≥ 93 fixtures / ≥ 83 sitios reales** está alcanzada con la
medición final **93.57 / 83.32**. La barra original ≥ 97 / ≥ 85 no se alcanza
por el techo medido del atlas tipográfico (causa #1 abajo); no se publica
ningún «PASS» de 97/85.

### Causas restantes (con evidencia)

1. **Rasterizado de texto (impacto global, ~5–10 % en los 7 fixtures simples)**:
   `tools/gen_font.py` ya genera los atlas a 16 px desde las mismas fuentes que
   resuelve Chrome en este sistema (Liberation Sans/Serif, Noto Sans Mono), pero
   el alpha bitmap de FreeType a 16 px es ~13 % más denso y no coincide con el
   antialiasing vectorial de Skia: las posiciones de tinta divergen progresivamente
   dentro de cada palabra. No se puede cerrar sin un rasterizador vectorial por
   tamaño (o por pares de adelantos con subpíxeles), fuera del veto de
   dependencias de `AGENTS.md`.
2. **Alineación fina de `curl_se` (71.00)**: tras cerrar `<details>` colapsado
   (WHATWG HTML §4.11.1) y `@media (prefers-color-scheme: dark)` (Chrome headless
   usa esquema claro), la estructura de dos columnas y la tabla ya coinciden;
   queda el ajuste de filas/palabras (~29 % de píxeles) dominado por la causa #1
   y por el triángulo de `<summary>`, aún no pintado.
3. **Deriva vertical residual en `showcase` (~4 px al pie)**: tras corregir
   `border-spacing`, patrón, `list-style-image` y `<img>` de bloque, el texto
   escalado desde 16 px a 13/18/20/30 px acumula una pequeña diferencia de altura de
   línea; es la misma causa #1.

### Ya cerrado en W7 (no vuelve a aparecer como hueco)

- `<script>` inline ejecutado + `setTimeout`/`setInterval`/`clearTimeout`/
  `clearInterval` + `DOMContentLoaded` (`src/js_timers.blood`, `src/w5_script_host.blood`).
- `background-repeat: space` y `round` (CSS Backgrounds 3 §2.4).
- Caché HTTP y jar de cookies persistidos en `.cruor-data`, y múltiples
  cabeceras `Set-Cookie` por respuesta (`src/http_disk.blood`, `src/nav.blood`).
- Flag CLI `--allow-private-ips` (opt-in, default `false`).

## Reproducir con el script versionado

```bash
python3 tools/measure_h5.py                       # fixtures + sitios reales
python3 tools/measure_h5.py --fixtures-only       # solo los 8 fixtures
python3 tools/measure_h5.py --sites-only          # solo los 3 sitios reales
python3 tools/measure_h5.py --out /tmp/measure-h5 --json report.json
```

Campos de salida por entrada: `changed_pct`, `changed_pixels`, `mean_abs_diff`,
`size`, `threshold`, `parity` (= `100 - changed_pct`). Agregados:
`aggregates.fixtures.mean_parity` y `aggregates.sites.mean_parity`
(medición válida actual: **93.57** y **83.32**). El comando sale con código 0
si se produce una medición válida y con código distinto de 0 (con error claro)
si falta el binario de Cruor, Chrome o algún fichero de entrada.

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
