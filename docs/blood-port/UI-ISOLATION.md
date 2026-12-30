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

### Reglas del padre frente a un hijo hostil

- Contextos de recurso: sólo el documento y las hojas que el padre ha servido;
  las lecturas locales no salen del directorio del documento.
- Navegación pedida por el hijo: http(s) con las reglas normales; una ruta
  local exige documento local, GET y una activación generada por el padre.
- Cada carga o evento tiene un plazo total (30 s) y un tope de rechazos por
  cuota; el envío al hijo no bloquea indefinidamente.
- `fetch`: política, preflight y CORS en cada salto de redirección.
- La CSP de cabecera viaja en el campo `csp` de `Load`.
- Sandbox: señales y `prlimit` sólo sobre el propio proceso; el hijo hereda
  únicamente stdio y el socket IPC. Prueba con procesos reales:
  `tools/sandbox_confine_test.c`.

## 2. Protocolo (extensión compatible de `sandbox_protocol`)

Se mantiene la versión 1 y los mensajes existentes (`Open`, `Snapshot`,
`Eval`, `Close`, `Ping`, `SetPolicy`). Se añaden:

- `In.Load { html: Vec<u8>, url, base, width, now_ms, storage, csp }`
- `In.Resource { req_id, kind, status, url, local_path, bytes }`
- `In.Event { kind, x, y, value, now_ms }` (entrada/ticks)
- `Out.Request { req_id, kind, context, url }`
- `Out.Doc { meta }` (JSON acotado: título, enlaces, controles, hit-boxes)
- `Out.Pixels { w, h, offset, total, bytes }` (RGBA troceado, contiguo)
- `Out.Storage { data }` (localStorage actualizado)

Los frames pueden superar 64 KiB: el emisor parte el wire en trozos
`<= WORKER_MAX_MSG`; el receptor ya reensambla por longitud. El cuerpo de un
frame está limitado a `SANDBOX_MAX_FRAME_BYTES` (16 MiB) y los píxeles viajan
en trozos contiguos de 256 KiB con tope total de 128 MiB.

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

- Tests puros de protocolo/meta/validación de recursos y de hijo hostil
  (frames truncados/gigantes, tags/tipos desconocidos, origen falso y exceso
  de peticiones/bytes).
- Prueba con proceso real: `cruor --isolation-probe` lanza el hijo sandbox y
  comprueba que `open("/etc/passwd")` y crear/conectar sockets fallan dentro
  del hijo, render con fuentes del padre, localStorage hidratado/exportado,
  timer por tick, fetch por IPC, evento de entrada y kill + respawn.
- `cruor --isolation-compare <page> [width]` compara píxeles, metadatos e
  interacción (teclado/click) con y sin aislar. Medido: 8 fixtures, las 3
  páginas guardadas (`arch_wiki`, `debian_intro`, `curl_se`) y fixtures e2e:
  0 bytes distintos, misma altura/links/controles/hit-boxes e interacción igual.

## 5. Estado y límites conocidos

- **Modo por defecto**: `--ui` aísla por defecto. `--no-isolation` vuelve al
  proceso único con aviso explícito por stderr. `--isolated` sigue aceptado.
- **Fuentes**: el padre lee las fuentes del sistema (y `@font-face` por
  subrecursos) y las envía al hijo; el texto aislado sale píxel a píxel igual.
- **Porciones 1–5**: estática, subrecursos, entrada/scroll/formularios
  (incluido POST y `<base href>`), JS vivo (timers, fetch/XHR y localStorage
  por IPC) y crash/recarga están cableadas. El fetch del padre tiene un único
  punto de llamada (`iso_parent_fetch`) para adaptar credentials/CSP/SRI.
- **Origen y red**: el padre deriva página, cookies y almacenamiento de su
  propio estado; rechaza contextos cross-origin y orígenes de fetch del hijo.
  `iso_parent_fetch` aplica credentials/CORS/preflight, CSP connect-src,
  mixed content, IP validada (`CruorLookup`) y Set-Cookie (HttpOnly nunca se
  expone al hijo).
- **Límites por shortcut**: documento/recurso 8 MiB (CSS 2 MiB, script
  512 KiB), frame 16 MiB, meta 500 KiB, bitmap 128 MiB, 256 peticiones y
  64 MiB totales por carga, timeout de carga 10 s y handshake 5 s. Tests en
  `ui_isolation_tests.blood`.
- **Shell diario**: sesión persistente (`session.tsv`), historial persistente
  (`history.tsv`), buscar/zoom, copiar/pegar, menú contextual (Shift+F10 y
  botón derecho), cerrar/reabrir pestaña y atajos (Ctrl+C/V/R/Shift+R/F5,
  Alt+←/→, Ctrl+1..9, PageUp/Down, Home/End). Tests en `shell_daily_tests.blood`.
- **Pendiente conocido**: `--no-isolation` no aplica Landlock (comportamiento
  legado documentado); WOFF2 sigue fuera de alcance.

## Page dialogs

`alert`, `confirm` and `prompt` block the child. Script execution has no
capabilities, so the child runs it on a copy of its state; on the first
unanswered dialog it sends a `Request` of kind 6, waits for the parent (with no
timeout while the parent lives), discards the copy and runs again with the
answers so far. Only the last run is painted and only it can issue fetches.

The parent stays responsive: it shows the question in chrome, excludes the
waiting time from the exchange deadline, shows at most 4 dialogs per document
between user gestures (further ones are cancelled) and kills the child when the
tab is closed or reloaded. Headless runs cancel every dialog. Each tab owns its
renderer, so input never reaches another tab's document.
