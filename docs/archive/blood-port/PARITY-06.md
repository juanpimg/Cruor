# PARITY-06 · Paridad visual de los 15 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`), compilado **una sola vez** con
`./tools/blood1 build -o /tmp/opencode/cruor-parity6` (BLOOD_JOBS=1, 19,0 s,
salida 0). Referencia: Chrome headless (`--headless=new --disable-gpu
--hide-scrollbars --window-size=800,2600`, perfil reutilizado). Nuestro
render: `cruor-parity6 <fixture> out.png 800`. Comparación:
`blood/tools/harness/compare.py --tolerance 8` (redimensiona ambos al tamaño
de la referencia); hojas en `/tmp/opencode/sheets-p6/sheet-<nn>.png`.

Recorte de la captura con PIL: se eliminan las filas finales uniformes que
igualan el color del lienzo (fila inferior). Con esa regla las 15 alturas de
Chrome coinciden **exactamente** con las de PARITY-05: la referencia es la
misma. Ningún render, captura ni comparación agotó su tiempo (15/15 con
código 0, timeout de 60 s por comando).

## Puntuaciones

| # | Fixture | Score | Chrome | Ours | Δ PARITY-05 |
|---|---------|------:|-------:|-----:|------------:|
| 1 | 01-simple-article | 89.1 | 800x327 | 800x324 | +0.1 |
| 2 | 02-colored-boxes | 96.9 | 800x402 | 800x402 | 0 |
| 3 | 03-nested-lists | 96.5 | 800x395 | 800x400 | +0.2 |
| 4 | 04-links-and-headings | 92.9 | 800x466 | 800x469 | +0.4 |
| 5 | 05-nested-divs | 98.9 | 800x304 | 800x304 | +0.1 |
| 6 | 06-simple-table | 90.2 | 800x246 | 800x245 | 0 |
| 7 | 07-inline-formatting | 90.9 | 800x276 | 800x278 | +0.8 |
| 8 | 08-blog-page | 91.5 | 800x901 | 800x895 | -0.1 |
| 9 | 09-inline-block | 90.9 | 800x154 | 800x158 | +2.8 |
| 10 | 10-flex | 99.3 | 800x576 | 800x576 | +0.1 |
| 11 | 11-positioning | 98.1 | 800x280 | 800x280 | +2.9 |
| 12 | 12-percentages | 97.3 | 800x286 | 800x286 | +1.4 |
| 13 | 13-external | 87.3 | 800x160 | 800x156 | +1.2 |
| 14 | 14-data-image | 95.5 | 800x144 | 800x143 | +1.3 |
| 15 | 15-broken-image | 93.0 | 800x98 | 800x103 | +1.0 |

## Media

**93.9/100**, **+0.8** sobre el 93.1 de PARITY-05. Suben 12 fixtures (los
mayores: 11 +2.9, 09 +2.8, 12 +1.4), empatan 2 (02, 06) y baja 1 (08, -0.1).
El delta es indicativo: PARITY-05 se midió con otro build.

Lo mejor: 10 (99.3), 05 (98.9), 11 (98.1). Lo peor: 13 (87.3), 01 (89.1),
06 (90.2). 13 no pierde estructura: el CSS externo se aplica (colores y caja
del `external.css` correctos); su nota la arrastra la tipografía.

## Defectos por categoría

**P0: ninguno.** Ningún fixture pierde contenido ni queda ilegible.

### Tipografía (P1) — afecta a los 15

- **Métricas de las caras del atlas (P1).** Es el residual dominante: cada
  línea de texto se desplaza 1-2 px y su ancho de tinta difiere. Medido:
  08 `h1` 528 vs 527 px (casi igual) pero la línea de autor 288 vs 282 (+6);
  13 párrafo 653 vs 646; 15 líneas 266/277/135 vs 265/275/136 (aquí casi
  iguales). `tools/gen_font.py` → `src/font_data.blood`, `src/font.blood`.
- **Altura de línea por cara (P1).** Alturas de página con signo mezclado:
  03 +5 (395 vs 400), 15 +5 (98 vs 103), 09 +4, 04 +3, 07 +2, 08 -6
  (901 vs 895), 13 -4, 01 -3. No es ya un 19 fijo: las métricas por cara
  siguen sin coincidir con Chrome. `src/font_data.blood`
  (`FONT_LINE_HEIGHT`), `src/font.blood` (`line_height`).
- **Cursiva sintética (P1).** La cursiva es una cizalla de la sans
  (`draw_text_italic`), no una itálica serif real: en 08 la cita mide
  500 vs 503 px (ancho total casi igual) pero las palabras se leen pegadas;
  sonda propia: 8 `a` en cursiva 70 vs 63 px. `src/font.blood`.

### Espacio inline (P1)

- **09: los inline-blocks empiezan en +4, +12 y +15 px** respecto a Chrome
  y la página mide +4 (158 vs 154). El espacio entre cajas no colapsa como
  en Chrome. `src/layout_inline.blood`.
- **`white-space: pre` no se respeta** (sonda, no fixture): con
  `a a`, `a  a`, `a   a` se obtiene 17/17/17 px; Chrome 17/21/25. Los runs de
  espacios se colapsan siempre. `src/layout_inline.blood` (el elemento
  `<pre>` sí funciona: 07 conserva líneas y sangría).

### Cajas e imágenes (P2)

- **`<img>` sin atributos deja 5 px de caja (15):** 103 vs 98; bajo la
  última línea Chrome no pinta nada. `src/layout_image.blood`.
- **14:** la imagen roja difiere 1 px de posición/alto; página 143 vs 144.
  `src/layout_image.blood`.
- **Icono de imagen rota distinto (15):** Chrome dibuja la página rasgada;
  nosotros una caja con un rectángulo verde, y 2 px más baja.
  `src/layout_image.blood`, `src/paint.blood`.
- **06:** tabla 1 px más baja (245 vs 246) y líneas de celda desplazadas.
  `src/layout_table.blood`.

### Pintado (P2)

- **02: el borde `dashed` usa guiones más largos que Chrome** (aprox. el
  doble de periodo, verificado a 3x). El resto de bordes (sólido, `double`)
  coincide. `src/paint.blood`.

## Top 5 arreglos por impacto visual

1. **Avances/métricas de las caras del atlas.** Toca los 15 fixtures; es el
   grueso de la diferencia restante. `tools/gen_font.py` →
   `src/font_data.blood`; `src/font.blood`.
2. **Altura de línea por cara.** Arregla los ±5 px de página de 03, 09, 15,
   04, 07, 08 y 13. `src/font_data.blood` (`FONT_LINE_HEIGHT`),
   `src/font.blood` (`line_height`).
3. **Espacio/colapso entre inline-blocks.** 09 (+2.8 ya, deriva de +15 px) y
   el colapso de espacios con `white-space: pre`. `src/layout_inline.blood`.
4. **Cursiva real en el atlas** en vez de cizalla de la sans. 01, 07, 08.
   `tools/gen_font.py` → `src/font_data.blood`; `src/font.blood`.
5. **Caja del `<img>` sin atributos** (5 px de más en 15). `src/layout_image.blood`.

Después: el patrón de guiones del borde `dashed` (02) y el icono de imagen
rota (15).
