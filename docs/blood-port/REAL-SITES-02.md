# REAL-SITES-02 · Seis páginas reales (repetición)

Fecha: 2026-12-23. Mismo método que REAL-SITES-01: las 6 URLs se bajan con
`curl -L` (UA de Chrome), se renderizan con
`/tmp/opencode/cruor-real2 <html> ours-N.png 800` (página completa, 120 s de
límite), se captura la referencia con Chrome headless
(`--headless=new --window-size=800,2400 --hide-scrollbars`), se recortan las
filas uniformes finales con PIL y se comparan con `compare.py` (tolerancia 10).
Hojas en `/tmp/opencode/real2/sheet-N.png`. Un solo build de Blood:
`blood1 build -o /tmp/opencode/cruor-real2` → exit 0.

Descargas: 6/6 con HTTP 200. Redirecciones finales: `example.com/`,
`en.wikipedia.org/wiki/HTML`, `news.ycombinator.com/`, `rust-lang.org/`
(desde `www.`), `blood-lang.org/`, `www.gnu.org/`.

## Páginas

| # | URL | Bytes | Score | Alto Chrome / ours | Crash |
|---|-----|------:|------:|-------------------:|:-----:|
| 1 | https://example.com | 577 | 18.6 | 689 / 121 | no |
| 2 | https://en.wikipedia.org/wiki/HTML | 806451 | 63.0 | 2398 / 34204 | no |
| 3 | https://news.ycombinator.com | 31950 | 27.5 | 1475 / 734 | no |
| 4 | https://www.rust-lang.org | 18595 | 87.7 | 2400 / 2810 | no |
| 5 | https://blood-lang.org | 129215 | 98.6 | 2400 / 6923 | no |
| 6 | https://www.gnu.org | 31856 | 83.7 | 2400 / 7797 | no |

Media: **63.2** (63.18 exacta). Delta vs REAL-SITES-01 (63.2): **−0.03**, es
decir sin cambio. Los 6 renders salieron con código 0 en 0.0–0.2 s; ninguno
agotó el límite de 120 s ni hizo crash. Alturas de Chrome recortadas; 4–6 topadas
por la ventana de 2400 px.

## Observaciones por página

1. **example.com**: se respeta `max-width` y el centrado, pero `padding:25vh`
   se ignora (121 px frente a 689) y el shorthand `font:` no fija familia ni
   interlineado: el texto sale mucho mayor que en Chrome.
2. **Wikipedia**: de los 19 `<style>` internos sólo se aplica parte; las 2
   hojas externas no cargan. 30 `<img>` sin pintar. La altura se dispara a
   34204 px (Chrome 2398) y, al reescalar, el texto queda diminuto.
3. **Hacker News**: su única hoja es externa, así que todo queda en CSS de
   agente de usuario: la tabla se aplana en una columna, sin barra naranja ni
   `bgcolor`, y mide 734 px frente a 1475.
4. **rust-lang.org**: las 4 hojas externas no cargan; la nav sale como lista de
   viñetas vertical en vez de la cabecera, sin logo ni hero. El resto del texto
   fluye de forma parecida a Chrome (87.7).
5. **blood-lang.org**: el fondo oscuro viene de `style=` en `<body>`, pero sin la
   hoja externa el texto queda oscuro sobre oscuro y el enorme wordmark BLOOD
   (imagen) no se pinta. El 98.6 engaña: ambas imágenes son casi negras.
6. **gnu.org**: las 3 hojas `<style>` internas sí se aplican en parte (botones
   naranjas), las 3 externas no; el texto ocupa todo el ancho (sin columna
   lateral), las 12 imágenes sólo dejan su `alt`, y mide 7797 px.

## Top 3 clases de fallo restantes

1. **Subrecursos remotos que nunca cargan.** `src/resource.blood` resuelve las
   referencias `http(s)` a nada («offline by design») y las páginas guardadas
   apuntan a URLs absolutas. Consecuencia: 5/6 páginas sin su hoja externa,
   55 `<img>` en total (30 Wikipedia, 12 gnu, 9 rust, 2 HN, 1 blood-lang,
   0 example.com) y 0 pintadas, y fuentes web ignoradas. También los 12
   `<script>` quedan sin ejecutar.
2. **Layout y unidades incompletas.** No hay `vh`/`vw`/`rem` ni media queries;
   `margin:auto` es heurístico; la tabla de HN se aplana y los atributos
   presentacionales (`bgcolor`, `width`, `align`, `<center>`) no se aplican.
   Se ve en las alturas: example.com 121 vs 689, HN 734 vs 1475, gnu 7797 vs
   2400, Wikipedia 34204 vs 2398.
3. **Métricas de fuente y shorthand.** `font:` no fija familia/interlineado,
   no hay mapeo de familias ni bold/italic reales (atlas de 16 px): los cortes
   de línea y el tamaño del texto difieren de Chrome en todas las páginas.

## Los 5 arreglos siguientes de mayor valor

1. **Cargador de recursos remotos** (red o modo espejo local que reescriba a
   ficheros descargados) para CSS, fuentes e imágenes:
   `src/resource.blood` (+ `src/main.blood`). Desbloquea 5/6 páginas.
2. **Unidades relativas (`vh`/`vw`/`rem`) y `margin:auto` real**:
   `src/style_decl.blood` + `src/style.blood` (caso example.com).
3. **`font:` shorthand y mapeo de familias, negrita y cursiva**:
   `src/style_decl.blood` + `src/font.blood`.
4. **Tablas y atributos presentacionales**: `src/layout_table.blood` +
   `src/style_ua.blood` (+ `src/html_tree.blood`), caso HN y gnu.org.
5. **Pintado de imágenes** (`<img>` y fondos `url()`), respetando `alt`:
   `src/layout_image.blood` + `src/paint.blood` (los decodificadores
   `png.blood`, `jpeg_dec.blood` y `gif_dec.blood` ya existen).

## Limitaciones conocidas

- Chrome se limita a la ventana de 2400 px y nuestro PNG es la página entera;
  `compare.py` reescala nuestro render a la altura de Chrome. El score pesa la
  masa de píxeles: páginas casi negras puntúan alto (blood-lang.org 98.6) y una
  página casi vacía mal alineada puntúa bajo (example.com 18.6). El score no
  mide corrección de layout por sí solo.
- HTML guardado en disco, sin JS ni recursos remotos: mide el motor con lo que
  hay localmente, no la página viva.
- Una captura por URL y ronda; los bytes cambian con el contenido dinámico
  (HN 31950 vs 32022, blood-lang 129215 vs 130037 en la ronda anterior).
