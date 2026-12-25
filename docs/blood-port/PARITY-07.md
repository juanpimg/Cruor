# PARITY-07 · Paridad visual de los 15 fixtures (A y B)

Fecha: 2026-12-23. Motor: Blood (`blood/`), HEAD `e29c2632`. Referencia: Chrome
headless 159.0.8154.112 (`--headless=new --disable-gpu --hide-scrollbars
--window-size=800,2600`, perfil reutilizado). Nuestro render:
`cruor-parity7 <fixture> out.png 800`. Comparación:
`blood/tools/harness/compare.py --tolerance 8` (redimensiona ambos al tamaño
de la referencia). Hojas en `/tmp/opencode/p7/sheets/`.

## Build (P0: HEAD no compila)

`./tools/blood1 build` en `blood/` **falla en la carga** con veinte y pico
`unbound_name` en `src/js_dom_tests2.blood` (p. ej. `base_document` en
331:13 y 344:13). `blood load .` sí pasa: el build excluye los ficheros
`*_tests.blood`, y `js_dom_tests2.blood` (que usa los helpers privados de
`js_dom_tests.blood`) no encaja en ese patrón. Para poder medir se compiló una
copia aislada de HEAD con **solo** ese fichero de test apartado (código de
producción idéntico): un build real, 13,8 s, salida 0, binario de 2,4 MB. Los
intentos anteriores murieron en la carga (0,7 s), sin compilar.

Recorte con PIL: se eliminan las filas finales uniformes que igualan el color del lienzo. Con esa regla las 15 alturas de Chrome coinciden con PARITY-06. Los 15 renders y las 15 capturas terminaron con código 0 (timeout 60 s).

## Puntuaciones

| # | Fixture | A | B | Chrome | Ours crudo→rec. | ΔA vs P06 | ΔB vs P06 |
|---|---------|--:|--:|-------:|----------------:|----------:|----------:|
| 1 | 01-simple-article | 90.2 | 90.8 | 327 | 326→320 | +1.1 | +1.7 |
| 2 | 02-colored-boxes | 97.3 | 97.3 | 402 | 402→402 | +0.4 | +0.4 |
| 3 | 03-nested-lists | 96.8 | 97.0 | 395 | 400→397 | +0.3 | +0.5 |
| 4 | 04-links-and-headings | 93.5 | 93.5 | 466 | 469→469 | +0.6 | +0.6 |
| 5 | 05-nested-divs | 98.9 | 98.9 | 304 | 304→304 | 0 | 0 |
| 6 | 06-simple-table | 90.2 | 90.2 | 246 | 245→245 | 0 | 0 |
| 7 | 07-inline-formatting | 91.6 | 91.9 | 276 | 279→278 | +0.7 | +1.0 |
| 8 | 08-blog-page | 92.0 | 86.2 | 901 | 895→880 | +0.5 | −5.3 |
| 9 | 09-inline-block | 91.3 | 96.3 | 154 | 158→154 | +0.4 | +5.4 |
| 10 | 10-flex | 99.3 | 99.3 | 576 | 576→576 | 0 | 0 |
| 11 | 11-positioning | 98.2 | 98.2 | 280 | 280→280 | +0.1 | +0.1 |
| 12 | 12-percentages | 97.4 | 97.4 | 286 | 286→286 | +0.1 | +0.1 |
| 13 | 13-external | 94.3 | 94.3 | 160 | 160→160 | +7.0 | +7.0 |
| 14 | 14-data-image | 96.0 | 96.0 | 144 | 143→143 | +0.5 | +0.5 |
| 15 | 15-broken-image | 92.9 | 94.2 | 98 | 103→98 | −0.1 | +1.2 |

## Medias

- **A = 94.7** (media de las 15 notas redondeadas): **+0.8** sobre 93.9.
- **B = 94.8**: **+0.9** sobre 93.9.

Solo ΔA es comparable con PARITY-06 (misma metodología). Suben 13 fixtures en A; empatan 05, 06 y 10; baja 15 (−0.1). El mayor salto es 13 (+7.0), por las métricas de fuente, no por la hoja externa (se sigue aplicando). El delta es indicativo: PARITY-06 se midió con otro build.

## A frente a B

