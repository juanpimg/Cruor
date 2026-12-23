# PARITY-05 · Paridad visual de los 15 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`), compilado **una sola vez** con
`./tools/blood1 build -o /tmp/opencode/cruor-parity5` (BLOOD_JOBS=1, 11,7 s,
salida 0). Referencia: Chrome headless (`--headless=new --disable-gpu
--hide-scrollbars --window-size=800,2600`, perfil reutilizado, capturas de
800x2600 recortadas con PIL por filas uniformes finales). Nuestro render:
`cruor-parity5 <fixture> out.png 800`. Comparación:
`blood/tools/harness/compare.py --tolerance 8` (redimensiona ambos al tamaño
de la referencia); hojas en `/tmp/opencode/sheets-p5/sheet-<nn>.png`.
Ningún render, captura ni comparación agotó su tiempo: los 15 con código 0
(timeout 60 s por comando). Las 15 alturas de Chrome coinciden exactamente
con las de PARITY-04: la referencia es reproducible.

## Puntuaciones

| # | Fixture | Score | Chrome | Ours | Δ PARITY-04 |
|---|---------|------:|-------:|-----:|------------:|
| 1 | 01-simple-article | 89.0 | 800x327 | 800x325 | +2.5 |
| 2 | 02-colored-boxes | 96.9 | 800x402 | 800x402 | +0.8 |
| 3 | 03-nested-lists | 96.3 | 800x395 | 800x415 | +0.8 |
| 4 | 04-links-and-headings | 92.5 | 800x466 | 800x475 | -0.1 |
| 5 | 05-nested-divs | 98.8 | 800x304 | 800x304 | +0.1 |
| 6 | 06-simple-table | 90.2 | 800x246 | 800x245 | -0.1 |
| 7 | 07-inline-formatting | 90.1 | 800x276 | 800x273 | +0.8 |
| 8 | 08-blog-page | 91.6 | 800x901 | 800x900 | +6.7 |
| 9 | 09-inline-block | 88.1 | 800x154 | 800x161 | +1.9 |
| 10 | 10-flex | 99.2 | 800x576 | 800x576 | +2.7 |
| 11 | 11-positioning | 95.2 | 800x280 | 800x282 | 0 |
| 12 | 12-percentages | 95.9 | 800x286 | 800x286 | 0 |
| 13 | 13-external | 86.1 | 800x160 | 800x159 | 0 |
| 14 | 14-data-image | 94.2 | 800x144 | 800x145 | +1.5 |
| 15 | 15-broken-image | 92.0 | 800x98 | 800x103 | -0.1 |

## Media

**93.1/100**, **+1.2** sobre el 91.9 de PARITY-04. Suben 9 fixtures (los
mayores: 08 +6.7, 10 +2.7, 01 +2.5), bajan 3 (04, 06, 15: -0.1 cada uno) y 3
empatan (11, 12, 13). El delta es indicativo: PARITY-04 se midió con otro
build; la referencia de Chrome sí es idéntica.

## Resuelto desde PARITY-04 (medido)

- **`flex-grow` (10):** la barra `grow` ocupa x 8..791 en ambos, igual que
  `fixed`; el defecto funcional de PARITY-04 ya no se reproduce.
- **`border-style` (02):** el borde `dashed` muestra huecos y el `double` dos
  trazos (verificado en zoom 3x y en la fila y=365: 2 px oscuros en ambos).

## Defectos por categoría

**P0: ninguno.** Ningún fixture pierde contenido ni queda ilegible.

### Tipografía (P1) — afecta a los 15

- **Familia por defecto = sans (P1).** Chrome usa serif (Times → Liberation
  Serif) cuando no hay `font-family`; nosotros Liberation Sans
  (`Style::default` en `src/style.blood`). 13: ancho de tinta del `h1`
  268 vs 227 px (+18%). 14: párrafo 497 vs 442. 15: líneas 284/303/147 vs
  268/279/137. Afecta a 13, 14 y 15 (sin familia declarada).
- **Bold sans = Noto Sans Bold sobre un regular Liberation Sans (P1).**
  `tools/gen_font.py` mezcla caras: el texto en negrita se pinta con avances
  Noto (17% más anchos) aunque el layout reserve los de Liberation. Sonda
  07 (`h2` Arial 32 px): 203 vs 174 px; se reproduce en el fixture (203).
  09: la caja shrink-to-fit "A bold child inside" mide 153 vs 150.
- **Serif de Georgia/serif = Liberation Serif, Chrome usa Noto Serif (P2).**
  Sonda 07 (`h2` serif 24 px): 177 vs 166 (+6,6%). 01: `h1` 418 vs 412.
- **Mono de "Courier New" = Noto Sans Mono, Chrome usa Liberation Mono
  (P2).** 07 dentro del `pre`: línea 2 236 vs 229 px; línea 3 100 vs 96.

### Alturas de línea (P1)

- **`line-height: normal` fijo en 19 px a 16 px** (`FONT_LINE_HEIGHT` en
  `src/font_data.blood`) mientras Chrome usa la métrica de cada cara (~18):
  +1 px por línea. 03: paso de lista 25 vs 24 → página +20 px. 04: 19 vs 18
  → +9. 09: cajas 2 px más altas → +7 de página. 11: +2.

### Espacio en blanco inline (P1)

- **Los nodos de espacio entre inline-blocks no colapsan como en Chrome
  (P1).** 09: las cajas empiezan en x 16/174/324 vs 12/162/309 (deriva
  +4, +12, +15). `src/layout_inline.blood`.

### Imagen (P2)

- **`<img>` sin atributos deja 5 px de caja (15):** página 103 vs 98; bajo la
  última línea (y=97) Chrome no pinta nada y nosotros sí. `src/layout_image.blood`.
- **14:** la imagen roja empieza en y=115 vs 114 (1 px, misma altura 30);
  página 145 vs 144. `src/layout_image.blood`.

### Pre (P2)

- **07: caja `pre` 5 px más arriba** (y=158 vs 163) con la misma altura
  (82 px) y el mismo ancho; solo cambia la posición, arrastrada por las
  alturas de línea anteriores. `src/layout_inline.blood`, `src/font.blood`.

## Top 5 arreglos por impacto visual

1. **Familia por defecto serif.** 13/14/15; el mayor desvío relativo
   (+18%). `src/style.blood` (`Style::default`) y `src/style_ua.blood`.
2. **Atlas bold sans coherente con el regular (Liberation Sans Bold).**
   Todas las negritas (h1-h6, `b`/`strong`, `th`) desbordan el ancho del
   layout un 17%. `tools/gen_font.py` → `src/font_data.blood`; `src/paint.blood`.
3. **Altura de línea normal por cara** en vez del 19 fijo. 03, 04, 09, 11.
   `src/font_data.blood` (`FONT_LINE_HEIGHT`), `src/font.blood` (`line_height`).
4. **Colapso del espacio blanco entre elementos inline.** 09.
   `src/layout_inline.blood`.
5. **Caras por nombre: Noto Serif para Georgia/serif y Liberation Mono para
   "Courier New".** 01, 03, 07, 08. `tools/gen_font.py` →
   `src/font_data.blood`, `src/style_decl.blood` (`family_face`).

Siguiente tras esos: la caja sobrante del `<img>` sin atributos (15) y el
desplazamiento del `pre` (07).
