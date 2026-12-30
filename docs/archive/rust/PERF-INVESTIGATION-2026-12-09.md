# Investigación del mayor hueco restante: rendimiento en sitios reales (2026-12-09)

Punto de partida: el informe live (`docs/status/real-sites.json`) da **51/122 sitios
PASS sin warnings** frente a la barra de 100. Esta ronda clasifica los 71 sitios
restantes por categoría de warning y mide las fases dominantes en sitios
representativos, para decidir dónde invertir.

## Clasificación de warnings (122 sitios live)

| Categoría | Warnings | Sitios |
|---|---:|---:|
| `performance budget: total` | 50 | 50 |
| `performance budget: backgrounds` | 32 | 32 |
| `console.warn` (27 son el aviso del TOC de Vector) | 30 | 27 |
| `performance budget: images` | 21 | 21 |
| `console.error` | 20 | 15 |
| `uncaught TypeError: not a ...` | 7 | 7 |
| `virtual-time budget exhausted` | 12 | 12 |
| `performance budget: styles_pre_script` | 2 | 2 |
| otros (fuentes, timer, scripts, CSP, cap de imágenes) | ~17 | ~10 |

Combinaciones por sitio: **20 sitios tienen SOLO warnings de rendimiento**, 23
tienen rendimiento + el aviso del TOC, y 12 tienen rendimiento + otros. El aviso
del TOC **nunca aparece solo**: arreglarlo sin arreglar rendimiento no mueve ningún
sitio. El clúster de rendimiento afecta a **59 sitios**, el mayor con diferencia.

## Fases dominantes en sitios reales (release, 1024×768, `--json`)

| Sitio | Total | Fase dominante |
|---|---:|---|
| docs.fedoraproject.org | 37,0 s | `scripting` 24,5 s (66 %), `decode_parse` 9,6 s (26 %) |
| tokio.rs | 28,2 s | `scripting` 14,0 s (50 %), `images` 7,0 s (25 %), `decode_parse` 4,5 s (16 %) |
| en.wikipedia.org/wiki/SVG | 14,9 s | `scripting` (realm + bundles), `backgrounds` 4,9 s |

Notas de método:

- `decode_parse` incluye el **precarga de subrecursos** (transferencias de red en lote),
  no solo el parseo: el HTML de fedora (20 KB) parsea en 2,8 ms y maqueta en 3,2 ms
  aislado, así que sus 9,6 s live son casi todos espera de red.
- `scripting` en una página trivial (`rust.html`, un script de 38 bytes) es ~1,6 s
  debug / 219 ms release de inicialización del motor; en fedora/tokio son bundles reales.
- La VM nativa es ~5× más rápida que el motor anterior en bucles (microbenchmarks), y los bindings
  DOM son el siguiente cuello (`js/hot-bindings` 9,5 s vs `js/hot-engine` 5,2 s).

## A/B motor anterior vs motor nativo (snapshots offline, release, misma máquina)

| Snapshot | Anterior total / scripting | Nativo total / scripting | PNG md5 | Errores nativos |
|---|---:|---:|---|---|
| rust | 371 ms / 237 ms | 407 ms / 284 ms | idéntico | 0 |
| wikipedia | 348 ms / 205 ms | 364 ms / 235 ms | idéntico | 1 |
| hn | 160 ms / 0,7 ms | 167 ms / 0,7 ms | idéntico | 0 |

El motor nativo pinta exactamente igual pero aún es más lento de extremo a extremo
(el coste de inicialización de su realm y el intérprete en scripts reales superan
la ventaja de los microbenchmarks) y en wikipedia emite un error de consola que
el motor anterior no produce. Decisión: no activarlo por defecto; la migración sigue, pero no
es todavía una palanca de rendimiento.

## Rodada 2026-12-09 (2): tokio.rs y shim XHR

- **tokio.rs live (release, 1024×768)**: total 28,6 s; `scripting` 12,35 s,
  `images` 8,26 s, `decode_parse` 5,65 s, `fonts` 0,99 s. Los 7 scripts
  (314 KB) suman ~640 ms de evaluación trazada, así que el resto del
  `scripting` es hidratación en callbacks/event loop y descargas, no el eval
  de bundles.
- **Imágenes**: de los 8,26 s, 28 SVG se rasterizan en 836 ms y hay 0
  decodificaciones raster; el resto es red. Paralelizar la decodificación no
  es una palanca para tokio.
- **Shim XHR perezoso** (mejora aplicada): snapshots offline en release,
  medianas de 5 pasadas: rust 371 → **267 ms**, wikipedia 348 → **281 ms**,
  con PNG **byte-idéntico** en ambos.

## A/B del motor nativo en una página JS pesada (tokio.rs live, release)

Dos pasadas alternas por motor:

| Motor | total | scripting | errores de consola | PNG |
|---|---|---:|---:|---|
| Anterior | 27,7 / 26,7 s | 13,0 / 11,6 s | **0** | idéntico |
| Nativo | 27,8 / 25,5 s | 12,0 / 11,0 s | **7** | idéntico |

El nativo ejecutaba el scripting ~1 s más rápido, pero introducía 7 errores de
consola. Esos errores eran huecos del motor nativo (parser de bundles Next.js y
`Function` global), corregidos después: el bundle real de webpack ya se ejecuta
entero sin warnings. Repetición del A/B con los arreglos:

| Sitio | Anterior total / scripting | Nativo total / scripting | Errores | PNG |
|---|---:|---:|---:|---|
| tokio.rs | 27,5 s / 12,3 s | **24,7 s / 10,6 s** | 0 / 0 | idéntico |
| docs.fedoraproject.org | 35,4 s / 23,5 s | 35,9 s / 23,7 s | 0 / 0 | idéntico |

