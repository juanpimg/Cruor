# PARITY-04 · Paridad visual de los 15 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`), compilado **una sola vez** con
`./tools/blood1 build -o /tmp/opencode/cruor-parity4` (BLOOD_JOBS=1, 19 s,
salida 0). Referencia: Chrome headless (`--headless=new --disable-gpu
--hide-scrollbars --window-size=800,2600`, perfil reutilizado, capturas de
800x2600 recortadas con PIL por filas uniformes finales). Nuestro render:
`cruor-parity4 <fixture> out.png 800`. Comparación:
`blood/tools/harness/compare.py --tolerance 8` (redimensiona ambos al tamaño
de la referencia); hojas en `/tmp/opencode/sheets-p4/sheet-<nn>.png`.
Ningún render, captura ni comparación agotó su tiempo: los 15 con código 0
(timeout 60 s por comando).

## Puntuaciones

| # | Fixture | Score | Chrome | Ours | Δ alto |
|---|---------|------:|-------:|-----:|-------:|
| 1 | 01-simple-article | 86.5 | 800x327 | 800x373 | +46 |
| 2 | 02-colored-boxes | 96.1 | 800x402 | 800x402 | 0 |
| 3 | 03-nested-lists | 95.5 | 800x395 | 800x415 | +20 |
| 4 | 04-links-and-headings | 92.6 | 800x466 | 800x475 | +9 |
| 5 | 05-nested-divs | 98.7 | 800x304 | 800x304 | 0 |
| 6 | 06-simple-table | 90.3 | 800x246 | 800x245 | -1 |
| 7 | 07-inline-formatting | 89.3 | 800x276 | 800x273 | -3 |
| 8 | 08-blog-page | 84.9 | 800x901 | 800x952 | +51 |
| 9 | 09-inline-block | 86.2 | 800x154 | 800x153 | -1 |
| 10 | 10-flex | 96.5 | 800x576 | 800x576 | 0 |
| 11 | 11-positioning | 95.2 | 800x280 | 800x282 | +2 |
| 12 | 12-percentages | 95.9 | 800x286 | 800x286 | 0 |
| 13 | 13-external | 86.1 | 800x160 | 800x159 | -1 |
| 14 | 14-data-image | 92.7 | 800x144 | 800x129 | -15 |
| 15 | 15-broken-image | 92.1 | 800x98 | 800x103 | +5 |

## Media

**91.9/100**, **+1.5** sobre el 90.4 de PARITY-03. Suben los 15 fixtures
(+0.1 a +6.0; los mayores: 13-external +6.0, 06 +3.4, 08 +2.8, 04 +2.5). El
delta es indicativo: PARITY-03 se midió con otro build y las alturas de
nuestro render cambian (08: 978 → 952; 04: 494 → 475; 13: 178 → 159), así que
la mejora es del motor, no solo del método. La referencia es reproducible:
las 15 alturas de Chrome coinciden con las de PARITY-03.

## Defectos por categoría

**P0: ninguno.** Ningún fixture pierde contenido ni queda ilegible.

### Tipografía (P1) — afecta a los 15

- **Avances más anchos que Chrome (P1).** Ancho de tinta del `h1`: 01
  412 → 482 px (+17%); 13 227 → 266 px (+17%). Consecuencia: saltos de línea
  antes (08 parte su `h1` en dos líneas) y páginas más altas (01 +46, 08 +51,
  03 +20). `src/font_data.blood`, `src/font.blood`.
- **Glifos más gruesos (P1).** El texto sale más pesado en los 15; la franja
  de diferencia está dominada por el borde de cada glifo. `src/font.blood`.

### Flex (P1)

- **`flex-grow` no reparte el espacio libre** (10). Chrome: el ítem `grow`
  ocupa x 8..693; nosotros x 8..77. `fixed` mide igual en ambos (702..791).
  El score alto (96.5) esconde el fallo porque la banda es fina.
  `src/layout_flex.blood`.

### Bordes (P1)

- **`border-style` se ignora** (02): `dashed` sale sólido y `double` como un
  único trazo grueso (verificado con zoom 3x). `src/paint.blood`; el estilo
  debe viajar desde `src/style.blood`.

### Layout de bloque e imagen (P1)

- **Margen de `p` antes de una imagen inline** (14): la imagen roja empieza en
  y=114 en Chrome y y=99 en nosotros; la página mide 144 vs 129.
  `src/layout_block.blood`, `src/layout_image.blood`.

### Inline y `pre` (P2)

- **Bloque `pre` desplazado 5 px** (07): caja gris y=159 nuestra vs 164 en
  Chrome; la caja mide lo mismo (80 px), solo cambia la posición.
  `src/layout_inline.blood`, `src/font.blood`.
- **Cajas shrink-to-fit más anchas** por las métricas (09).
  `src/layout_inline.blood`.

### Imagen rota (P2)

- **Altura de más al final** (15): 103 vs 98; bajo la última línea visible
  quedan 5 px de caja del `<img>` sin atributos, donde Chrome no pinta nada.
  `src/layout_image.blood`.

### Listas (P2)

- **Marcador 3 px a la derecha** (03): x=47 vs 44; el texto coincide
  (x=61-62). `src/layout_block.blood`.

## Top 5 arreglos por impacto visual

1. **Avances por cara compatibles con Chrome.** 15/15 y explica casi todas
   las diferencias de altura. `src/font_data.blood` (+ `src/font.blood`).
2. **Peso y forma del glifo.** 15/15. `src/font.blood`.
3. **`flex-grow`.** 10, fallo funcional. `src/layout_flex.blood`.
4. **Bordes reales (`dashed`/`double`).** 02 y toda caja con borde.
   `src/paint.blood` (+ `src/style.blood`).
5. **Margen de bloque antes de contenido inline.** 14 (15 px) y de rebote
   01/08. `src/layout_block.blood`.

Siguiente tras esos: el desplazamiento del `pre` (07) y la caja sobrante de la
imagen sin atributos (15).
