# PARITY-03 · Paridad visual de los 15 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`), compilado una sola vez con
`tools/blood1 build` (BLOOD_JOBS=1, binario `/tmp/opencode/cruor-parity3`).
Referencia: Chrome headless (`--headless=new`, ventana 800x2600, recorte de
filas uniformes finales con PIL). Nuestro render: `cruor-parity3 <fixture>
out.png 800`. Comparación: `blood/tools/harness/compare.py --tolerance 8`;
hojas lado a lado en `/tmp/opencode/sheets-p3/sheet-<n>.png`. Ningún render ni
captura agotó su tiempo (timeout 60 s por comando, todos salieron con 0).

## Puntuaciones

| # | Fixture | Score | Chrome | Ours |
|---|---------|------:|-------:|-----:|
| 1 | 01-simple-article | 85.6 | 800x327 | 800x373 |
| 2 | 02-colored-boxes | 96.0 | 800x402 | 800x402 |
| 3 | 03-nested-lists | 95.1 | 800x395 | 800x415 |
| 4 | 04-links-and-headings | 90.1 | 800x466 | 800x494 |
| 5 | 05-nested-divs | 98.5 | 800x304 | 800x304 |
| 6 | 06-simple-table | 86.9 | 800x246 | 800x247 |
| 7 | 07-inline-formatting | 88.7 | 800x276 | 800x273 |
| 8 | 08-blog-page | 82.1 | 800x901 | 800x978 |
| 9 | 09-inline-block | 84.2 | 800x154 | 800x153 |
| 10 | 10-flex | 96.3 | 800x576 | 800x576 |
| 11 | 11-positioning | 94.3 | 800x280 | 800x282 |
| 12 | 12-percentages | 95.4 | 800x286 | 800x286 |
| 13 | 13-external | 80.1 | 800x160 | 800x178 |
| 14 | 14-data-image | 92.3 | 800x144 | 800x129 |
| 15 | 15-broken-image | 89.7 | 800x98 | 800x103 |

## Media

**90.4/100** sobre 15 fixtures: **-1.0** respecto al 91.4 de PARITY-02. La
comparación no es exacta: PARITY-02 midió 12 fixtures con otro build del motor.
Sobre esos mismos 12 la media aquí es **91.1** (**-0.3**), y los tres fixtures
nuevos son los que bajan la media: 13 (80.1), 15 (89.7) y 14 (92.3). El orden de
magnitud se reproduce fixture a fixture (±0.9), así que la caída es de los
nuevos casos, no una regresión global (los 12 comunes quedan entre -0.9 y 0.0
por fixture). El score premia la masa de texto: 05 (98.5) puede ocultar
desplazamientos de 1 px.

## Defectos por categoría

**P0: ninguno.** Ningún fixture pierde contenido ni queda ilegible.

### Tipografía (P1/P2) — afecta a los 15

- **Avances más anchos que Chrome** (P1). Medido sobre el ancho de tinta del
  `h1`: 04 (Arial) 240 → 270 px (+12.5%); 13 (serif por defecto) 225 → 300 px
  (+33%). Nuestras caras son DejaVu; Chrome resuelve Arial/serif a las
  métricas de Liberation. Consecuencia: saltos de línea antes y páginas más
  altas (01 +46, 03 +20, 04 +28, 08 +77, 13 +18 px; 08 parte su `h1` en dos
  líneas). `src/font_data.blood`, `src/font.blood`.
- **Glifos más gruesos y de mayor altura de x** (P1). El texto sale más
  pesado que la referencia en los 15; la diferencia de las hojas está
  dominada por el borde de cada glifo. `src/font.blood`.
- **Monoespaciada más ancha** (P1). `code`/`pre` ocupan más (07, 01).
  `src/font_data.blood`.
- **Cursiva sintética** (P2). `em`/`i` son la romana inclinada (01, 07).
  `src/font.blood`.
- **Interlineado de `pre`** (P2). 07 queda 3 px más bajo que Chrome.
  `src/font.blood`, `src/layout_inline.blood`.

### Bordes (P1)

- **`border-style` se ignora**: todo se pinta sólido. En 02 el borde
  `dashed` sale continuo y el `double` sale como un borde grueso único
  (`src/paint.blood`; el estilo debe viajar en `src/style.blood`).
- **`border-collapse: collapse` no se aplica** (06). Cada celda pinta su
  borde con separación: líneas dobles y celdas encajadas en vez de una
  cuadrícula única (`src/layout_table.blood`, `src/paint.blood`).

### Layout (P1/P2)

- **Margen inferior de `p` no aplicado antes de un `img` inline** (P1). En
  14 la imagen queda 15 px más arriba (borde superior y=99 vs 114) y la
  página mide 129 vs 144. `src/layout_block.blood`.
- **Anchos de columna de tabla**: 06 da columnas 91/115/74/72/167 px en
  Chrome frente a un reparto distinto en el nuestro, y «Parsing» parte en
  dos líneas. `src/layout_table.blood`.
- **Anchos shrink-to-fit**: las cajas `inline-block` automáticas de 09 son
  más anchas por las métricas (84.2). `src/layout_inline.blood`.

### Imágenes (P1/P2)

- **Placeholder de imagen rota** (P1). Chrome dibuja el icono de imagen rota
  junto al `alt`; nosotros, una caja con borde y el texto dentro, y un `<img>`
  sin atributos dibuja caja donde Chrome no pinta nada (15). La imagen data
  URI de 14 sí acierta el tamaño intrínseco: 60x30 en ambos.
  `src/layout_image.blood`.

## Top 5 arreglos por impacto visual

1. **Avances por cara compatibles con Chrome** (Liberation en lugar de
   DejaVu). Afecta a 15/15 y explica casi todas las diferencias de altura.
   `src/font_data.blood` (+ `src/font.blood`).
2. **Peso y forma del glifo** (menos engrosado, altura de x correcta).
   15/15. `src/font.blood`.
3. **Bordes reales**: `border-style` (dashed/dotted/double) y
   `border-collapse`. 02, 06 y cualquier caja con borde.
   `src/paint.blood` (+ `src/layout_table.blood`, `src/style.blood`).
4. **Márgenes de bloque antes de contenido inline**. 14, y de rebote 01/08.
   `src/layout_block.blood`.
5. **Reparto de anchos de la tabla automática**. 06. `src/layout_table.blood`.

Siguiente: el placeholder de imagen rota (15), `src/layout_image.blood`.