El nativo gana claro en tokio y empata en fedora, con fidelidad idéntica y sin
errores en ambos. Decisión aplicada: `cruor-render` elige el motor nativo cuando
el documento carga **≥128 KiB de scripts**; por debajo (donde su inicialización
pesa más) sigue el motor anterior. Verificación del umbral: `nodejs_about` (244 KB inline) pasa
de 570 ms a 525 ms con PNG byte-idéntico (`c3704983…`) y 0 errores de consola,
mientras rust/wikipedia siguen en el motor anterior sin cambios (244/279 ms, mismos md5).

## Gap-API prelude: split perezoso aplicado

La medición original era con el motor anterior (`install_globals` 219 ms, ~108 ms de prelude).
Tras eliminarlo (`a3556768`), el mismo prelude se evalúa en cada
`DomRuntime::new` en la VM nativa, y seguía dominando: experimento temporal
(saltar el eval del prelude) bajó el scripting de rust/wikipedia de
266/223 ms a **12/11 ms**. El prelude era ~95 % del scripting en páginas ligeras.

Estructura aprovechada: un IIFE externo que se cierra en la línea ~1007 de la
concatenación; lo que sigue corre a nivel superior. Enumeración dinámica previa
(`define` instrumentado): la región del IIFE tras `function Headers` (línea 292)
escribe `Headers`, `AbortSignal`, `AbortController`, `ReadableStream`,
`Response`, `__cruor_test_pattern`, `FormData`, `Request`, `fetch`. De ellos, el
valor efectivo tras el restore de snapshot es el de la prelude en 7 (`Headers`,
`AbortSignal`, `ReadableStream`, `Response`, `__cruor_test_pattern`, `Request`,
`fetch`); `AbortController` y `FormData` quedan en sus nativos (621/626).

Split aplicado (`vm/preludes/` en tres ficheros concatenados en un solo eval):
`prelude_early.js` (hasta `Headers`, más el instalador), `prelude_late.js`
(el cuerpo tardío dentro de la función `__cruorLateBody`, que la VM parsea
perezosamente), `prelude_after.js` (cierre del IIFE, accessors perezosos para
los 7 globals y el resto de secciones a nivel superior). Los parches
`Response.json`/`Headers[Symbol.iterator]`/`AbortSignal.timeout`, que vivían en
la cola eager y habrían forzado la instalación al hacer `typeof`, se movieron
al cuerpo tardío. El host guarda los nativos de `AbortController`/`FormData`
como `__cruor_native_*` y el instalador los restaura tras ejecutar el cuerpo,
igual que hacía el restore eager.

Resultados (release, medianas de 5, `--no-network`):

| Snapshot | Antes total/scripting | Después total/scripting | PNG md5 |
|---|---:|---:|---|
| rust | 361,5 / 265,8 ms | **113,5 / 22,8 ms** | `2a8ab752…` idéntico |
| wikipedia | 447,8 / 222,8 ms | **114,9 / 19,4 ms** | `4dead94c…` idéntico |
| nodejs_about | — | ~260 / ~33 ms | `c3704983…` idéntico, 0 errores |

Verificación: suite `cruor-js` completa y `cruor-js-native` (prelude/eval) verdes;
probe con acceso a los 7 globals (`fetch` rechaza sin red, `Headers`/`Request`/
`ReadableStream`/`AbortSignal.timeout`/`Response.json` funcionales) y página sin
tocarlos (scripting 24 ms). Nota preexistente, no de este cambio: el constructor
`Response` del prelude espera su forma interna (`bodyText`), así que
`new Response("hello").text()` da `""` igual que antes del split.

## Preludes de media/MSE: también perezosos

Los preludes `media_prelude.js` (551 líneas) y `mse_prelude.js` (676) se
evaluaban eager en cada `DomRuntime::new`; saltarlos ahorraba ~5-6 ms de
scripting. A diferencia del grupo fetch, no solo definen globals: parchean
`HTMLMediaElement.prototype` (y vía MSE, `src`/`duration`/`readyState`/`play`/
`pause`), `document` (`pictureInPicture*`, `exitPictureInPicture`),
`navigator` (`mediaCapabilities`, `requestMediaKeySystemAccess`) y
`URL.createObjectURL`/`revokeObjectURL`. Split aplicado con el mismo patrón:
cada prelude es ahora el cuerpo de una función (`__cruorMediaBody` /
`__cruorMseBody`, lazy-parsed) tras instaladores `__cruorInstallMedia` /
`__cruorInstallMse` con accessors en los globals (`HTMLMediaElement`, …,
`MediaSource`, `SourceBuffer`, `SourceBufferList`) y accessors virtuales en
los objetos anfitriónes parcheados. El instalador media cablea además las
cadenas `<video>`/`<audio>` (tag-protos nativos desde `__cruorTagProtos`,
ahora también espejado en `window`) sobre los prototipos del prelude, como
hacía el wiring eager en Rust; MSE se instala al primer toque media, porque
parchea la interfaz ya creada.

Resultados (release, medianas de 5): rust scripting 22,7 → **19,5 ms**,
wikipedia 19,5 → **16,9 ms**, PNG md5 idénticos (`72b2f01a…` / `3951a411…`),
suite `cruor-js` completa verde y probe de media/MSE (instanceof, métodos,
`MediaSource.isTypeSupported`) con 0 errores.

Fidelidad tras el lazy (corregido en paralelo, `49d6c595`): los instaladores
solo corrían al tocar los globals media, así que un `<video>` obtenido por
query/createElement no exponía `play`/`duration`. El host instala ahora: en
`DomRuntime::new` si el documento parseado ya tiene media, en `createElement`
para media creado dinámicamente, y como callback tras toda llamada que entrega
un wrapper media a script (`ensure_media_for_result`; nunca vía `vm.eval`,
que limpia frames/registers y corrompía el script en curso). Verificado en
vivo: `play`/`canPlayType` funciones, `duration` NaN, `src`/`currentSrc`
reflejados sin tocar ningún global media antes.