- **A (metodología antigua):** el tamaño común es la referencia de Chrome,
  recortada a la última fila con tinta, y nuestra imagen entera (incluida la
  cola de filas uniformes bajo la línea base) se redimensiona a ese tamaño.
  Esa cola es el descenso/interlineado de la última caja de línea: no es
  contenido. Al comprimirla, todo el contenido se desplaza y se penaliza
  estructura correcta.
- **B (contenido):** se recorta nuestra imagen con la misma regla y se
  compara. Elimina solo el artefacto de altura.
- **B no esconde defectos de altura reales.** Si nuestro contenido es de
  verdad más corto, el reescalado es mayor y la nota baja: 08 tiene 880 px de
  contenido frente a 901 de Chrome (−21) y cae de 92.0 a 86.2. 09 sube de
  91.3 a 96.3 porque sus 4 filas de cola eran puro artefacto; 01 y 15 suben
  poco. La columna de alturas hay que leerla junto a B.

## Defectos reales por categoría

**P0 · Build.** HEAD no compila (ver arriba): `src/js_dom_tests2.blood` usa
helpers privados de `src/js_dom_tests.blood`, que el build excluye.

**P1 · Tipografía (afecta a los 15).**
- **Avances de glifo.** En 01 la primera línea de párrafo mide 635 px frente a
  619 (+16) y por eso el salto de línea cae en otra palabra; la línea
  siguiente queda −18. Anchos de tinta: 15 −4 px (291 vs 295), 09 +2.
- **Altura de línea por cara.** Deriva vertical acumulada: en 01 las líneas
  van de −3 a −6 px; alturas recortadas 01 −7, 08 −21, 03 +2, 04 +3, 07 +2,
  06 −1, 14 −1. `tools/gen_font.py` → `src/font_data.blood`, `src/font.blood`.
- **Cursiva.** Ya es un atlas real, pero sus avances aún difieren (08).

**P1 · Espacio inline.**
- **09:** los inline-blocks empiezan desplazados a la derecha (+4 y creciendo)
  y "shrink to fit" es más ancho; el borde derecho del contenido queda +2 px.
- **`white-space: pre`** ya no colapsa (sonda: 2 espacios = 28 px frente a 27
  de Chrome); el defecto de PARITY-06 está corregido, queda 1 px de avance.

**P2 · Cajas e imágenes.**
- **15:** icono de imagen rota distinto (caja con rectángulo verde frente a la
  página rasgada de Chrome) y 4 px más estrecho; el crudo mide 103 y el
  contenido recortado 98 = Chrome.
- **14:** la imagen roja difiere 1 px de posición/alto (143 vs 144).
- **06:** tabla 1 px más baja (245 vs 246), texto de cabecera y celdas
  desplazado 1-2 px, líneas de celda desalineadas (MAE 8.0).
- **02:** el borde `dashed` usa un periodo distinto al de Chrome (guiones más
  largos); el resto de bordes coincide.

## Top 5 arreglos por impacto

1. **Arreglar el build (P0).** Sacar los helpers compartidos de
   `src/js_dom_tests.blood` a un módulo de soporte o renombrar
   `src/js_dom_tests2.blood` para que el build lo excluya.
2. **Avances/métricas de las caras.** Toca los 15. `tools/gen_font.py` →
   `src/font_data.blood`; `src/font.blood`.
3. **Altura de línea y descenso por cara.** Arregla 01, 08, 04, 03, 07.
   `src/font_data.blood` (`FONT_LINE_HEIGHT`), `src/font.blood` (`line_height`).
4. **Espacio y anchura de inline-blocks.** 09. `src/layout_inline.blood`.
5. **Alineación de la tabla.** 06 es la peor nota viva (90.2, MAE 8.0).
   `src/layout_table.blood`.

Después: el icono de imagen rota (15) y el patrón `dashed` (02),
`src/layout_image.blood` y `src/paint.blood`.

## Limitaciones

- Las notas vienen del build de la copia aislada (código de producción idéntico, sin `js_dom_tests2.blood`), porque HEAD no compila.
- B mide contenido con reescalado; con alturas muy dispares (08) mezcla el defecto de altura con la alineación. Se reporta A, B y las alturas juntas.
