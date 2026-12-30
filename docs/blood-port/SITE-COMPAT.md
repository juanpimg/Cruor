# Compatibilidad con webs reales (30 sitios)

Fecha: 2026-12-30. Commit: `59def60b3`. Chrome: Chrome/159.0.8154.112. Límite de Cruor: 30 s. Datos completos: `SITE-COMPAT.json`.

Una carga por sitio y navegador, perfil vacío, sin login, formularios ni evasión de bloqueos. Lista: `tools/site_compat_list.txt`; script: `tools/site_compat.py`. Capturas (fuera del repo): `/tmp/opencode/site-compat-shots/`.

## Umbrales (fijados antes de medir)

- **usable**: texto recuperado >= 0.8, similitud visual >= 0.6 y sin errores JS.
- **roto**: crash, timeout, carga fallida que Chrome sí hace, viewport en blanco o texto recuperado < 0.4.
- **legible con defectos**: el resto de cargas comparables.
- **bloqueado por el sitio**: HTTP 401/403/429/451/503 o reto anti-bot en una página corta.
- **sin referencia**: Chrome no sirve de referencia (bloqueado, falló o casi sin texto).
- Similitud: fracción de celdas de 16x16 px con contenido (en cualquiera de las dos capturas 1024x768) cuyo color medio coincide.
- Texto recuperado: fracción de las palabras de `innerText` de Chrome presentes en el texto maquetado por Cruor (página completa).

## Recuento

- **usable**: 1
- **legible con defectos**: 15
- **roto**: 9
- **bloqueado por el sitio**: 2
- **sin referencia**: 3

## Resultados

| Sitio | Clase | Motivo | Similitud | Texto | Pedidos | Fallidos | Errores JS | ms | RSS MB (padre + hijo) |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| example | roto | texto recuperado 0.18 | 0.872 | 0.179 | 2 | 0 | 0 | 187 | 24.1 + 36.6 |
| google | roto | texto recuperado 0.02 | 0.388 | 0.025 | 14 | 0 | 4 | 8066 | 25.1 + 644.9 |
| duckduckgo | roto | carga: timeout: TimeoutPhase.Connect | — | 0.0 | 1 | 1 | 0 | 5202 | 18.0 + 0.0 |
| bing | roto | texto recuperado 0.00 | 0.065 | 0.0 | 13 | 0 | 1 | 2313 | 26.9 + 82.3 |
| es_wikipedia | legible con defectos | similitud 0.27 | 0.266 | 0.943 | 245 | 75 | 0 | 13727 | 76.5 + 123.7 |
| en_wikipedia | legible con defectos | similitud 0.25 | 0.254 | 0.97 | 144 | 1 | 0 | 15587 | 97.4 + 160.0 |
| hackernews | usable |  | 0.83 | 0.999 | 6 | 0 | 0 | 2309 | 24.3 + 44.6 |
| bbc_news | legible con defectos | similitud 0.29, errores JS 1 | 0.288 | 0.977 | 105 | 1 | 1 | 5233 | 118.0 + 256.4 |
| elpais | bloqueado por el sitio | http 403 (también a Chrome) | — | — | 2 | 2 | 0 | 234 | 19.0 + 0.0 |
| guardian | legible con defectos | similitud 0.08, errores JS 2 | 0.077 | 0.988 | 189 | 1 | 2 | 8841 | 188.0 + 302.1 |
| mdn | legible con defectos | similitud 0.02, errores JS 2 | 0.017 | 1.0 | 68 | 0 | 2 | 4263 | 57.2 + 101.8 |
| python_docs | legible con defectos | texto 0.78, errores JS 1 | 0.631 | 0.785 | 20 | 0 | 1 | 709 | 36.7 + 61.1 |
| rust_book | legible con defectos | similitud 0.48, errores JS 2 | 0.484 | 1.0 | 32 | 0 | 2 | 1247 | 27.1 + 97.8 |
| react_dev | legible con defectos | similitud 0.17, errores JS 1 | 0.166 | 0.998 | 95 | 1 | 1 | 6440 | 101.8 + 182.3 |
| vuejs | legible con defectos | errores JS 1 | 0.651 | 0.979 | 21 | 0 | 1 | 1773 | 55.7 + 87.2 |
| github | roto | captura en blanco | 0.286 | 0.861 | 54 | 0 | 3 | 4603 | 89.5 + 624.6 |
| gitlab | legible con defectos | similitud 0.46 | 0.46 | 0.946 | 54 | 1 | 0 | 7359 | 97.0 + 173.3 |
| stackoverflow | bloqueado por el sitio | http 403 (Chrome sí pasa) | — | 0.0 | 1 | 1 | 0 | 90 | 19.0 + 0.0 |
| discuss_python | legible con defectos | similitud 0.49, errores JS 3 | 0.491 | 0.825 | 41 | 0 | 3 | 3392 | 25.6 + 143.2 |
| reddit | sin referencia | Chrome bloqueado: prove your humanity | 0.372 | 0.0 | 1 | 0 | 0 | 374 | 23.8 + 38.0 |
| amazon | roto | carga: undecodable body | — | 0.0 | 1 | 0 | 0 | 81 | 21.1 + 0.0 |
| ebay | roto | crash: blood trap: bounds_check in cruor:cruor.compute_all_vp at src/style_cascade.blood:138: index 2206 out of bounds f | — | 0.0 | 71 | 0 | 0 | 4141 | 22.4 + 0.0 |
| ikea | legible con defectos | texto 0.74, similitud 0.33, errores JS 9 | 0.335 | 0.737 | 218 | 0 | 9 | 15735 | 124.4 + 248.4 |
| aliexpress | roto | captura en blanco | 0.144 | 0.0 | 1 | 0 | 0 | 304 | 19.8 + 32.1 |
| medium | sin referencia | Chrome bloqueado: http 403 | 0.599 | 0.051 | 4 | 0 | 2 | 487 | 28.8 + 46.8 |
| devto | legible con defectos | similitud 0.51, errores JS 1 | 0.507 | 0.989 | 56 | 0 | 1 | 10920 | 99.0 + 348.5 |
| mozilla_blog | legible con defectos | similitud 0.41 | 0.414 | 1.0 | 47 | 0 | 0 | 6270 | 69.7 + 242.4 |
| youtube | roto | texto recuperado 0.00 | 0.343 | 0.0 | 13 | 0 | 4 | 3938 | 25.5 + 52.7 |
| vimeo | legible con defectos | similitud 0.08 | 0.078 | 0.812 | 55 | 50 | 0 | 2946 | 85.3 + 149.5 |
| twitch | sin referencia | referencia con muy poco texto | 0.812 | — | 112 | 0 | 2 | 3340 | 21.3 + 91.5 |