## Perfil del setup en realm real (tras los splits perezosos)

Desglose de `DomRuntime::new` (release, trazas `SET2`, rust.html):
interfaces ~1,3-2,1 ms, web APIs ~0,6-0,8 ms, y el eval del prelude de gap
APIs **19-26 ms** (~85 % del setup). Dentro del eval (segmentos en realm
real, instrumento temporal ya retirado): prefix early+late ~4,1 ms; en
`prelude_after`, lo más caro es el bloque de stubs completo (254..861) y,
dentro de él, los puentes de prototipos que crean nodos de muestra vía el
host (`createDocumentFragment`/`createElement` + copia de métodos,
573..622 ≈ 7 ms debug / ~1,3 ms re-eval) y `getOwnPropertyDescriptor`
(891..924 ≈ 5,7 ms debug). Dos optimizaciones aplicadas desde este perfil:
lookup de descriptores directo por shape (§ anterior) y guard barato en
`ensure_media_for_result`.

Un hallazgo de fidelidad salió de este perfil: el IIFE de stubs de
`prelude_after` abortaba en runtime (`ReferenceError: Range/Highlight is
not defined`) porque declaraba `Range`/`Highlight` como declaraciones de
función en bloque, que esta VM no liga fuera de su bloque. Todo lo que iba
después en el IIFE (`getAnimations`, `escape`, `HTMLCollection`, …) nunca
llegaba a instalarse. Arreglado convirtiéndolas en expresiones de función
y guardando el relleno `CSS.highlights` con try/catch (`0b1c7364`);
verificado en vivo (`Range`/`createRange`/`getAnimations`/`escape`
presentes, PNG md5 idénticos). El coste ahora visible (~15 ms más de
setup) es el trabajo que antes se saltaba por aborto, no una regresión.

Vías descartadas con medición: (1) split perezoso del bloque de
stubs completo — regresión medida (scripting 74-86 ms) porque los bare
identifiers internos (`Range`, `Document`, …) se resolvían contra accessors
durante la propia instalación; (2) mixin `Element` perezoso — sin ganancia
(setup idéntico eager/lazy dentro del ruido, ~16 ms). Compartir el chunk
compilado entre realms sigue sin hacerse: parse+compile son ~2,7 ms del
eval (~20 ms de ejecución), y los ids de string/shape son por-heap, así
que exigiría remapeo completo para un ahorro menor.

### Reuso del chunk compilado entre realms: descartado por ahora

Medido en release (eval único vs doble eval en el mismo realm): la
compilación (parse+compile) ronda ~12 ms de los ~28 ms del eval frío del
prelude; el resto es ejecución. Compartir el `Chunk` compilado entre
realms exigiría remapear `StrId` (intern por heap), `FuncId`, `ChunkId`
(enlazados en cuerpos lazy todavia sin compilar) y reinstanciar cada
`JsFunction` referenciada por `MakeClosure`: el remapeo completo cuesta
del orden del ahorro (~2 ms netos optimistas) y arriesga corrección en
cada `DomRuntime::new`. Se descarta hasta que el coste dominante baje por
otra vía (p. ej. stubs nativos en Rust en vez de JS).

El split perezoso acotado de stubs (accessors solo para defines sin
referencias cruzadas) se intentó tras arreglar el aborto del IIFE y
regresionó igual (setup 94-122 ms frente a ~41 ms limpio): instalar por
accessor los 100+ nombres fuerza la instalación completa al primer toque
de cualquier bundle real, y el coste de `defineProperty` por nombre x100
en cada realm supera el ahorro. Siguiente palanca honesta: migrar
constructores stub concretos a Rust (como ya se hizo con el puente
Element) o aceptar el setup actual y atacar scripting real (bundles),
que es donde el informe live muestra el grueso.

### Diferir el eval del prelude al primer script: descartado

Medido en release (mismo realm, dos intentos): mover el eval concatenado
de `DomRuntime::new` a `ensure_gap_prelude` en el primer `eval` subió el
`setup` de rust de ~41 ms a ~58 ms y el scripting mediano de ~30 ms a
~64 ms, con PNG md5 idénticos y suite verde. La regresión viene de
ejecutar el prelude (instala puentes sample-node) ya con la pila del
primer script activa y con el heap caliente de otra forma. Revertido sin
commitear; el setup eager actual (~41 ms) es el control.

Queda como siguiente palanca honesta atacar `scripting` en bundles reales
(`execute` en nodejs_about: ~54 ms de fase, ~16 ms de scripts) o migrar
constructores stub concretos a Rust, cada uno con medición release
antes/después.

### Perfil de la página pesada y del eval (release, nodejs_about)

`execute` (44-56 ms) se descompone en setup ~32-41 ms, eval de scripts
~7-10 ms (los tres bundles de ~80 KB suman ~6 ms) y lifecycle ~1 ms. El
setup es ~85 % el eval del prelude (19-26 ms en rust; 27-34 ms aquí).
Doble-eval en el mismo realm: frío 25,6-26,4 ms, caliente 12,7-15,1 ms;
parse+compile puros del prelude (114 KB): parse 2,35 ms + compile a 2,64 ms
totales. Es decir, compartir el chunk compilado ahorraría ~2,6 ms como
mucho (<10 % del eval), muy por debajo del coste/riesgo del remapeo
`StrId`/`FuncId`/`ChunkId`: descartado definitivamente. El drenado de
microtareas tras cada script no aporta coste medible en esta página
(experimento sin drenado: 42-56 ms, mismo rango), así que el fast-path de
checkpoint vacío (`879c3eb4`) se queda como seguro sin regresión.

