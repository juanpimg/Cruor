# Aislamiento del shell `--ui` (proceso por documento)

> Estado: **experimental, tras `--isolated`**. El modo por defecto del shell
> (`--ui`) sigue en un solo proceso; ver «Límites» al final para lo que falta
> antes de invertir el valor por defecto.

## 1. Modelo de amenaza y reparto de autoridad

El proceso **padre** conserva la ventana (`ui.WindowHost`), la red
(`http.Client`), las cookies (`CookieJar`), la caché y el disco. El proceso
**hijo** (uno por documento) ejecuta parse HTML, CSS, JS, layout y raster, y
**no** tiene autoridad de red, disco ni ventana.

```
padre (ventana, red, cookies, disco, política de egress)
  │  AF_UNIX SOCK_STREAM (fd 3 en el hijo) · frames tipados
  ▼
hijo `cruor --renderer-worker`
  ├─ Landlock deny-all (0 reglas de fichero) + seccomp + rlimits
  ├─ parse → estilo → JS → layout → raster (en memoria)
  └─ pide recursos (CSS, imágenes, scripts) por IPC; el padre decide
```

- **Fallo cerrado**: el hijo aplica `worker_apply_sandbox()` antes de atender
  IPC. Si Landlock/seccomp/rlimits no se instalan, sale con código 1 y el padre
  no renderiza. El padre exige un `Ping`/`Pong` de arranque con timeout; si no
  llega, mata el hijo y muestra la página de error.
- **Hijo hostil**: el padre valida **todo** mensaje entrante: tipo de tag,
  versión, tamaño de frame y de campo, `id` de correlación, `kind` de recurso,
  longitud y esquema de URL/origen, contigüidad y tamaño total de píxeles, y
  límites de peticiones/bytes. Cualquier violación cierra el hijo (fail closed).
- **Recursos**: el hijo pide por IPC `(kind, context, url)`; el padre resuelve
  la URL, aplica `--allow-private-ips`/política de egress, omite trackers,
  añade cookies del `CookieJar` y limita bytes y número de peticiones. Para
  páginas locales sólo lee rutas confinadas al directorio del documento. El
  hijo recibe los bytes y los escribe en un `std.sys.MemFs` en memoria; así el
  render puro existente funciona sin tocar `Fs` real ni red.
- **Crash/colgado**: `recv` con deadline; si el hijo muere o no responde en el
  plazo, el padre lo mata/reap y la pestaña muestra una página de error local
  (generada por el padre, sin contenido web). El bucle de ventana sigue vivo y
  `Reload` relanza un hijo nuevo.

## 2. Protocolo (extensión compatible de `sandbox_protocol`)

Se mantiene la versión 1 y los mensajes existentes (`Open`, `Snapshot`,
`Eval`, `Close`, `Ping`, `SetPolicy`). Se añaden:

- `In.Load { html: Vec<u8>, url, base, width, now_ms, storage }`
- `In.Resource { req_id, kind, status, url, local_path, bytes }`
- `In.Event { kind, x, y, value, now_ms }` (entrada/ticks)
- `Out.Request { req_id, kind, context, url }`
- `Out.Doc { meta }` (JSON acotado: título, enlaces, controles, hit-boxes)
- `Out.Pixels { w, h, offset, total, bytes }` (RGBA troceado, contiguo)
- `Out.Storage { data }` (localStorage actualizado)

Los frames pueden superar 64 KiB: el emisor parte el wire en trozos
`<= WORKER_MAX_MSG`; el receptor ya reensambla por longitud. El cuerpo de un
frame sigue limitado a `SANDBOX_MAX_FRAME_BYTES` (1 MiB).

## 3. Porciones verticales (orden de implementación)

1. **Estática por hijo**: `--isolated` carga el HTML en el padre, lo envía al
   hijo, éste renderiza en `MemFs` y devuelve meta + píxeles; el padre pinta y
   conserva enlaces/scroll.
2. **Subrecursos**: el hijo escanea `<link rel=stylesheet>`, `<img>`,
   `<script src>`, `@import` y `url(...)` de CSS; pide cada recurso por IPC; el
   padre aplica política/cookies/caché y responde; el hijo los materializa en
   `MemFs` y renderiza con ellos.
3. **Entrada, scroll y formularios**: scroll y clics de enlace en el padre
   (con la meta del hijo); eventos de teclado/click de controles y formularios
   reenviados como `In.Event` al hijo, que muta su DOM y devuelve nuevo
   render.
4. **JS vivo, fetch y localStorage**: el `ScriptHost` vive en el hijo; el
   padre envía ticks (`In.Event` `tick`), el hijo pide `fetch` por IPC y
   `localStorage` se hidrata/guarda a través del padre (origen validado).
5. **Crash y recarga**: muerte/timeout del hijo ⇒ página de error local y
   `Reload` funcional; sin afectar a la ventana ni al proceso padre.

## 4. Verificación

- Tests puros de protocolo/meta/validación de recursos (sin FFI).
- Prueba con proceso real: `cruor --isolation-probe` lanza el hijo sandbox y
  comprueba que `open("/etc/passwd")` y crear/conectar sockets fallan dentro
  del hijo, que el handshake y un render real funcionan, y que matar el hijo
  se detecta como error recuperable.
- `--ui --isolated <url>` manual contra fixture local.

## 5. Límites conocidos (estado actual)

- Se activa sólo con `--isolated`; no es el modo por defecto.
- Límites de tamaño por shortcut: documento 512 KiB, recurso 512 KiB, meta
  60 KiB, bitmap 64 MiB, timeout de carga 10 s (tests fijan cada límite).
- Porción 1 y 2 completas; porciones 3–5 según lo indicado en el reporte de
  entrega (ver sección «Estado» al pie cuando se actualice).
