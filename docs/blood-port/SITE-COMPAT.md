# Compatibilidad con webs reales (30 sitios)

Fecha: 2026-12-29. Commit: `9ea27717f`. Binario: `/home/jp/.cache/cruor-audit/net-security` (headless, límite 30 s, una carga por sitio, sin login/formularios).
Lista fija versionada: `tools/site_compat_list.txt`; script: `tools/site_compat.py`.
Capturas Chrome de referencia (fuera del repo): `/tmp/opencode/site-compat-shots/` (solo referencia; el CLI headless de Cruor no expone PNG de URL).

## Recuento

- **usable**: 7
- **legible con defectos**: 17
- **roto**: 4
- **bloqueado por el sitio**: 2

## Resultados

| Sitio | Categoría | Clase | Causa | Carga | ms | RSS MB | Error JS / API ausente | Recursos fallidos | Chrome |
|---|---|---|---|---|---:|---:|---|---|---|
| example | referencia | usable |  | loaded https://example.com/ · 200 · 984x290 · 0 links · 1 scripts | 157 | 22.7 |  | n/d | sí |
| google | buscador | legible con defectos | JS: {message: Unexpected token: TokenKind.Colon} | loaded https://www.google.com/ · 200 · 984x512 · 3 links · scripts: {message: Unexpected token: TokenKind.Colo | 950 | 102.1 | {message: Unexpected token: TokenKind.Colon} | n/d | sí |
| duckduckgo | buscador | legible con defectos | JS: {message: WeakMap is not defined} | loaded https://duckduckgo.com/ · 200 · 984x1 · 0 links · scripts: {message: WeakMap is not defined} | 1319 | 56.4 | {message: WeakMap is not defined} | n/d | sí |
| bing | buscador | legible con defectos | JS: {message: Uint8Array is not defined} | loaded https://www.bing.com/ · 200 · 984x1004 · 6 links · scripts: {message: Uint8Array is not defined} | 558 | 51.0 | {message: Uint8Array is not defined} | n/d | sí |
| es_wikipedia | wiki | usable |  | loaded https://es.wikipedia.org/wiki/Wikipedia:Portada · 200 · 984x8811 · 315 links · 4 scripts | 1463 | 116.7 |  | n/d | sí |
| en_wikipedia | wiki | usable |  | loaded https://en.wikipedia.org/wiki/Web_browser · 200 · 984x10304 · 1006 links · 4 scripts | 1585 | 159.1 |  | n/d | sí |
| hackernews | noticias_foro | usable |  | loaded https://news.ycombinator.com/ · 200 · 984x925 · 169 links · 1 scripts | 3355 | 35.7 |  | n/d | sí |
| bbc_news | noticias | legible con defectos | JS: {message: expected TokenKind.RParen, got TokenKind.Ident} | loaded https://www.bbc.com/news · 200 · 984x9230 · 132 links · scripts: {message: expected TokenKind.RParen, g | 1663 | 151.7 | {message: expected TokenKind.RParen, got TokenKind.Ident} | n/d | sí |
| elpais | noticias | legible con defectos | JS: {message: Unexpected token: TokenKind.Colon} | loaded https://elpais.com/ · 200 · 984x18742 · 433 links · scripts: {message: Unexpected token: TokenKind.Colo | 2855 | 206.9 | {message: Unexpected token: TokenKind.Colon} | n/d | sí |
| guardian | noticias | legible con defectos | JS: {message: Unexpected token: TokenKind.Colon} | loaded https://www.theguardian.com/international · 200 · 984x43970 · 134 links · scripts: {message: Unexpected | 4226 | 254.5 | {message: Unexpected token: TokenKind.Colon} | n/d | sí |
| mdn | documentacion | legible con defectos | JS: {message: expected TokenKind.RParen, got TokenKind.Dot} | loaded https://developer.mozilla.org/en-US/ · 200 · 984x5056 · 55 links · scripts: {message: expected TokenKin | 722 | 79.3 | {message: expected TokenKind.RParen, got TokenKind.Dot} | n/d | sí |
| python_docs | documentacion | legible con defectos | JS: {message: Invalid URL} | loaded https://docs.python.org/3/ · 200 · 984x1813 · 61 links · scripts: {message: Invalid URL} | 464 | 44.0 | {message: Invalid URL} | n/d | sí |
| rust_book | documentacion | legible con defectos | JS: {message: HTMLElement is not defined} | loaded https://doc.rust-lang.org/book/ · 200 · 984x711 · 6 links · scripts: {message: HTMLElement is not defin | 708 | 62.1 | {message: HTMLElement is not defined} | n/d | sí |
| react_dev | spa_react | legible con defectos | JS: {message: expected TokenKind.RParen, got TokenKind.Ident} | loaded https://react.dev/ · 200 · 984x11073 · 83 links · scripts: {message: expected TokenKind.RParen, got Tok | 2054 | 145.3 | {message: expected TokenKind.RParen, got TokenKind.Ident} | n/d | sí |
| vuejs | spa_vue | legible con defectos | JS: {message: expected TokenKind.Colon, got TokenKind.Ident} | loaded https://vuejs.org/ · 200 · 984x2922 · 110 links · scripts: {message: expected TokenKind.Colon, got Toke | 683 | 57.7 | {message: expected TokenKind.Colon, got TokenKind.Ident} | n/d | sí |
| github | github | legible con defectos | JS: {message: performance is not defined} | loaded https://github.com/ · 200 · 984x9185 · 140 links · scripts: {message: performance is not defined} | 6191 | 613.0 | {message: performance is not defined} | n/d | sí |
| gitlab | github | usable |  | loaded https://about.gitlab.com/ · 200 · 984x10552 · 111 links · 6 scripts | 3345 | 184.6 |  | n/d | sí |
| stackoverflow | foro | bloqueado por el sitio | http 403 | http 403 | 108 | 24.4 |  | n/d | sí |
| discuss_python | foro | legible con defectos | JS: {message: expected TokenKind.RParen, got TokenKind.Ident} | loaded https://discuss.python.org/ · 200 · 984x460 · 33 links · scripts: {message: expected TokenKind.RParen,  | 2599 | 119.6 | {message: expected TokenKind.RParen, got TokenKind.Ident} | n/d | no |
| reddit | foro | roto | blank/near-blank (text<40) | loaded https://www.reddit.com/ · 200 · 984x608 · 0 links · 1 scripts | 147 | 26.6 |  | n/d | sí |
| amazon | tienda | bloqueado por el sitio | undecodable body | undecodable body | 82 | 24.4 |  | n/d | sí |
| ebay | tienda | roto | crash: blood trap: bounds_check in cruor:cruor.compute_all_vp at src/style_cascade.blood:138: index 2185 out of bounds f |  | 3356 | 71.1 |  | n/d | sí |
| ikea | tienda | legible con defectos | JS: {message: encodeURIComponent is not defined} | loaded https://www.ikea.com/us/en/ · 200 · 984x12284 · 181 links · scripts: {message: encodeURIComponent is no | 4857 | 223.1 | {message: encodeURIComponent is not defined} | n/d | sí |
| aliexpress | tienda | roto | blank/near-blank (text<40) | loaded https://www.aliexpress.com/ · 200 · 984x8 · 0 links · 1 scripts | 284 | 24.6 |  | n/d | sí |
| medium | blog | legible con defectos | JS: {message: ReadableStream is not defined} | loaded https://medium.com/ · 200 · 984x624 · 17 links · scripts: {message: ReadableStream is not defined} | 772 | 29.0 | {message: ReadableStream is not defined} | n/d | sí |
| devto | blog | legible con defectos | JS: {message: expected TokenKind.RParen, got TokenKind.Colon} | loaded https://dev.to/ · 200 · 984x6222 · 293 links · scripts: {message: expected TokenKind.RParen, got TokenK | 5086 | 187.5 | {message: expected TokenKind.RParen, got TokenKind.Colon} | n/d | sí |
| mozilla_blog | blog | usable |  | loaded https://blog.mozilla.org/en/ · 200 · 984x6912 · 52 links · 6 scripts | 2867 | 132.2 |  | n/d | sí |
| youtube | video | legible con defectos | JS: {message: Unexpected token: TokenKind.Colon} | loaded https://www.youtube.com/ · 200 · 984x572 · 0 links · scripts: {message: Unexpected token: TokenKind.Col | 2131 | 45.9 | {message: Unexpected token: TokenKind.Colon} | n/d | sí |
| vimeo | video | usable |  | loaded https://vimeo.com/ · 200 · 984x7245 · 168 links · 64 scripts | 2097 | 127.9 |  | n/d | sí |
| twitch | video | roto | blank + JS: {message: performance is not defined} | loaded https://www.twitch.tv/ · 200 · 984x72 · 0 links · scripts: {message: performance is not defined} | 667 | 40.9 | {message: performance is not defined} | n/d | sí |