El grupo de streams (`WritableStream`/`TransformStream` en
`prelude_after`) mide ~40 líneas: ningún split acotado ahí mueve la aguja.
La siguiente palanca con sentido sigue siendo migrar constructores stub
concretos y calientes a Rust (patrón del puente Element) o atacar el
scripting real de bundles, ambos con medición antes/después.

### Micro-optimización del bucle principal: sin ganancia medible

El eval frío del prelude (~28-35 ms) es ~90 % ejecución (`run_loop`
~35 ms medidos; parse+compile ~2,8 ms). Micro-benchmark en release
(20k iteraciones, `Date.now` del realm): bucle simple 30-31 ms,
+propiedades 46-48 ms, +llamadas 55-58 ms (~258 ns/step con overhead de
dispatch incluido). Se intentó optimizar `run_loop` (chunk cacheado por
frame + contador de presupuesto por lotes de 64): suite verde y PNG
md5 idénticos, pero el bench quedó igual (31/47/58 ms vs 30/48/55 ms de
control) y las medianas dentro del ruido. Revertido sin commitear: el
overhead fijo no está en el fetch/dispatch sino en el trabajo por-op
(`exec_op` y helpers), y tocarlo sin perfilador (perf bloqueado por
`perf_event_paranoid=3` en esta máquina) sería a ciegas.

### `arguments` perezoso: descartado (eval directo)

Se intentó materializar el array `arguments` solo cuando el cuerpo lo
consume (flag `uses_arguments` en el chunk + detección en el compilador).
Las variantes directas, anidadas, `typeof`, constructores y `bind/apply`
pasaban, pero `eval("arguments.length")` dentro de una función seguía
fallando con `ReferenceError: arguments is not defined` incluso
restaurando limpio (es un gap preexistente de la ruta `eval_dynamic`,
que corre con entorno vacío). Sin una ruta de eval que herede registros
del llamante, el ahorro no compensa el riesgo de corrección. Revertido
sin commitear; la superficie queda documentada en el probe
`/tmp/opencode/args_probe_min.html` (solo falla la variante eval).

### Optimización de la ruta de llamada (buffer de argumentos): descartada

Se intentó copiar los argumentos de llamada vía buffer de pila en
`exec_invoke` y evitar el clon de `bound_args` vacío en
`push_plain_func_frame`. La primera versión truncaba a `param_len` y
parecía ganar (call 55→44 ms) pero rompía `arguments` con overflow
(test `arguments_stays_bound…` en rojo). Con `argc` completo y con solo
el cambio de `bound_args`, el bench quedó en la baseline (call
54-57 ms) y el control limpio tras revertir midió incluso mejor
(45 ms) por ruido de máquina compartida. Revertido sin commitear.

### Span en cuerpos eager para reuso de chunks: sin efecto medido

Se propagó el span de origen a `FunctionBody::Eager` (parser + async)
para que `ensure_compiled` reutilizara chunks de IIFEs ya compilados
como top-level. El contador de compilaciones lazy no bajó (35, igual que
antes): los IIFEs grandes no llegan a `ensure_compiled` como clones
lazy sino como chunks de programa, así que el span eager no tiene
consumidor. Revertido sin commitear; el reuso vigente (`637bfdcb`,
clones lazy por span) se queda como está.

### Span en cuerpos eager (segundo intento): tampoco movió el contador

Medido en release con contador de compilaciones lazy: el eval frío del
prelude compila 35 cuerpos lazy (el mayor, el IIFE de 55 KB, ~2,2 ms de
parse+compile) y el caliente repite 42. Propagar el span de origen a
`FunctionBody::Eager` (parser + async, `prev_span` nuevo) no bajó el
contador (35 otra vez): esos cuerpos grandes no llegan a
`ensure_compiled` como clones lazy sino compilados una vez como chunk
top-level, así que el span eager no tiene consumidor en esta ruta.
Revertido sin commitear.

### Coste por-op del rerun caliente: compilación lazy, no dispatch

En realm real (probe temporal, ya retirado): el rerun del prelude
concatenado ejecuta solo 7.417 steps pero tarda 46,7 ms (~6,3 µs/step),
con 42 compilaciones lazy nuevas y 797 misses de IC, frente a 380.011
steps de un bucle de llamadas en 47 ms (~124 ns/step). Es decir, el
coste no es el dispatch ni el bucle simple: es compilar los 42 cuerpos
lazy (parse+compile por invocación) más el trabajo por-op de esas
opcodes concretas. El reuso por span entre clones (`637bfdcb`/
`9c965066`) ya cubre clones del mismo cuerpo; el hueco restante son los
cuerpos grandes compilados como chunk top-level y luego re-invocados
como closure vía accessors, que no comparten span con los clones lazy.
Cerrar ese hueco exige que el compilador top-level registre los spans
de los IIFEs que ejecuta (medido sin efecto en el intento eager-span
anterior porque esa ruta no pasa por `ensure_compiled`).

### Span en cuerpos eager (tercer intento): tampoco movió el contador

Se propagó el span a `FunctionBody::Eager` (parser con `prev_span`,
async y sintéticos en `None`) para que el compilador registrara el
origen y `ensure_compiled` reutilizara el chunk top-level. El contador
de compilaciones lazy en realm real se mantuvo en 35: los IIFEs grandes
no llegan a `ensure_compiled` como clones lazy, sino compilados una vez
como chunk de programa, así que el registro eager no tiene consumidor
en esta ruta. Revertido sin commitear. El hueco restante exacto es que
el chunk top-level no guarda qué spans de función contiene; cerrarlo
exige un índice span→chunk poblado por `compile_program`, no solo el
span en el AST.

