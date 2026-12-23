# REAL-SITES-01 · Seis páginas reales

Fecha: 2026-12-23. Motor Blood compilado una sola vez
(`blood/tools/blood1 build -o /tmp/opencode/cruor-real`). Referencia: Chrome
headless (`--headless=new`, `--window-size=800,2400`, recorte de filas uniformes
con PIL). Nuestro render: `/tmp/opencode/cruor-real <fichero> ours.png 800`
(página completa). Comparación: `blood/tools/harness/compare.py` por defecto
(tolerancia 10); hojas en `/tmp/opencode/real/sheet-<n>.png`.

Aviso de método: Chrome se limita a la ventana de 2400 px mientras nuestro PNG es
la página entera, así que `compare.py` reescala nuestro render a la altura de
Chrome. El score pesa la masa de píxeles: una página casi toda blanca o negra
puntúa alto aunque el layout difiera (caso 5), y una página casi vacía mal
alineada puntúa bajo (caso 1). Ninguna página agotó el tiempo (límite 120 s);
los 6 renders salieron con código 0 y sin crash.

## Páginas

| # | URL | Bytes | Score | Alto Chrome / ours | Crash |
|---|-----|------:|------:|-------------------:|:-----:|
| 1 | https://example.com | 577 | 18.6 | 690 / 140 | no |
| 2 | https://en.wikipedia.org/wiki/HTML | 806451 | 61.9 | 2399 / 35914 | no |
| 3 | https://news.ycombinator.com | 32022 | 28.1 | 1458 / 829 | no |
| 4 | https://www.rust-lang.org | 18595 | 88.1 | 2400 / 2810 | no |
| 5 | https://blood-lang.org | 130037 | 98.6 | 2400 / 6796 | no |
| 6 | https://www.gnu.org | 31856 | 84.0 | 2400 / 8017 | no |

Media: **63.2/100**. Alturas de Chrome tras recortar (2–6 topadas por la ventana).

Observaciones por página:

1. **example.com**: es la única sin CSS externo (un `<style>`). Se respetan
   `max-width` y el centrado, pero `padding:25vh` se ignora (140 px frente a 690)
   y el shorthand `font:` no fija el interlineado.
2. **Wikipedia**: la hoja `load.php` externa no se aplica (sí parte de los 19
   `<style>`); 30 `<img>` sin pintar; la altura se dispara a 35914 px aunque el
   texto del artículo está completo.
3. **Hacker News**: su única hoja es `news.css` externa, así que todo queda en
   CSS de agente de usuario: la tabla se aplana en una columna, sin barra naranja
   ni `bgcolor`; por eso mide 829 px frente a 1458.
4. **rust-lang.org**: 4 hojas externas ignoradas; la nav sale como lista de
   viñetas, sin logo ni hero.
5. **blood-lang.org**: el fondo oscuro sí viene (`style=` en `<body>`), pero sin
   la hoja externa el texto queda casi negro sobre negro (media RGB 8/255) y la
   página mide 6796 px. El 98.6 es engañoso: ambas imágenes son casi todas
   negras.
6. **gnu.org**: las 3 hojas `<style>` internas se aplican en parte (botón
   naranja), las 3 externas no; el texto fluye a todo el ancho (sin columna
   lateral), las 12 imágenes sólo dejan su `alt`, y mide 8017 px.

## Clases de fallo principales

1. **CSS externo ignorado.** `collect_style_text` sólo concatena el texto de los
   `<style>`; `<link rel=stylesheet>` nunca se resuelve ni se lee. 5 de 6
   páginas dependen de ello: HN y rust-lang quedan en CSS de agente de usuario,
   gnu y Wikipedia a medias.
2. **Nada externo se carga: imágenes, fuentes web ni scripts.** 55 `<img>` en
   total, 0 pintadas (la lane `lanes/image` no está integrada); las fuentes
   woff2 se ignoran (un atlas de 16 px) y los 12 `<script>` no se ejecutan. Se
   ve en los `alt` de gnu.org, en la Wikipedia sin infobox ni logo y en los
   cortes de línea distintos por métricas de fuente.
3. **Layout de web real incompleto.** Sin `vh/vw/rem`, sin media queries, sin
   flex/grid; `margin:auto` es una heurística; tablas y atributos
   presentacionales (`bgcolor`, `width`, `align`, `<center>`) incompletos. Se
   ve en example.com (25vh), la Wikipedia responsive, la HN aplanada y gnu.org
   sin columna lateral.

## Prioridades (impacto en páginas reales)

1. **Cargar `<link rel=stylesheet>` (y `@import`)**, incluidas rutas relativas al
   fichero: `src/main.blood` (paso de carga), `src/style_cascade.blood`
   (`collect_style_text`), `href` desde `src/html_tree.blood`; hace falta un
   cargador de ficheros/red.
2. **Pintar imágenes** (`<img>` y fondos `url()`), decodificando PNG/JPEG/GIF y
   respetando `alt`: `src/paint.blood`, `src/main.blood`, integrando
   `blood/lanes/image/` como `src/image.blood`.
3. **Fuentes reales** (familias, bold/italic, métricas): `src/font.blood`,
   `src/font_data.blood`, `src/style.blood`.
4. **Unidades relativas y layout moderno** (`vh/vw/rem`, media queries,
   `margin:auto` real, flex/grid básico): `src/style_decl.blood`,
   `src/style.blood`, `src/layout_block.blood`, `src/layout_inline.blood`.
5. **Tablas y atributos presentacionales**: `src/layout_table.blood`,
   `src/style_ua.blood`, `src/html_tree.blood`.
6. **JS**: fuera de esta ronda; requeriría un runtime y `src/main.blood`.