## Causas principales (por sitios afectados)

| # | Causa | Sitios | Módulo |
|---:|---|---|---|
| 1 | Disposición/pintado distinto de Chrome | 18: google, bing, es_wikipedia, en_wikipedia, bbc_news, guardian, mdn, rust_book, react_dev, github, gitlab, discuss_python, ikea, aliexpress, devto, mozilla_blog, youtube, vimeo | css / layout / paint |
| 2 | Texto visible perdido | 10: example, google, duckduckgo, bing, python_docs, amazon, ebay, ikea, aliexpress, youtube | js (DOM generado) / css / layout |
| 3 | JS: error de sintaxis (parser) | 7: bbc_news, guardian, mdn, react_dev, github, discuss_python, ikea | js parser/tokenizer |
| 4 | JS: módulo ES no resuelto | 4: vuejs, github, discuss_python, ikea | js_module / browser (carga de módulos) |
| 5 | Subrecursos con HTTP >= 400 | 3: es_wikipedia, en_wikipedia, bbc_news | net (cabeceras) / sitio |
| 6 | Bloqueo o reto anti-bot del sitio | 2: elpais, stackoverflow | ninguno (sitio) |
| 7 | Carga fallida: timeout: TimeoutPhase.Connect | 1: duckduckgo | net / pkg http |
| 8 | Carga fallida: undecodable body | 1: amazon | net / pkg http |
| 9 | Crash (trap) del motor | 1: ebay | src/style_cascade.blood |
| 10 | JS: Cannot find global object | 1: youtube | js |
| 11 | JS: Invalid URL | 1: python_docs | js |
| 12 | JS: Maximum step count exceeded [>>e>] | 1: google | js |

## Límites

- `--capture` usa la ruta de `--ui`: el padre descarga (sin Landlock) y el hijo sin red ejecuta JS, maqueta y pinta. Las unidades `vh` se calculan con 600 px de alto.
- Errores JS: hasta 32 de la carga; no los de timers ni promesas rechazadas. Texto: hasta 300 kB.
- Cruor concede 5 s de reloj virtual a timers/fetch; Chrome, `load` + 5 s reales.
- Chrome se fija en `en-US` (Cruor no envía `Accept-Language`); la geolocalización por IP es la misma.
- Chrome se fuerza a tema claro. Sus avisos de cookies no se cierran, y bajan la similitud.
- Amazon respondió a Cruor HTTP 202 sin cuerpo (posible reto anti-bot, sin verificar); se cuenta como roto.
- Chrome se identifica como headless y algún sitio puede tratarlo distinto.
- Recursos: no se registran fallos al leer el cuerpo ni recursos de CSS (fuentes, fondos) que no llegan al cliente HTTP; solo se listan como no pedidos hasta 200 referencias del DOM.
- Una sola carga: las páginas cambian entre visitas.