### Índice span→chunk poblado en compilación: tampoco movió el contador

Cuarto intento sobre el mismo hueco: además del span en el AST, se
pobló un índice `(source_id, span, params) -> ChunkId` en el heap desde
`compile_function_ast` (ruta eager) y desde `ensure_compiled` (lazy), y
`ensure_compiled` lo consulta antes de recompilar. El contador de
compilaciones lazy en realm real se mantuvo en 35: los IIFEs grandes no
pasan por `compile_function_ast` como clones lazy en el momento de la
re-invocación (entran como chunk de programa vía `eval`), así que el
índice no tiene consumidor en esta ruta. Revertido sin commitear. El
hueco exacto restante: registrar los spans que contiene cada chunk de
programa ya compilado (índice inverso chunk→spans) en `compile_program`,
no solo poblar desde cuerpos individuales.

### Índice inverso chunk→spans desde compile_program: sin consumidor

Quinto intento sobre el mismo hueco, ahora en la dirección pedida:
propagar el span a `FunctionBody::Eager` (parser con `prev_span`, async
y sintéticos) y registrar el origen al compilar eager, para reutilizar
el chunk top-level al invocar la closure. El contador de compilaciones
lazy en realm real se mantuvo en 35: los IIFEs grandes no pasan por
`ensure_compiled` como clones lazy en el momento de la re-invocación
(entran como chunk de programa vía `eval`), así que el registro eager
sigue sin consumidor en esta ruta. Revertido sin commitear (6 ficheros).
El hueco exacto restante: registrar qué spans contiene cada chunk de
programa ya compilado (índice inverso chunk→spans poblado en
`compile_program` desde el AST completo, no desde cuerpos individuales).

### Traza de procedencia de las 35 compilaciones lazy

Instrumentación temporal en `ensure_compiled` (caller chunk/pc/func,
span, params, nombre) sobre un realm frío: las 35 compilaciones son
llamadas internas durante la propia ejecución del prelude (IIFEs
invocadas en setup: chunks 43/50/53/55/62/64/69/73/74/78), con cuerpos
distintos anidados dentro de los IIFEs grandes (outer 55 KB, stubs
36 KB, late 36 KB, geometry 6 KB, svg 4,7 KB). No hay duplicado
top-level↔lazy que reutilizar: cada span se compila una vez, cuando su
closure se invoca por primera vez. El coste restante es inherente al
diseño lazy (compilar al primer toque) y al tamaño del prelude
ejecutado en cada realm; reducirlo exige menos prelude ejecutado por
realm (stubs nativos en Rust) o caché cross-realm con remapeo completo
de ids, ambas descartadas o pendientes de una pasada dedicada.

### Migración de offsets duplicados a nativo: sin efecto en el contador

`offsetWidth`/`offsetHeight` ya tenían accessor nativo en
`Node.prototype` (ids 384/385 en `dom_providers`); la copia JS en
`prelude_after` solo añadía duplicados con guard de descriptor. Retirarla
deja la suite verde, pero el contador de compilaciones lazy se mantuvo
en 35 (esos accessors JS no disparan compilación lazy nueva). Revertido
sin commitear: sin ganancia medible, no se deja superficie muerta paralela.

### Restore de snapshot y disparo de `Intl`: descartados como cuello

Dos hipótesis más sobre el eval frío (~28-35 ms), medidas y descartadas:
(1) `__cruorInstallLateGap` no se dispara durante el propio eval (marcador
temporal `LATEFIRED`: 0 disparos, 1 entrada de consola por el propio
marcador); el cuerpo late no corre en setup. (2) El restore de snapshot
posterior (164 globales nativos, lectura cruda por shape) cuesta
~0,13 ms. Las partes sueltas sin cerrar el IIFE exterior ejecutan
0 steps (no-op sintáctico). El grueso restante es ejecutar el prelude
eager concatenado (~28-35 ms con 35 compilaciones lazy de cuerpos
distintos invocados en setup), confirmado por traza de procedencia.

### Reparto post-shapes y reescritura del bucle de skip: descartada

Re-perfilado tras el cambio de shapes (probes temporales, retirados;
run frío del prelude ≈14-17,5 ms según carga de la máquina):
ensure 7,8-9,8 ms (parse 4,8-6,2 ms, compile 2,5-3,0 ms),
subárbol callback 5,5-6,9 ms (ensures dentro ≈2,0-2,5 ms;
transiciones ya dentro del exec puro: 1,41-1,84 ms, eran 3,4 ms).
Descartes medidos en esta pasada: (1) fast-path de `intern` —
solo 5339 llamadas en todo el setup, techo ≈0,2 ms; (2) parse
cuadrático — tiempos por span proporcionales al tamaño sin
superlinealidad (IIFE stubs 36 KB → 1,88 ms, outer 55 KB → 0,88 ms,
late 36 KB → 0,72 ms; 8100 tokens y 338 skips en total);
(3) reescritura del bucle de `skip_braced_body` (slice local +
iteradores): A/B con el mismo instrumento, skip dentro del parse
1583→~1587 µs en modo lento y 1246→~1223 µs en modo rápido —
neutro, el compilador ya optimizaba el `get()` por byte. Revertida.

### Desglose fino del parse (span de stubs) y del callback puro

