# Plan: Cruor como navegador 100 % funcional

> Estado de partida verificado: `http.Client.execute` sobre `ClientFetch` responde
> `status 200 body 577 bytes` para `https://example.com/` (TLS 1.3 de `pkg/tls`,
> roots del sistema por `std.sys.TlsRoots`). Es decir, **la red ya funciona**; lo que
> falta es conectarla a la ventana, al motor y a la interacción.
>
> **Medición vigente (2026-12-23):** [`H5-PARITY.md`](H5-PARITY.md) reporta **85.76**
> de media en 8 fixtures y **79.48** en 3 sitios reales frente a Chrome (`showcase`
> 25.05, `curl_se` 54.24). [`H6-CACHE-COOKIES-FRAMES.md`](H6-CACHE-COOKIES-FRAMES.md)
> documenta caché y cookies **solo en memoria** y `FrameBudget` conectado al shell.
> **H5 y H6 están ABIERTOS (no cumplen su aceptación)**; ver la tabla al final y
> [`AUDIT-2026-12-24.md`](AUDIT-2026-12-24.md).

## Diagnóstico honesto

Hoy la ventana muestra **texto extraído del DOM** de un fichero local. No muestra la
página pintada, no acepta URLs de internet, no sigue enlaces, no recarga, no tiene
historial ni pestañas, y no ejecuta scripts durante la navegación.

Cuatro brechas separan eso de un navegador usable:

| Brecha | Qué implica |
|---|---|
| **B1. Red → documentos** | Descargar por URL (https, redirecciones, cookies), no solo abrir rutas locales. |
| **B2. Pintado en ventana** | Subir el bitmap RGBA del motor a la GPU y dibujarlo (hoy solo texto). |
| **B3. Interacción** | Clic en enlaces, scroll real, foco, Enter en la barra, teclado. |
| **B4. Ciclo de vida de navegación** | Historial atrás/adelante, recarga, título, favicon, pestañas, estado de carga. |

## Arquitectura objetivo

```
                ┌──────────────────────────────────────────┐
  URL ─────────▶│ Fetcher (https, redirects, cookies)      │
                └───────────────┬──────────────────────────┘
                                │ bytes + base URL
                ┌───────────────▼──────────────────────────┐
                │ Motor (parse → cascade → layout → paint) │
                │  produce Canvas RGBA                     │
                └───────────────┬──────────────────────────┘
                                │ RGBA + hit regions + links
                ┌───────────────▼──────────────────────────┐
                │ Shell UI (pkg/ui): upload_image, scroll, │
                │  click routing, address bar, tabs        │
                └──────────────────────────────────────────┘
```

Principio: **el motor sigue siendo puro** (bytes → bytes + regiones). La red y el
estado de navegación viven en el shell, que es el único que tiene `Fs`, `Net` y
`ui.WindowHost`.

## Hitos

### H1 — Navegar por URL (red real)
**Cierre:** escribir `https://example.com` en la barra y ver su texto renderizado.

1. `src/fetch.blood`: `fetch_document(url) -> FetchedPage { base: str, html: str, status: u64 }`
   - `http.ClientRequest.get(url)` + `http.Client.execute` con `execute_with_redirects`
     (`RedirectConfig` por defecto: 10 saltos, sin downgrade https→http).
   - `ClientFetchConfig { allow_http: true, allow_private_ips: false }` (endurecido).
   - Detección de charset con el módulo `charset` existente; si no hay, UTF-8.
   - Error tipado `FetchError` (dns, tls, http-status, too-large) → mensaje en la UI.
2. Subrecursos remotos: reutilizar `materialize_remote`/`remote_cache_path` para
   hojas de estilo, imágenes y fuentes; base = URL final tras redirecciones.
3. Barra de direcciones: aceptar URL absoluta (`http(s)://`), `file://` y ruta local
   (comportamiento actual); sin esquema, tratar como búsqueda local de fichero.

### H2 — Pintar la página en la ventana
**Cierre:** la ventana muestra la página con su tipografía y colores, y hace scroll.

1. El motor ya produce `Canvas` RGBA (`render_page`/`render_page_online`).
2. En el shell: `ui.Window.upload_image(rgba, w, h) -> ui.ImageId` (ya existe en
   `pkg/ui/window/shell.blood`) y `v.image(key, size, image)` en la vista.
3. Escala: multiplicar por el DPR del shell (`ui.Window.scale`) al pintar y dividir
   al mostrar, para nitidez en HiDPI.
4. Scroll: `v.scroll` con la altura del documento; el motor ya pagina a un alto
   derivado (`Layout.height`), así que basta exponer alto/ancho del documento.
5. Caché de bitmap: subir solo si cambió `(url, width, dpr, scroll)`; reutilizar
   `ImageId` entre frames.

### H3 — Interacción
**Cierre:** clic en un enlace navega; rueda y teclado hacen scroll; Enter en la barra carga.

1. El motor debe exponer **regiones de hit-test**: ya existe `display_hit_test`
   (`RegionCollector`, `hit_test`, `find_link_at`) en `src/display_hit_test.blood`.
   Añadir `page_links(html, width) -> Vec<LinkRect { x, y, w, h, href }>` usando
   `find_link_at` sobre el documento.
2. Shell: convertir coordenadas de puntero (CSS px del shell) a coordenadas de
   documento (más scroll) y buscar el enlace; clic → navegar.
3. Cursor “mano” sobre enlaces (`ui.Cursor.pointer` si el kit lo permite; si no,
   cambiar el color del link al hover como indicio).
4. Teclado: Enter en el campo → Go; `Ctrl+L` foco a la barra; `Space`/`PageDown`/
   flechas → scroll; `Esc` detiene.
