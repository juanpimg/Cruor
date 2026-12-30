# H6 — Caché, cookies y presupuesto de frame (2026-12-23)

> Evidencia ejecutada, no planeada. Todos los comandos de abajo se ejecutaron en
> este árbol y su salida está pegada tal cual.

## 1. Caché HTTP con validación condicional (RFC 9111 subset)

`src/http_cache.blood`: frescura por `Cache-Control: max-age` / `Expires`,
`no-store`, `no-cache`, validadores `ETag` / `Last-Modified`, y decisión de
reutilizar en `304`.

`src/nav.blood`: `fetch_page_cached(url, cached, now)`:

1. Si la entrada está **fresca**, sirve el body sin tocar la red.
2. Si está **stale**, manda `If-None-Match`; un `304` responde del caché.
3. Un `200` reemplaza la entrada.

### Prueba real contra un servidor que responde `304`

Servidor local que devuelve `ETag: "v1"` y `304` cuando recibe
`If-None-Match: "v1"`:

```
$ curl -s -o /dev/null -w "first=%{http_code}\n" http://127.0.0.1:8765/
first=200
$ curl -s -o /dev/null -w "second=%{http_code}\n" -H 'If-None-Match: "v1"' http://127.0.0.1:8765/
second=304
```

Cruor contra ese mismo servidor:

```
$ ./cruor --cache-probe
first:  status=200 from_cache=false bytes=46 etag="v1" cc=max-age=60
fresh:  status=200 from_cache=true bytes=46
stale:  status=304 cache hit (304) bytes=46
```

- `first` → descarga real (`from_cache=false`), guarda `ETag` y `max-age=60`.
- `fresh` → **no hubo petición**: la entrada fresca se sirvió del caché.
- `stale` → mandó `If-None-Match`, recibió `304` y **reutilizó el body**
  (`cache hit (304)`, 46 bytes, sin transferencia).

Tests unitarios: 9 en `src/h6_tests.blood` (frescura, stale, reloj ausente,
`no-store`/`no-cache`, precedencia de `max-age`, `Expires`, evicción por bytes
y por entradas).

## 2. Cookie jar por sitio (RFC 6265 subset)

`src/cookie_jar.blood`: dominio con frontera de punto (`evil-example.com` **no**
matchea `example.com`), alcance por path (`/admin` no aplica a `/public`),
`secure` solo sobre https, expiración por epoch, reemplazo de nombre/dominio/path
y topes de 3000 cookies, 50 por dominio y 4096 bytes por cookie.

Tests: 6, todos verdes. Uno de ellos destapó un bug real en mi primera versión
(comparaba el último carácter del cookie-path en vez del siguiente del request);
corregido según RFC 6265 §5.1.4.

## 3. Presupuesto de frame / sin repintados redundantes

`src/frame_budget.blood`: clave de contenido `url|WxH@scroll`, `dirty`,
`invalidate`, y contadores `frames`/`repaints`/`skipped`.

Está **conectado al shell real** (`src/main.blood`, rama `.Draw`): solo se sube
el bitmap y se repinta cuando `FrameBudget.begin` dice `Repaint`.

### Prueba ejecutada

```
$ ./cruor --frame-probe
frame-probe: frames=7 repaints=3 skipped=4 ratio=42%
  load=repaint upload=true
  idle1=skipped upload=false
  idle2=skipped upload=false
  scroll=repaint upload=true
  idle3=skipped upload=false
  reload=repaint upload=true
  idle4=skipped upload=false
```

- Carga → repinta y sube.
- **Dos frames idle → saltados, sin subir textura.**
- Scroll → repinta (cambia la clave).
- Idle → saltado.
- Reload (`invalidate`) → exactamente un repintado.

El binario imprime el resumen al salir:
`ui exit N · frames=F repaints=R skipped=S (P%)`.

## 4. Estado de la barra

La barra muestra `status · HTTP · WxH · N links · N scripts` (o
`scripts: <error>` si falla un script), así que el usuario ve cuántos `<script>`
inline se ejecutaron; `<title>` alimenta el título de la ventana.

## Limitaciones declaradas

- **Actualizado tras W7/W8:** la caché HTTP y las cookies **sí persisten en
  disco** en `.cruor-data` (`src/http_disk.blood`, `src/w7_disk_tests.blood`) y
  están conectadas a `--ui`; múltiples `Set-Cookie` por respuesta y
  `--allow-private-ips` (opt-in, default `false`).
- No hay `Vary` ni caché de subrecursos con revalidación (solo el documento).
- `Max-Age`/`Expires` con valores gigantes y envenenamiento de caché por
  credenciales quedan registrados en la auditoría R2 (`AUDIT-2026-12-24-R2.md`).
- El presupuesto de frame cuenta decisiones, no mide latencia de GPU.