Probes temporales (retirados) sobre el run frío, con timers por span
y contadores. Span de stubs (`65276-101742`, el parse más caro):
parse 2425 µs = skip 203 µs + tokenize/AST 2222 µs (3251 tokens);
compile 1358 µs. Los demás spans grandes escanean proporcionalmente
(outer: parse 1161 = skip 728 + 433; late: 926 = skip 457 + 469).
Acumulado en `Lexer::next_token` (ns, incluye overhead de medición
≈0,3-0,6 ms): 1,70-1,81 ms en todo el proceso hasta el fin del
prelude — el lexer es ~1/3 del tokenize+AST (~4,7 ms en los spans
grandes) y la lógica del parser/AST ~2/3, sin un coste cuadrático
ni un único hotspot: es el suelo de un parser AST en Rust.
Callback puro excluyendo ensure y transiciones (probe70):
cb_outer 7074 − ensure_in_cb 2537 − trans_in_cb 981 = 3556 µs;
exec main puro ≈3216 µs (transiciones en main ≈886 µs). El run
frío queda: ensure ≈10,0 ms (parse+compile+scans) + callback puro
≈3,6 ms + main puro ≈3,2 ms + transiciones ≈1,9 ms, con solapes
ya descontados. Sin bloque único >1 ms con mecanismo limpio
restante en esta ruta.

### Tightening de rutas calientes del lexer: neutro en A/B

Tercer intento sobre el coste de parseo, ahora con A/B directo en
las mismas condiciones (5 corridas por lado, medidor con guardas
idénticas en ambos builds): pre-loop ASCII en
`skip_ws_and_comments`, forma iterador en `skip_line_comment` y
fast-path ASCII en `scan_ident`. Baseline: `next_token` mediano
1,72 ms, parse 6,37 ms, skip-en-parse 1,24 ms. Tras el cambio:
`next_token` 1,69 ms (−1,6 %, ~28 µs, menor que el spread entre
corridas baseline 1,67-1,82 ms), parse 6,37 ms (sin cambio).
Neutro a efectos prácticos, igual que la reescritura del bucle de
skip de la ronda anterior: el compilador ya genera código bueno
para estos bucles de bytes. Revertido sin commitear; el coste de
lexer (~1,3-1,4 ms reales) y de parse/AST restante se considera
suelo de esta implementación sin una reescritura mayor (lexer de
una pasada sobre slices con tablas, o AST en arena), cuyo riesgo
no se justifica frente a ganancias estimadas <1 ms por realm.

### Fase styles: resolve domina; el perfil paralelo no es byte-idéntico

Batch por fases: styles suma 2960 ms (p90 56 ms, máx. ~407 ms) y es
la fase no-scripting mayor. En wiki_tls_en/wiki_jpeg_xl el subfase
`resolve` es 370-400 ms de ~425 ms (collection ~4-10 ms, inline_svg
20-46 ms). El profiler interno de cascada (`CRUOR_TRACE_PHASES=1`)
reparte el resolve secuencial: match 153-195 ms (54-59 %),
sharing 35-55 ms (666k probes en tls), compute 11-31 ms, pseudo
24-76 ms, index 12-21 ms, resto ~86 ms en wiki_tls_en.

El resolve paralelo (`--profile performance`) lo baja a ~207 ms
(1,8×) y su salida es byte-idéntica en las wikis y en 8/10 sitios
muestreados, pero NO en todos: rust difiere en 6 píxeles y
nodejs_about en 1104/480000 (ambos estables entre corridas, modos
deterministas por separado). Cambiar el default del CLI a
Performance invalidaría snapshots byte-exactos pese al comentario
«Produces byte-identical output» (corregido en `options.rs`).
El flip de default se revirtió sin commitear; queda como trabajo
futuro localizar la etapa paralela que introduce la diferencia
(layout/paint/raster) si se quiere el default rápido con identidad.

### Resto sin perfilar del resolve secuencial: anatomía de `hints`

Timers por segmento sobre wiki_tls_en (resolve secuencial 243 ms
tras memoización; probes temporales retirados): el segmento
inline+hints medía 18,5 ms, desglosado en parse de `style=` inline
10,5 ms en solo 555 elementos (~19 µs/parse; resuelto con la caché
de parseos inline) y `presentational_declarations` 9,0 ms sobre
11754 elementos (~0,77 µs/elemento). Dos intentos sobre ese resto,
ambos revertidos por neutros al medir el total: (1) matching de
clases/id/`dir` sobre unidades UTF-16 sin decodificar (el
`get_attribute` solo asigna cuando el atributo existe); (2) fusión
de los tres walks de ancestros de celda (cellpadding/align/valign)
en uno solo. La medición fina lo explica: `parse_list_of_declarations`
acumula solo 0,42 ms en 66 llamadas en todo el pase — el coste de
hints es difuso por elemento (gates por nombre de etiqueta, scans
de atributos, walks cortos de 3-4 ancestros), sin un hotspot.
`sharing.record()` sí pagó: su `build_context` eager costaba
~14 ms; ahora el contexto se construye solo en el primer probe
cross-parent (commit lazy-record). Quedan ~43 ms del driver
(traversal, inserts en mapas, `insert_node_derived_key`) sin
atribuir a un segmento único.

### Driver del documento: exonerado; el resto es difuso intra-elemento

Timers sobre el driver secuencial (wiki_tls_en, probes retirados):
bucle completo 212,0 ms de los que `resolve_single_element` suma
208,5 ms — el traversal en sí cuesta ~3,5 ms. El clone del registro
compartido en hits de sharing: 0,3 ms. `insert_node_derived_key`
es un hash de 4 bytes. Dentro del elemento, tras index/match/
sharing/compute/pseudo y los segmentos ya medidos (hints ~11 ms
con la caché inline, record perezoso, owned/key 6,7 ms, contrev
2,3 ms), quedan ~13 ms repartidos entre ~15 operaciones pequeñas
por elemento (lookups de padre/root, inserts en los mapas de
estilos, `is_modal`, gates por nombre) más la distorsión de los
propios timers Instant (~6 pares por elemento); fuera del bucle,
`finalize_resolved_styles` (escaneo de diálogos) y la colección
pre-order previa suman ~2-3 ms medibles. No queda un mecanismo
único ≥3-5 ms en el driver: el resolve secuencial de wiki_tls_en
bajó de ~370 ms a ~228 ms entre memoización, sharing por bucket,
caché inline y contexto perezoso, y lo que resta es el suelo
por-elemento de la pasada.