5. Formularios: fase 2 — necesita `pkg/ui` text fields ligados a nodos del DOM.

### H4 — Ciclo de navegación
**Cierre:** atrás/adelante/recarga funcionan; el título de la ventana es el de la página.

1. `src/nav.blood`: `History { entries: Vec<HistoryEntry>, index: u64 }` con
   `push`, `back`, `forward`, `reload`, `can_back`, `can_forward`. Puro y testeable.
2. Título: extraer `<title>`; `ui.Window.set_title` (o el runner) al navegar.
3. Estado de carga: “cargando…” → “listo”/error, en la barra.
4. Pestañas: fase 2 (`ui.app.Runner` multi-ventana o un modelo de pestañas propio).

### H5 — Motor: fidelidad y scripts · **ABIERTO (no cumplido)**
**Cierre:** un sitio real común (Wikipedia, docs de nginx) se ve como en Chrome a
ojo, y su JS básico corre.

**Medición actual ([`H5-PARITY.md`](H5-PARITY.md)):** **85.76** en fixtures
(94.44 sin el fixture complejo `showcase`, que está roto a 25.05) y **79.48** en
sitios reales (`curl_se` 54.24). La antigua referencia «94.7 → 97+ / 63 → 85+»
pertenecía al árbol Rust y **no es el baseline de Blood**. Objetivo: ≥ 97 en
fixtures y ≥ 85 en sitios reales; hoy **no se alcanza**.

1. CSS: integrar **`float`/`clear`** y **`background-image`** (ausentes en `Style`/
   `paint`, #1 y #2), además de `var()`, `@media` con comas y selectores.
2. Fuentes: descubrimiento de **fuentes del sistema** y fallback por familia (hoy
   todo cae al fallback calibrado, lo que desplaza `curl_se`); WOFF2 bloqueado.
3. JS en la navegación: **ejecutar `<script>`** con el intérprete y el bridge DOM
   (hoy la barra indica `scripts not executed`, #3); timers con el reloj del host;
   `DOMContentLoaded`/`load`.
4. `fetch`/XHR desde JS: reutilizar el fetcher del shell vía un provider (el motor JS
   no importa `net`, ya está respetado en el DAG).

### H6 — Endurecimiento y rendimiento · **ABIERTO (no cumplido)**
**Evidencia ([`H6-CACHE-COOKIES-FRAMES.md`](H6-CACHE-COOKIES-FRAMES.md)):** el
presupuesto de frame sí está conectado al shell (`--frame-probe`: 7 frames,
3 repaints, 4 skipped), pero la caché HTTP y las cookies **no están conectadas a
`--ui`** y **no persisten en disco** (#10, #11).

1. Timeouts (ya en `ClientTimeout`), límite de tamaño de documento, cancelación.
2. **Caché HTTP en disco pendiente**: hoy es solo en memoria por sesión; validar
   `Cache-Control`, `Vary` y subrecursos.
3. **Cookies por sitio conectadas a `--ui` pendientes**: `CookieJar` solo en memoria,
   sin `Cookie`/`Set-Cookie` en `fetch_page` ni persistencia entre ejecuciones.
4. Perfilado: presupuesto de frame ya activo (`FrameBudget`); falta medir latencia
   de GPU y conectar invalidación en navegación/recarga.

## Orden de ejecución (dependencias, sin fechas)

```
H1 (red)  ──┬─▶ H2 (pintar) ──▶ H3 (interacción) ──▶ H4 (ciclo)
            └─▶ H5.1 (CSS/fuentes, en paralelo)  ──▶ H5.3 (scripts)
H6 transversal al final de cada hito
```

H1 y H2 pueden ir en paralelo (H2 con un fixture local). H5.1 es paralelizable en
work packages por subsistema CSS.

## Criterios de aceptación por hito

| Hito | Evidencia exigida |
|---|---|
| H1 | `Cruor --ui` + URL `https://example.com` → texto de la página en la barra de estado; log `status 200`. |
| H2 | Captura de ventana con la página pintada (colores y tipografía), comparada con la salida PNG del motor. |
| H3 | Clic sobre un enlace de un fixture navega; scroll con rueda mueve el contenido. |
| H4 | Atrás/adelante restauran la página anterior; recarga re-pinta; título de ventana correcto. |
| H5 | **ABIERTO** (no cumplido): hoy 85.76 fixtures / 79.48 sitios reales (`H5-PARITY.md`); exige ≥ 97 / ≥ 85, `float`, `background-image`, fuentes del sistema y `<script>` ejecutados (`document.title` y `onclick`). |
| H6 | **ABIERTO** (no cumplido): `FrameBudget` conectado y sin repintados innecesarios (`--frame-probe`); faltan caché HTTP en disco y cookies conectadas a `--ui` y persistentes (`H6-CACHE-COOKIES-FRAMES.md`). |

## Riesgos conocidos

- **TLS pre-alpha y sin auditar** (`pkg/http` lo advierte): sirve para navegar, no
  para producción. Queda registrado como deuda de seguridad.
- **wgpu-native** es binario externo (como clang/LLVM): el motor sigue en Blood, pero
  el backend gráfico no.
- **WOFF2 y AVIF** bloqueados por dependencias Rust: fallback documentado.
- **Sandbox**: **sin sandbox del renderer** (#33: `src/sandbox_launch.blood` devuelve
  `Unsupported`); el shell corre sin Landlock, no es un navegador seguro todavía.
- **Caché y cookies**: solo en memoria y desconectadas de `--ui`
  ([`H6-CACHE-COOKIES-FRAMES.md`](H6-CACHE-COOKIES-FRAMES.md)).
