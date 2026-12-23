# PARITY-01 · Paridad visual de los 8 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`) compilado una sola vez con
`tools/blood1 build`. Referencia: Chrome headless (`--headless=new`, 800x1400,
recorte de filas uniformes con PIL). Nuestro render: `/tmp/opencode/cruor-blood
<fixture> out.png 800`. Comparación: `blood/tools/harness/compare.py
--tolerance 8`; hojas lado a lado en `/tmp/opencode/sheets/sheet-<n>.png`.

## Puntuaciones

| # | Fixture | Score | Referencia (Chrome) | Ours |
|---|---------|------:|--------------------:|-----:|
| 1 | 01-simple-article | 87.3 | 800x328 | 800x429 |
| 2 | 02-colored-boxes | 65.6 | 800x403 | 800x462 |
| 3 | 03-nested-lists | 95.2 | 800x396 | 800x418 |
| 4 | 04-links-and-headings | 91.3 | 800x467 | 800x594 |
| 5 | 05-nested-divs | 57.2 | 800x305 | 800x346 |
| 6 | 06-simple-table | 69.2 | 800x247 | 800x122 |
| 7 | 07-inline-formatting | 73.9 | 800x277 | 800x285 |
| 8 | 08-blog-page | 72.9 | 800x888 | 800x904 |

Media: **76.6/100**. El score premia la masa de texto, así que el 95.2 del
fixture 3 oculta que no se dibuja ni un marcador de lista.

## Defectos por categoría

### HTML
- **Tabla aplanada** (06). Esperado: filas/columnas con bordes, `colspan` y
  `rowspan`. Actual: todo el texto en un párrafo inline («Engine milestones Area
  Milestone Done…»). P0. `src/style.blood` (`apply_ua`: `tr` block, `td` inline)
  + `src/layout.blood` (no hay algoritmo de tabla).
- **`pre` inline y espacios colapsados** (07). Esperado: bloque monoespaciado
  con saltos e indentación, fondo y borde. Actual: una sola línea sin caja.
  P1. `src/style.blood` + `src/layout.blood` (`tokenize_text`).
- **`dl`/`dt`/`dd` sin `display`** (03). Esperado: término en su línea y
  definición sangrada. Actual: «Block takes the full width… Inline flows…»
  corrido. P1. `src/style.blood`.
- **`aside` sin `display`** (08). Esperado: bloque con `h3` y lista. Actual:
  inline, y el layout inline aplana `h3`+`ul`+`li` en un solo flujo sin viñetas.
  P1. `src/style.blood` + `src/layout.blood`.
- **Marcadores de lista** (03, 04, 08). Esperado: `•`, `◦`, `▪`, `1.`, `a.`.
  Actual: nada. El marcador usa U+2022, ausente del atlas; `ol` nunca numera y
  `list-style-type` se ignora. P0. `src/layout.blood`, `src/font_data.blood`,
  `src/style.blood`.
- **`q` no genera comillas** (07). P2. `src/style.blood`.

### CSS
- **`font-family` ignorado** (02, 04, 07, 08). Esperado Helvetica/Arial/
  Courier; actual un único atlas. P1. `src/style.blood` (no existe el campo),
  `src/font.blood`.
- **`font-style: italic` ignorado** (01 blockquote, 07 i/em/cite/dfn, 08).
  P1. `src/style.blood`, `src/font.blood`.
- **`font-weight: bold` se parsea pero no se pinta** (todos; títulos, `th`,
  `strong`). P1. `src/paint.blood` + `src/font.blood`.
- **Caja de inline ignorada**: `background`, `border`, `padding`, `margin` en
  `code`/`mark`/`kbd`/`.tag`/`nav a` (07, 08). P1. `src/layout.blood` (el inline
  no genera caja) + `src/paint.blood`.
- **`border-style` ignorado** (02: `dashed` y `double` salen sólidos).
  P2. `src/style.blood`, `src/paint.blood`.
- **`text-transform` y `letter-spacing` ignorados** (04 h5, 08 `.meta`).
  P2. `src/style.blood`.
- **`max-width` + `margin: auto` no centra** (08 `main`): la tarjeta queda
  pegada a la izquierda y más ancha. P1. `src/layout.blood`.
- **Color en `border-left/top/…` no se parsea** (01 blockquote, 08 `.hero`):
  se pinta negro en vez de `#999` / `#b03a2e`. P1. `src/style.blood`
  (`apply_decl`, `parse_color` sobre el shorthand completo).

### Layout
- **Sin colapso de márgenes** (todos; 05 +6 px, 02 +59 px de alto, 01 +53 px de
  contenido). P0. `src/layout.blood` (`y + margin.top`, retorno con
  `margin.bottom`).
- **El tokenizador mete un espacio tras cada token** (07: «bold , strong»,
  «y 2», «span .»; también 03). Esperado: colapsar espacios según el flujo
  inline. P1. `src/layout.blood` (`tokenize_text`/`push_space`).
- **Sin `vertical-align`**: `sup`/`sub` no suben/bajan ni reducen (07). P2.
  `src/layout.blood`.
- **`line-height` se redondea a entero** (24.8 → 24), deriva vertical menor.
  P2. `src/style.blood` (`line_h`).

### Paint
- **Solo se pinta subrayado**: faltan `line-through`, `overline` y los estilos
  UA de `u`/`s`/`del`/`ins` (07). P2. `src/paint.blood`, `src/style.blood`.
- **Fondos/bordes de cajas inline no se pintan** (07, 08; duplicado del punto
  CSS). P1. `src/paint.blood`.
- **Bordes `dashed`/`double` salen sólidos** (02). P2. `src/paint.blood`.

### Font
- **Un solo atlas de 16 px**, sin familias ni caras negrita/cursiva. P1.
  `src/font.blood`, `src/font_data.blood`.
- **Escalado nearest-neighbor pierde trazos de 1 px**: la «H» a 14 px sale sin
  travesaño («TML» en 06) y los anchos difieren de Chrome, cambiando los saltos
  de línea en todos los fixtures. P1. `src/font.blood` (`scaled`, `draw_text`).

## Top-5 arreglos por impacto visual

1. **Tabla real** (06): `display: table/table-row/table-cell`, anchos de columna,
   bordes y `colspan`/`rowspan`.
2. **Colapso de márgenes y `margin: auto`** (01, 02, 04, 05, 08): es el mayor
   desplazamiento vertical y el 57.2 de 05 viene casi solo de 6 px.
3. **Pipeline de estilos inline + caras bold/italic**: aplicar `background`,
   `border`, `padding` y `font-weight/style` en runs inline (01, 07, 08).
4. **Marcadores y `list-style-type`** (03, 04, 08): usar glifos presentes o
   numerar `ol`; variantes anidadas.
5. **Tokenizador de espacios** (07 y todo texto con puntuación tras un inline):
   colapsar el espacio solo cuando existe en la fuente.