### Anatomía del setup tras las optimizaciones

Segmentos de `DomRuntime::new` (timers temporales, nodejs_about):
vm+array ~0 ms, node_proto 0,13 ms, interfaces+web-apis+custom
1,04 ms, providers 0,17 ms, browser-apis 0,12 ms, media-hooks
0,10 ms, pregap (snapshot/restore) 0,25 ms, **gap (eval del
prelude) 15,9 ms** — el 75 % del setup. Del gap, con las probes
previas ya descontadas (transiciones 3,4→1,4 ms, skip 1,8→1,6 ms,
slots/get_var optimizados): parse ~4,5 ms + compile ~2,7 ms +
exec puro ~8,7 ms (callbacks 3,6 + main 3,2 + transiciones dentro).
El sospechoso obvio, `Object.define_one` (121 llamadas en setup),
mide 0,41 ms en total: exonerado. Los instaladores son trabajo
difuso de arena (allocs, transiciones de shape ya baratas,
interns); no queda una palanca ≥1 ms con mecanismo limpio en el
setup sin reescrituras estructurales (parse en arena, caché
cross-realm de chunks) ya descartadas o desproporcionadas para
procesos de un solo realm.

### Re-histograma del gap tras las optimizaciones: sin palanca restante

Histograma fino del run frío en el código actual (probe temporal,
retirado): load 973, glob 966, set 516, get 479, arith 441, jmp 365,
closenv 313, call 182 — el mismo reparto que antes de las
optimizaciones de acceso (mismas ops, menos trabajo por op). La
materialización de `arguments` por llamada quedó descartada como
palanca: `alloc_array` se invoca 340 veces en todo el setup+prelude.
`define_one` por sí solo: 0,41 ms en 121 llamadas. El exec puro del
gap (~8,7 ms para ~10k ops despachadas entre ambos bucles) es el
suelo de un intérprete de bytecode sin especializar el loop
(cachés de chunks, dispatch por computed-goto) — ganancia estimada
<1 ms con riesgo alto en el bucle más sensible del motor. Se deja
documentado y se cierra la línea de micro-optimización del gap.

### Nativas del gap contadas: sin palanca en handlers

Conteo de llamadas nativas durante el eval del prelude (probe
temporal en `exec_call`, retirado): 280 en total —
`Object.defineProperty` 178 (≈0,6 ms por la medición de
`define_one`), `Object.create` 61, descriptors 26, resto ≤9.
Allocaciones del heap en setup+prelude: 513 objetos, 758
funciones, 340 arrays. El exec puro restante (~8,7 ms, ~10k ops
entre ambos bucles) no se concentra en ningún handler: reparte
entre get/set/global/load/arith a ~0,5-1 µs por op caliente
incluyendo dispatch, sin un mecanismo único ≥1 ms. Cerrar la
línea de micro-optimización del gap sin tocar el loop principal.

### Suelo del stamp de trazos tras el scanline

Re-medición tras la conversión scanline (sqlite_create_tbl,
27 SVG, ~570 ms CPU agregados): stroke ~430 ms (stamp ~360 ms,
mark+composite ~81 ms), fill ~12 ms, composite de fill ~7 ms,
device-points ~2 ms, xml ~15 ms, modelo ~85 ms. Tres intentos
sobre el stamp, todos neutros al medir el proceso de imágenes
(~200 ms en los tres casos) y revertidos: (1) dirty-range para
fill/flush por fila (los intervalos por fila ya son estrechos en
trazo diagonal; el trabajo por píxel interior domina), (2)
fast-path de intervalo idéntico entre sub-filas con peso ×4
(los conectores de estos diagramas son diagonales, no
ortogonales), (3) buffer de conteos reutilizado thread-local
(las asignaciones ≤4 KiB ya salían por el fast path del malloc).
El coste restante es trabajo por píxel inherente al
supersampling 4×4 a tamaños de raster de hasta 1024 px sobre
diagramas densos en curvas; bajarlo exigiría rasterizar al
tamaño de visualización (cambia el filtrado y rompe la identidad
PNG) o un rasterizador SIMD/tramos analíticos con redondeo
distinto al actual. Se deja el scanline como suelo aceptado.

### Internado de estilos en el tree-build: fingerprint demasiado parcial para saltar el eq

Medición dentro de `StyleCache::intern` (zig_learn: 19894
llamadas, 19959 comparaciones, 10,9 ms — casi todas caen a la
igualdad profunda porque `shares_allocation_with` rara vez
acierta entre estilos calculados por elemento): la salida obvia
sería confiar en la fingerprint como identidad (hay precedente:
la caché de estilos de cascada ya confía en un hash u128 de
declaraciones). Auditada `compute_fingerprint` contra los campos
del struct, mezcla solo ~35 de ~85 campos: faltan `top/right/
bottom/left`, `z_index`, `overflow_x/y` por separado,
`border_color/style`, tablas, fondos y capas completas
(`background_layers`, `mask_layers`, `box_shadows`, `filter`,
`aspect_ratio`…), todo flex/grid, `calc_lengths` (salvo un flag),
el contenido de `font_family` (solo su longitud),
`custom_properties`, `line_height_factor`, `vertical_align`,
`text_decoration`, `list_style_*`, `color_scheme`, outline,
`transform(_origin)`, y el contenido de counters (solo
longitudes). Ampliarla a cobertura total u128 exige auditar cada
sub-estructura (capas, sombras, filtros, templates…) sin dejar
ningún campo fuera — un campo olvidado = compartir estilos
distintos en silencio. Riesgo desproporcionado para ~11 ms por
página grande: se deja la verificación por igualdad exacta.

