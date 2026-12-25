# PARITY-02 · Paridad visual de los 12 fixtures

Fecha: 2026-12-23. Motor: Blood (`blood/`), compilado una sola vez con
`tools/blood1 build` (binario `/tmp/opencode/cruor-parity2`). Referencia: Chrome
headless (`--headless=new`, ventana 800x2600, recorte de filas uniformes con
PIL). Nuestro render: `cruor-parity2 <fixture> out.png 800`. Comparación:
`blood/tools/harness/compare.py --tolerance 8`; hojas lado a lado en
`/tmp/opencode/sheets-p2/sheet-<n>.png`. Ningún render ni captura agotó su
tiempo.

## Puntuaciones

| # | Fixture | Score | Chrome | Ours |
|---|---------|------:|-------:|-----:|
| 1 | 01-simple-article | 86.5 | 800x327 | 800x373 |
| 2 | 02-colored-boxes | 96.1 | 800x402 | 800x402 |
| 3 | 03-nested-lists | 95.5 | 800x395 | 800x415 |
| 4 | 04-links-and-headings | 90.3 | 800x466 | 800x494 |
| 5 | 05-nested-divs | 98.5 | 800x304 | 800x304 |
| 6 | 06-simple-table | 87.0 | 800x246 | 800x247 |
| 7 | 07-inline-formatting | 89.2 | 800x276 | 800x273 |
| 8 | 08-blog-page | 82.6 | 800x901 | 800x978 |
| 9 | 09-inline-block | 84.7 | 800x154 | 800x153 |
| 10 | 10-flex | 96.5 | 800x576 | 800x576 |
| 11 | 11-positioning | 94.6 | 800x280 | 800x282 |
| 12 | 12-percentages | 95.5 | 800x286 | 800x286 |

## Media

**91.4/100** sobre 12 fixtures: **+14.8** respecto al 76.6 de PARITY-01. Sobre
los 8 fixtures que ya medía PARITY-01 la media es **90.7** (**+14.1**). La
comparación no es exacta: PARITY-01 midió 8 fixtures con otro build del motor, y
el score premia la masa de texto (un 98.5 de 05 puede ocultar desplazamientos
horizontales pequeños).

## Defectos por categoría

Prioridad: **P0** rompe la legibilidad o el contenido; **P1** desviación visible
que cambia el layout; **P2** pulido.

### Font (P0/P1/P2)

- **Glifos finos desaparecen al escalar** (P0). El atlas mide 16 px y el
  escalado es nearest-neighbor: a 14–15 px la coma queda en 1 px y la `H` pierde
  el travesaño (08 «Home» → «lome», 06 «HTML» → «IITML»). 12/12 fixtures.
  `src/font.blood` (`scaled`, `draw_text`).
- **Una sola familia tipográfica** (P1). `font-family` no existe en `Style`: 01
  (`h1` Georgia serif) sale sans negrita, 07 (`pre`/`code` Courier) no es
  monoespaciado, 08 mezcla Georgia y Arial y sale igual. No hay caras reales de
  negrita/cursiva por familia. `src/font.blood`, `src/font_data.blood`,
  `src/style.blood`, `src/style_decl.blood`.
- **Métricas de avance distintas de Chrome** (P1). Cambian los saltos de línea y
  la altura: 01 +46 px, 04 +28 px, 08 +77 px, 03 +20 px (con el mismo ancho de
  800). `src/font.blood`, `src/font_data.blood`.
- **Cursiva sintética** (P2). `draw_text_italic` inclina la romana; formas y
  anchos no coinciden con la itálica real (01 blockquote, 07 `i`/`em`).
  `src/font.blood`.

### Estilos / UA (P1/P2)

- **`th` sin negrita** (P1). Chrome la aplica por UA; en 06 «Area», «Milestone»…
  salen en peso normal. `src/style_ua.blood` (`apply_ua`).
- **`q` no genera comillas** (P2). El dump de 07 no produce tokens de comillas
  alrededor de «a short quote». `src/style_ua.blood`.
- **`text-transform` y `letter-spacing` ignorados** (P2). 04 `h5`: «Fifth
  level» en vez de «FIFTH LEVEL»; 08 `.meta` sin mayúsculas ni espaciado.
  `src/style.blood`, `src/style_decl.blood`.
- **`border-style` ignorado** (P2). 02: `dashed` y `double` salen sólidos
  (`style_decl` conserva ancho y color; `paint` solo dibuja sólido).
  `src/style_decl.blood`, `src/paint.blood`.

### Layout (P1/P2)

- **Tabla sin `border-collapse`** (P1). 06: doble borde por celda y filetes
  interiores, anchos de columna distintos a Chrome (la fila «Parsing» es más
  alta). `src/layout_table.blood`.
- **Caja de inline incompleta** (P1). 07/08: `code` pinta fondo pero sin
  `padding`; `kbd` y `.tag` no reproducen borde + padding. `src/layout_inline.blood`
  (`finish_line`), `src/paint.blood`.
- **`inline-block` más grande que Chrome** (P1). 09: las cajas «shrink to fit»,
  «fixed 120» y «A bold child inside» miden y se colocan distinto.
  `src/layout_inline.blood` (`inline_block_metrics`).
- **Listas con sangría y espaciado mayores** (P2). 03: marcadores ya correctos
  (`•`, `◦`, `▪`, `1.`, `a.`) pero +20 px de alto y anidado más a la derecha.
  `src/layout_block.blood`.
- **Flex reparte distinto** (P2). 10: el alto coincide; los anchos de las cajas
  `grow`/`fixed` y su posición no. `src/layout_flex.blood`.

### Paint (P2)

- **Bordes `dashed`/`double` sólidos** (duplicado del punto CSS). 02.
  `src/paint.blood` (`paint_borders`).

## Top-5 arreglos por impacto visual

1. **Familias y caras reales** (serif/sans/mono, negrita, itálica): afecta a los
   12 fixtures; es la diferencia más grande de forma de letra (01, 07, 08).
   `src/font.blood`, `src/font_data.blood`, `src/style.blood`.
2. **Escalado de glifos y métricas como Chrome**: elimina comas y travesaños
   perdidos y los saltos de línea distintos (01, 03, 04, 08).
   `src/font.blood`, `src/font_data.blood`.
3. **Tabla: `border-collapse`, `th` negrita y anchos de columna**: 06 (87.0).
   `src/layout_table.blood`, `src/style_ua.blood`.
4. **Caja de inline completa (padding/borde/fondo) y medida del `inline-block`**:
   07, 08, 09. `src/layout_inline.blood`, `src/paint.blood`.
5. **`text-transform` + `letter-spacing`**: 04 y 08. `src/style.blood`,
   `src/style_decl.blood`.

## Limitaciones conocidas

- La media mezcla 12 fixtures con la de PARITY-01 (8): el delta +14.8 no aísla
  la mejora del motor de la ampliación del conjunto.
- Chrome se recorta por filas uniformes; una diferencia de 1 px de borde en el
  recorte no es significativa (06: 246 vs 247).
