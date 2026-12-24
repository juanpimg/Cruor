# H5 — Fidelidad del motor: medición real (2026-12-24, tras W4/W5)

> Método: `python3 /tmp/opencode/measure_h5.py`. Se renderiza el mismo fichero
> con **Cruor** (`./cruor page.html out.png W`) y con **Google Chrome headless**
> (`/opt/google/chrome/chrome --headless=new --no-sandbox --disable-gpu
> --hide-scrollbars --force-device-scale-factor=1 --window-size=W,H
> --virtual-time-budget=2000 --screenshot=...`), usando **la altura exacta del
> PNG de Cruor** para Chrome. Se compara píxel a píxel con
> `tools/visual_parity.py` (diferencia máxima por canal > 16 cuenta como píxel
> cambiado). Paridad = `100 - changed_pct`.

## Fixtures del motor (800 px; `showcase` a 1024 px)

| Fixture | Paridad | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---|
| `10-flex` | **99.29** | 0.71 % | 0.48 | 800×576 |
| `02-colored-boxes` | **97.07** | 2.93 % | 2.04 | 800×402 |
| `03-nested-lists` | **96.52** | 3.48 % | 3.94 | 800×400 |
| `06-simple-table` | **95.15** | 4.85 % | 5.38 | 800×245 |
| `04-links-and-headings` | **92.24** | 7.76 % | 8.87 | 800×469 |
| `08-blog-page` | **90.99** | 9.01 % | 10.76 | 800×895 |
| `01-simple-article` | **89.80** | 10.20 % | 11.90 | 800×326 |
| `showcase` (complejo) | **61.69** | 38.31 % | 34.08 | 1024×787 |

**Media de los 8 fixtures: 90.34** (antes de W4/W5: **85.76**).
Media sin el fixture complejo: **94.44** (sin cambios).
`showcase` subió de **25.05** a **61.69** (+36.64 puntos) tras integrar
`float`, `background-image`/gradientes, `var()`, `@media` y fuentes.

## Sitios reales (1024 px)

| Sitio | Paridad | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---|
| `arch_wiki` | **95.62** | 4.38 % | 5.51 | 1024×3447 |
| `debian_intro` | **83.33** | 16.67 % | 24.12 | 1024×3899 |
| `curl_se` | **61.66** | 38.34 % | 66.78 | 1024×2654 |

**Media de los 3: 80.20** (antes de W4/W5: **79.48**). `curl_se` subió de
**54.24** a **61.66**; `arch_wiki` bajó de 96.79 a 95.62 y `debian_intro` de
87.42 a 83.33 al cambiar la altura de Chrome a la altura exacta de Cruor y al
habilitar `<script>` en el pipeline.

## Estado honesto de la puerta H5

**La barra de H5 (fixtures ≥ 97 y sitios reales ≥ 85) sigue ABIERTA.** La
medición actual es **90.34 / 80.20**; ni la media de los 8 fixtures ni la de
los 3 sitios reales alcanza el umbral, y el fixture complejo (`61.69`) y
`curl_se` (`61.66`) siguen muy por debajo. No se publica ningún «PASS» de H5.

### Causas restantes (ordenadas por impacto)

1. **Fuentes y descubrimiento del sistema**: no hay discovery de fuentes del
   sistema; todo cae al fallback calibrado, lo que cambia el ancho de línea y
   desplaza el layout de textos largos (`curl_se`, `debian_intro`,
   `01-simple-article`).
2. **Fidelidad del `hero`/gradientes de `showcase`**: el fondo gradiente del
   `hero` y la composición de capas de fondo aún no coinciden con Chrome
   (residual de 38.31 % de píxeles cambiados); revisar la caja que pinta
   `background-image`, `background-size` y `background-position`, además de
   `background-repeat: space/round`, que falta.
3. **`<script>` ya se ejecuta, pero sin temporizadores ni `DOMContentLoaded`**:
   W5 conectó `js.run_scripts` durante la navegación, aunque el motor todavía
   no expone `setTimeout`/`setInterval` ni dispara `DOMContentLoaded`; los
   scripts dependientes de eventos o timers no modifican el DOM como en Chrome.
4. **`background-repeat: space/round`**: sin soporte, los tiles de fondo
   divergen en los casos que lo usan.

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
