# H5 — Fidelidad del motor: medición real (2026-12-23)

> Método: se renderiza el mismo fichero con **Cruor** (`./cruor page.html out.png W`)
> y con **Google Chrome headless** (`--headless --disable-gpu --screenshot
> --window-size=W,H --hide-scrollbars`), y se compara píxel a píxel con
> `tools/visual_parity.py` (diferencia máxima por canal > 16 cuenta como píxel
> cambiado). Paridad = `100 - changed_pct`.

## Fixtures del motor (800 px)

| Fixture | Paridad | Cambiado | Media abs | Tamaño |
|---|---:|---:|---:|---|
| `10-flex` | **99.29** | 0.71 % | 0.48 | 800×576 |
| `02-colored-boxes` | **97.07** | 2.93 % | 2.04 | 800×402 |
| `03-nested-lists` | **96.53** | 3.48 % | 3.94 | 800×400 |
| `06-simple-table` | **95.15** | 4.85 % | 5.38 | 800×245 |
| `04-links-and-headings` | **92.24** | 7.76 % | 8.87 | 800×469 |
| `08-blog-page` | **90.99** | 9.01 % | 10.76 | 800×895 |
| `01-simple-article` | **89.80** | 10.20 % | 11.90 | 800×326 |
| `showcase` (complejo) | **25.05** | 74.95 % | 103.59 | 1024×768 |

**Media de los 8 fixtures: 85.76.**
Media sin el fixture complejo: **94.44**.

## Sitios reales (1024×768)

| Sitio | Paridad | Cambiado | Media abs |
|---|---:|---:|---:|
| `arch_wiki` | **96.79** | 3.21 % | 4.00 |
| `debian_intro` | **87.42** | 12.58 % | 17.50 |
| `curl_se` | **54.24** | 45.76 % | 72.10 |

**Media de los 3: 79.48.**

## Diagnóstico honesto

- El motor acierta en **layouts simples y medios** (90–99 %).
- **`showcase` está roto** (25 %): fondo del `hero` sangra sobre todo el
  documento, las tarjetas flotantes se solapan y la media query no se aplica.
  Es un fallo real de layout/paint, no de medición.
- **`curl_se` está roto** (54 %): probablemente fuentes y `@media`.
- El objetivo del plan era 97+ en fixtures y 85+ en sitios reales: **no se
  cumple**; los fixtures están a 94.4 de media (sin el complejo) y los sitios a
  79.5.

## Qué falta para cerrar H5

1. **`showcase`**: aislar el sangrado del fondo del `hero` (posición de la caja
   que pinta el `background-image` a tamaño completo) y el solape de tarjetas
   (probablemente `float`/`position` dentro de un contenedor sin altura).
2. **`curl_se`**: comparar tipografías (el fallback de fuentes cambia el ancho
   de línea y desplaza todo el layout).
3. **Media queries**: el fixture `showcase` documenta "media queries" y la
   versión de Cruor no aplica la regla de ancho, lo que sugiere un fallo en
   `@media` sobre el viewport de 1024.
4. **Fuentes del sistema**: sin descubrimiento de fuentes, todo cae al fallback
   calibrado; la paridad de texto depende de ello.

## Reproducir

```bash
cd blood
./cruor fixtures/10-flex.html /tmp/a.png 800
google-chrome-stable --headless --disable-gpu --screenshot=/tmp/b.png \
  --window-size=800,900 --hide-scrollbars file://$PWD/fixtures/10-flex.html
python3 ../tools/visual_parity.py /tmp/b.png /tmp/a.png
```