## Causas principales (12, por sitios afectados)

| # | Causa | Sitios | Módulo responsable |
|---:|---|---:|---|
| 1 | Errores de sintaxis JS (`expected TokenKind...`, `Unexpected token: TokenKind.Colon`) | 10 | `js` parser/tokenizer |
| 2 | Bloqueo del sitio (HTTP 403 / WAF / captcha) | 2 | ninguno (sitio) |
| 3 | Shell SPA/anti-bot en blanco (texto < 40) | 2 | `js`/DOM/layout |
| 4 | `performance is not defined` | 2 | `js/builtins_globals` |
| 5 | `WeakMap is not defined` | 1 | `js/builtins_collections` |
| 6 | `Uint8Array is not defined` | 1 | `js/typedarr` |
| 7 | `HTMLElement is not defined` | 1 | `js/js_dom_builtins` |
| 8 | `encodeURIComponent is not defined` | 1 | `js/builtins_globals` |
| 9 | `ReadableStream is not defined` | 1 | `js/js_web_apis_extra` |
| 10 | `Invalid URL` en constructor/API URL | 1 | `js/js_web_apis` |
| 11 | Crash CSS `bounds_check` en `compute_all_vp` | 1 | `css/style_cascade` |
| 12 | TLS 1.2-only en `www` (mitigado con fallback a apex; queda soporte TLS 1.2) | 1 | `pkg/tls` / `net` |

## Notas de método

- Tiempo y RSS: pared del proceso hijo (`open --json`) y `ru_maxrss` por hijo.
- Recursos fallidos: `n/d` porque el CLI headless no expone el contador de subrecursos fallidos.
- Clasificación: bloqueado por HTTP 403/429/503 o reto/captcha; roto si falla, timeout o texto < 40; legible con defectos si carga con error JS; usable si carga limpia.
- Sin eludir captchas/bloqueos; sin login ni envío de formularios; User-Agent fijo del binario (sin datos personales).