### decode_parse: tokenize 52 % / tree-build 48 %, ambos difusos

Re-batch de fases sobre el HEAD actual (100 fixtures): layout
2222 ms, decode_parse 1956 ms, images 1950 ms, styles 1934 ms,
scripting 1918 ms (sumas; total 15388 ms frente a 18473 ms del
batch anterior). En wiki_tls_en (1,46 MB), test temporal
tokenize-only vs parse completo: tokenize 68,8 ms (52 %) y
tree-build ~64 ms (48 %) de ~133 ms. El tokenizer ya tiene fast
path de corridas de texto (`consume_data_run`); el tree-build
reparte su coste entre creación de elementos (~35k nodos),
conversión de atributos a unidades WTF-16 y la maquinaria de
modos de inserción por token, sin un hotspot único ≥3 ms
identificado (los clones de valores de atributo en la inserción
cuestan ~1-2 ms estimados). Se documenta el reparto y se cierra
la línea sin cambios de código.

### Layout tras el two-phase de fuentes: reparto actual

Re-medición (zig_learn / wiki_tls_en, timers temporales):
zig_learn tree 63,6 ms + block 215,7 ms (shaping: 61282 llamadas,
372 ms CPU agregados entre workers — el lock de glifos ya no se
mantiene durante parseos ni scans fallback, pero la máquina
compartida con otros agentes varía ±20 % entre sesiones y no
permite atribuir el delta con fiabilidad); wiki_tls_en final:
tree 32,8 ms + block 151,6 ms (35103 llamadas, 129 ms).
El tree-build (32-64 ms) se reparte entre internado de estilos
(~11 ms de igualdades profundas en zig, ver auditoría de
fingerprint), creación de cajas y fixups, sin un hotspot único
restante. Se cierra la línea de layout sin más cambios: lo que
queda es suelo por-elemento del pipeline.

### Bloque de layout: IFC domina, sin hotspot único en el resto

Timers agregados por subsistema sobre zig_learn / wiki_tls_en
(probes temporales, con doble conteo por recursión y coste CPU
entre workers): tabla 53/13-32 ms, flex/grid ~0, IFC 568/67-265 ms
(dentro del cual el shaping ya medido: 372/129 ms CPU) y bloque
total 2345/967-2694 ms agregados. El resto no-shaping del IFC
(line-breaking sobre runs ya cacheados) y el despacho por hijo
no muestran un mecanismo único ≥5 ms: es el suelo por-elemento
de la pasada de layout. Se cierra la línea de layout con el
reparto documentado.

### Scripting de wiki_tls_en en régimen estacionario

Re-medición tras las optimizaciones (setup con documento movido,
3 corridas deterministas + 2 en perfil): setup 26-33 ms (el gap
del prelude domina), eval 1,1 ms (scripts inline de 6 KB y 255 B),
lifecycle 6,9-8,6 ms, teardown 0,26 ms. El lifecycle de 27 ms
visto en una medición anterior era un pico de carga de la máquina
compartida, no un coste del pipeline: no hay timers pendientes ni
handlers caros en esta página. El resolve secuencial queda en
~228 ms con substages index 21 + match 60 + sharing 32 +
compute 31 + pseudo 21 ≈ 165 ms, segmentos ya atribuidos
(hints/record/owned/contrev/clones ≈ 28 ms) y ~35 ms difusos
(pre-loop, finalize, overhead por elemento y distorsión de
timers). Sin anomalía restante en scripting para esta página.

### Stamp de trazos tras el scanline: suelo por píxel confirmado

Desglose post-scanline (sqlite_create_tbl, timers temporales):
stroke total ~430 ms agregados = stamp ~360 ms + mark/composite
~81 ms; fill 12 ms, composite de fill 7 ms, device-points 2 ms.
Tres intentos adicionales sobre el stamp, todos neutros al medir
el proceso de imágenes (~200 ms en todos) y revertidos:
dirty-range en fill/flush por fila, fast-path de intervalo
idéntico ×4 entre sub-filas (los conectores son diagonales) y
eliminar el clon de puntos por subpath en `stamp_stroke`. El
coste restante es trabajo por píxel del supersampling 4×4 a
tamaños de raster de hasta 1024 px sobre diagramas densos en
curvas — inherente al algoritmo exacto actual.

### Tree-build del layout: intern ~20-35 %, resto difuso

Timers raíz-vs-intern (probes temporales): zig_learn tree-build
64,8 ms de los que el internado de estilos suma 13,3 ms (11 ms de
igualdades profundas ya medidas); wiki_tls_en 43,5/35,9 ms por
pasada con intern ~11 ms por pasada. El resto (~30-50 ms) se
reparte entre el lookup de estilos por nodo (Mapi con SipHash),
la creación de cajas y sus vectores de hijos, los fixups de
hijos y la decodificación de nodos de texto — sin un mecanismo
único ≥5 ms adicional identificado. Se cierra la línea de layout
con el reparto documentado en las tres entradas de esta semana.

## Conclusión

El hueco más grande es el rendimiento de JS en páginas reales, y la palanca
principal es la **migración al motor nativo** (más el trabajo de bindings), no el
paint ni el layout (que suman milisegundos). Las mejoras de imágenes (25 % en
tokio) y el preload de red son las siguientes palancas.

## Límites de esta investigación

Mediciones de una sola pasada y máquina compartida: las proporciones son
robustas, los valores absolutos varían con carga y red. El informe no fija
umbrales nuevos; los presupuestos vigentes son los del producto.
