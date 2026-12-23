# Ronda de rendimiento 2026-12-10

Cifras **conseguidas** en esta máquina (2 vCPU, 3.8 GiB), build `--release`,
HEAD `bf7151f1`. No sustituyen la baseline r36; son un A/B local intercalado.

## Cambios

1. **Fragmentos HTML sin clonar el documento** (`cruor-html`).
   `parse_fragment_into` parsea el fragmento en una arena temporal y lo importa;
   antes clonaba el documento completo en cada `innerHTML`/`outerHTML`/`document.write`.
2. **Relleno y composición SVG** (`cruor-svg`).
   Lista de aristas activas y rango vertical por forma (byte-idéntico), camino
   rápido para píxeles interiores de un span, y salida directa para alpha opaco.
3. **Dibujo de imágenes 1:1** (`cruor-raster`).
   Copia directa cuando el rect es entero y del tamaño intrínseco; el muestreo
   bilineal evita `pixel()`/`round()` por canal.
4. **Precarga y fuentes** (`cruor-render`).
   Las imágenes ya no se precargan antes de parsear (bloqueaban el arranque);
   se elimina el `eprintln!` de depuración del preload; el barrido de codepoints
   de webfonts se omite si no hay `@font-face`, y el sondeo de tamaños de imagen
   usa un lote concurrente en vez de una petición por imagen.

## Resultados

### Corpus de 100 snapshots, `--no-network --no-scripting` (1 pasada)

| Métrica | Antes | Ahora | Ratio |
|---|---:|---:|---:|
| total, mediana | 349,0 ms | 258,4 ms | **1,35×** |
| total, suma | 48.155,7 ms | 37.264,9 ms | **1,29×** |
| `images`, suma | 15.795,2 ms | 10.162,3 ms | **1,55×** |
| `raster`, suma | 2.241,0 ms | 1.927,3 ms | 1,16× |

**0/100 PNG con md5 distinto**. Mayores mejoras: `sqlite_create_tbl` 2,05×,
`sqlite_expr` 1,79×, `wiki_tls` 1,75×, `rust_async` 2,64×.

### SVG aislado (63 KiB, 259 paths; 5 pasadas)

| Caso | Antes | Ahora |
|---|---:|---:|
| SVG trivial 800×600 (directo) | 289,8 ms | **81,2 ms** |
| mayor SVG de SQLite (directo) | 410,0 ms | **360,7 ms** |
| página con el SVG trivial | 140,8 ms | **74,6 ms** |

### `innerHTML` sobre un DOM de 8.000 nodos (300 escrituras)

| Métrica | Antes | Ahora | Ratio |
|---|---:|---:|---:|
| total | 1.984 ms | 711 ms | **2,8×** |
| `scripting` | 1.331 ms | 37 ms | **36×** |

Mismos 8.001 display items y 0 errores de consola.

### Live (release, 1024×768, una pasada)

| Sitio | Precarga imágenes ON | OFF | `decode_parse` |
|---|---:|---:|---:|
| tokio.rs | 26,59 s | **18,13 s** | 5,30 s → 0,68 s |
| iana.org/domains/root/db | 7,81 s | **7,39 s** | 0,82 s → 0,53 s |

### Ronda 2: cascada parcial para SVG inline

`host_style::resolve` resolvía **todo el documento** solo para leer el `color` y
la caja de los `<svg>` inline. Ahora `cruor-css` expone
`resolve_styles_for_nodes_from_collection`, que resuelve únicamente los nodos
pedidos y su cadena de ancestros (con test de equivalencia contra la pasada
completa).

| Métrica (100 snapshots) | Ronda 1 | Ronda 2 | Ratio |
|---|---:|---:|---:|
| total, mediana | 258,4 ms | **213,2 ms** | 1,21× |
| total, suma | 37.264,9 ms | **29.960,6 ms** | 1,24× |
| `styles`, suma | 4.785,3 ms | **3.678,0 ms** | 1,30× |

**0/100 PNG con md5 distinto**. `sqlite_create_tbl` baja `styles` de 335 a
96 ms; `wiki_wasm` de 1.457 a 822 ms; `zig_learn` de 2.656 a 1.552 ms. Acumulado
desde la baseline de esta ronda: total mediana 349,0 → 213,2 ms (**1,64×**).

IANA live (2 pasadas intercaladas): `styles` 2,42–2,49 s → **1,30–1,33 s**
(1,87×); total 6,8–7,1 s → **6,1–6,6 s**; PNG md5 `455245…` idéntico en las
cuatro pasadas.

### Ronda 3: instrumentación de scripting y caché del sondeo de imágenes

`CRUOR_TRACE_PHASES=1` ahora desglosa `scripting` en carga de scripts, sondeo de
imágenes y ejecución, y `images` en layout provisional, fetch y proceso. En
tokio.rs: `scripting` 7,9 s = **load 3,1 s + probe 4,8 s + execute 0,004 s**;
`images` 6,6 s = provisional 0,02 s + **fetch 5,69 s** + proceso 0,28 s (28 SVG).

El sondeo dejaba las imágenes en la caché HTTP, pero el escenario `no-cache`
obligaba a la fase de imágenes a revalidarlas **en serie** (27 entradas) y
costaba 5,7 s. Se añadió una caché de página para respuestas no-CORS del sondeo:
la fase de imágenes las consume directamente y ya no revalida.

| tokio.rs | Antes | Ahora |
|---|---:|---:|
| `images` | 6,56 s | **0,72–1,05 s** |
| total | 17,0 s | **12,2–14,3 s** |
| PNG md5 | `ab8c68e2…` | `ab8c68e2…` (idéntico) |

Acumulado de la sesión en tokio: 26,6 s → **12,2 s** (2,2×).

### Ronda 4: sondeo y scripts en la misma ola

El sondeo de imágenes ya no se ejecuta después de la carga de scripts: corre en
un `ResourceLoader` propio dentro de un `std::thread::scope` mientras el loader
principal descarga los scripts. Los recursos no-CORS vuelven al loader principal
para que la fase de imágenes los consuma. Además, el preload scanner ahora
respeta el modo CORS de cada `<script>`: los clásicos no-CORS se especulan; los
CORS y los módulos se dejan a la ola del script stage (una copia `no-cors`
especular fallaría la variante de caché).

| tokio.rs | Ronda 3 | Ronda 4 |
|---|---:|---:|
| `scripting` | 7,6 s | **5,1–8,3 s** (load y probe solapados) |
| total | 12,2–14,3 s | **9,3–12,4 s** |
| PNG md5 | `ab8c68e2…` | `ab8c68e2…` |

IANA: **5,93 s**, md5 `455245…`; scripting 0,33 s (load 0,005 / probe 0,17 /
execute 0,11). Acumulado tokio: 26,6 s → 9,3–12,4 s (**2,1–2,9×**).

### Corpus final de 100 snapshots

| Métrica | Baseline | Final | Ratio |
|---|---:|---:|---:|
| total mediana | 349,0 ms | **203,9–218,7 ms** | **1,60–1,71×** |
| total suma | 48.155,7 ms | **29.840,0–30.384,0 ms** | 1,58–1,61× |
| `fonts` suma | 5.484,7 ms | **1.892,6–1.924,6 ms** | 2,85–2,90× |
| `styles` suma | 6.169,5 ms | **3.558,0–3.641,3 ms** | 1,69–1,73× |
| `images` suma | 15.795,2 ms | **8.686,0–9.003,1 ms** | 1,75–1,82× |

**0/100 PNG con md5 distinto** respecto a la baseline original.

### Ronda 5: HTTP/2 multiplexado en el sondeo

`fetch_h2_same_origin_batch` abre **una** sesión TLS/HTTP-2 por origen y envía
varios streams para el sondeo de imágenes, en vez de un handshake por recurso.
Solo aplica a grupos no-CORS, sin cookies/proxy/range, con URLs HTTPS
deduplicadas; cualquier 3xx o error hace fallback al loader normal. El sondeo de
tokio pasa de 4,8 s a **0,27 s** (17,7×) y el total de 9,3–12,4 s a **5,7–7,4 s**.
IANA mantiene ~6,0–6,9 s y el sondeo baja a 0,11 s. md5 de tokio `ab8c68e2…` e
IANA `455245…`, idénticos.

### Comparación directa con Chrome y Firefox

`tools/browser_bench.py` lanza cada navegador headless con captura 1024×768 en
la misma máquina y mide pared, incluido el arranque; `about:blank` da el suelo
de arranque (≈4,0 s Chrome, ≈4,4 s Firefox). Ejecución de referencia (1 pasada;
el perfil de Chrome es nuevo y la red varía):

| Sitio | Chrome | Firefox | Cruor |
|---|---:|---:|---:|
| example.com | 5,30 s | 5,59 s | **0,27 s** |
| tokio.rs | 7,03–29,0 s | 6,98–9,76 s | **4,27–5,33 s** |
| iana.org/domains/root/db | 20,1–40,2 s | 20,4–21,9 s | **5,98–6,07 s** |

En las tres últimas pasadas Cruor queda por delante de ambos navegadores en pared
total (incluido el arranque de cada uno); el suelo de arranque medido fue 5,2–6,0 s
Chrome y 4,5–5,6 s Firefox bajo carga ~2,8. No es un benchmark riguroso: Chrome
headless varía mucho (7–29 s en tokio) y el perfil/caché no se controla entre
navegadores.

### Ronda 6: HTTP/2 también para scripts

`prefetch_external_scripts` agrupa los scripts por origen y modo CORS y usa la
misma sesión HTTP/2 del sondeo (una por grupo). El bucle ordenado consume el
mapa prefetcheado antes del loader, así SRI/CSP/límites/charset siguen en un solo
sitio; si el grupo no cumple (cookies, proxy, CORS inválido, 3xx) se usa el
loader normal.

| tokio.rs | Ronda 5 | Ronda 6 |
|---|---:|---:|
| `scripting` | ~2,8 s | **0,55 s** (load 0,42 / probe 0,53 solapados) |
| total | 5,7–7,4 s | **4,83 s** |
| PNG md5 | `ab8c68e2…` | `ab8c68e2…` |

IANA: **6,0–6,35 s**, `scripting` 0,35 s, md5 `455245…`. Acumulado tokio:
26,6 s → **4,83 s (5,5×)**.

La cascada de IANA sigue en ~1,28 s. El perfil `performance` con el resolver
paralelo en la pasada pre-script no cambiaba nada porque el reparto se detenía
en los 15 hijos de `<body>` y toda la tabla caía en un worker. La ronda 7 lo
corrige.

### Ronda 7: reparto de la cascada por tamaño de subárbol

El frontier ya no se detiene por profundidad: expande el subárbol más grande
(`Document::subtree_size`) hasta que los trozos están equilibrados (ninguno
>75 % del trabajo con 2 workers) y haya al menos un trozo por worker. En IANA
baja hasta las **1.615 filas de la tabla** y reparte 806/810.

| IANA (`--profile performance`) | Antes | Ahora |
|---|---:|---:|
| `resolve` pre-script | 1,13 s | **1,00 s** (−11 %) |
| `resolve` final | 1,25 s | **1,17 s** (−6 %) |
| PNG md5 | `455245…` | `455245…` |

La ganancia está limitada por la máquina: `dsh web` consume ~57 % de un núcleo
y la carga media era 2,8, así que dos workers no escalan. En un host libre el
reparto por filas sí elimina el caso “una tabla = un worker”.

### Ronda 8: clave de caché desde las declaraciones prestadas

La caché de estilos se consultaba **después** de `owned_declarations`, que copia
cada nombre de propiedad a un `String` por elemento aunque el estilo ya estuviera
cacheado. Ahora `style_cache_key_matched` calcula la misma clave de 128 bits
directamente desde los ganadores prestados del cascade; solo el fallo de caché
materializa los nombres. La clave es bit a bit la misma (misma función de mezcla
y mismo orden XOR) y un test de la suite CSS cubre el camino.

| IANA | Antes | Ahora |
|---|---:|---:|
| `resolve` pre-script | 1,13 s | **0,92–0,95 s** (−17/−19 %) |
| `resolve` final | 1,25 s | **0,97–1,12 s** |
| `styles` fase | 1,28–1,36 s | **1,03–1,24 s** |
| PNG md5 | `455245…` | `455245…` |

### Ronda 9: perfil del matching y caché de revalidación

`CRUOR_TRACE_PHASES=1` desglosa ahora la cascada en índice de candidatos, matching,
sharing, cómputo y pseudos. En IANA (27.976 elementos, 502.064 candidatos,
91.982 reglas casadas): índice 105 ms, **matching 388 ms**, sharing 158 ms,
pseudos 105 ms, compute 12 ms.

La revalidación de style sharing evaluaba cada selector de contexto dos veces
(nodo y candidato). Para selectores sin combinadores de hermanos ni pseudos
posicionales en el sujeto, todos los hermanos con los mismos atributos ven el
mismo contexto: se evalúa una vez por `(regla, selector, padre)` y se cachea en
el `SharingCache` de la pasada.

| IANA | Antes | Ahora |
|---|---:|---:|
| sharing | 158 ms | **90 ms** (−43 %) |
| `resolve` pre-script | 0,95–1,02 s | **0,91–0,94 s** |
| fase `styles` | 1,03–1,24 s | **1,03–1,05 s** |
| PNG md5 | `455245…` | `455245…` |

El matching (388 ms) sigue siendo el mayor coste single-thread; la caché de
revalidación no lo toca.

### Ronda 10: memoización del matching por fila (medida y descartada)

El perfil fino de IANA (27.976 elementos) da: índice de candidatos 105 ms,
**matching 388 ms**, sharing 90 ms, pseudos 105 ms, compute 12 ms, con 502.064
candidatos y 91.982 reglas casadas.

Se implementó una caché de `rule.matches_selector` por
`(regla, selector, padre, firma del sujeto)` para reutilizar el resultado entre
hermanos. Resultado: **matching 388 → 585 ms** y `resolve` 0,95 → 1,14 s; el
hashing de la firma y de la clave costaba más que las evaluaciones ahorradas.
También se probó una variante limitada a sujeto `*` por padre: sin cambio
(406–412 ms frente a 388–410). Ambas se revirtieron; el árbol queda limpio y el
md5 sigue siendo `455245…`.

La razón es que el style sharing ya resuelve una celda por fila y las demás
reutilizan el registro; el matching restante es **una vez por fila**, no por
celda. Para bajarlo hace falta memoizar entre filas con contexto equivalente
(paridad/módulo de `:nth-child`) o reducir el índice de candidatos, no una caché
por padre.

### Ronda 11: caché entre filas con contexto de ancestros (descartada)

Se probó la variante entre filas: clave `(regla, selector, firma de ancestros
con paridad de índice/tipo, firma del sujeto)`, limitada a selectores sin
combinadores de hermanos, sin pseudos posicionales en el sujeto y con
`:nth-*(2n[/+1])` como único pseudo estructural.

| IANA | Sin caché | Con caché entre filas |
|---|---:|---:|
| matching | 388 ms | **382–395 ms** |
| `resolve` pre-script | 0,95 s | **1,14–1,17 s** |
| PNG md5 | `455245…` | `455245…` |

No hay ganancia: el hashing de dos firmas (ancestros y sujeto) y de la clave de
cuatro campos cuesta tanto como las evaluaciones que evita, y el matching ya
ocurre una vez por fila. Revertida; árbol limpio.

### Ronda 12: style sharing entre padres (filas equivalentes)

El perfil mostró que el style sharing solo reutilizaba hermanos con el **mismo
padre**: en IANA resolvía 21.625 elementos y compartía 6.351, con 502.064
candidatos y 91.982 reglas casadas. Cada fila volvía a resolver sus celdas
idénticas.

Se generalizó el sharing a padres distintos con dos condiciones exactas:

1. La clave de estilo del padre coincide (mismo estilo heredado; la caché de
   estilos ya usa esa igualdad para sus propios aciertos).
2. Se revalidan en ambos elementos todos los selectores dependientes de
   contexto de la **unión** de las dos listas de candidatos. La unión es
   imprescindible: un ancestro puede estar podado por el Bloom de una lista y
   el registro compartido llevar declaraciones que el otro elemento no debe
   recibir (test `.muted span` incluido).

El nodo compartido sustituye a la entrada de origen (es equivalente y es el
hermano más reciente), y guarda los resultados de contexto ya probados. Para
evitar reevaluar selectores cuyo contexto es idéntico, se calcula una clave de
cadena de ancestros (tags, atributos y estado) y se omiten los selectores
«seguros» (sin combinadores de hermanos, pseudos posicionales, `:has`,
`:empty` ni shadow). La clave se calcula de forma perezosa, solo cuando hay una
comparación entre padres.

| IANA (27.976 elementos) | Antes | Ahora |
|---|---:|---:|
| elementos resueltos | 21.625 | **1.846** |
| compartidos | 6.351 | **26.130** (24.482 entre padres) |
| selectores casados | 91.982 | **9.030** |
| matching | 388–404 ms | **44–46 ms** (−89 %) |
| sharing | 90 ms | **350–360 ms** |
| `resolve` pre-script | 0,92–0,95 s | **0,82–0,84 s** |
| fase `styles` | 1,03–1,05 s | **0,86–0,88 s** (−16 %) |
| PNG md5 | `455245…` | `455245…` |

El coste se movió del matching al sharing: quedan ~169.000 evaluaciones de
contexto, el 75 % de selectores «no seguros» (posicionales/estructurales) que
todavía se revalidan. `sharing.rs` se dividió en `sharing/key.rs` (hashes de
sujeto y ancestros) y `sharing/revalidate.rs` (revalidación), y el shim queda en
362 líneas.

**100 snapshots** (`--no-scripting`, 0/100 md5 distintos):

| Métrica | Baseline | Ronda 12 | Ratio |
|---|---:|---:|---:|
| total mediana | 349,0 ms | **186,9–188,2 ms** | **1,85–1,87×** |
| total suma | 48.155,7 ms | **27.757,0–28.369,0 ms** | 1,70–1,73× |
| `styles` mediana | 23,0 ms | **10,5–11,2 ms** | 2,07–2,19× |
| `styles` suma | 6.169,5 ms | **3.659,3–3.665,2 ms** | 1,68–1,69× |

Tokio mantiene `ab8c68e2…`; IANA queda en 5,1–5,3 s de pared con `styles`
0,86–0,88 s (las pasadas con carga alta llegan a 6,2 s, sobre todo por red).

### Ronda 13: riesgo precomputado, posición exacta y contexto reutilizado

El perfil del sharing (IANA) daba 391 ms: **revalidación 230 ms**, construcción de
contexto 70 ms y ~90 ms de escaneo/hashes. Las 116.629 evaluaciones restantes
incluían 65.520 de `:root`, que la clave de ancestros ya determina.

Cambios:

- `SharingRisk` se calcula **una vez al construir el índice**
  (`Safe`/`SubjectPosition`/`AncestorPosition`/`Sibling`/`Tree`) y viaja en
  `Candidate`; la revalidación ya no recorre el árbol de selectores por
  comparación.
- `:root` pasa a ser seguro: el elemento raíz no puede compartir entre padres
  (su padre es el nodo Document, sin clave de estilo) y cualquier otro elemento
  no lo casa. Se eliminan 65.520 evaluaciones.
- Clave de **posición exacta del sujeto** `(índice, desde el final, índice de
  tipo, desde el final de tipo)`, cacheada por nodo y calculada solo cuando hay
  un selector posicional del sujeto. Si coincide, el selector se omite:
  116.629 → **78.298** evaluaciones.
- Si la lista de candidatos del nodo compartido tiene el mismo hash que la de su
  origen, los resultados de contexto se mueven tal cual en vez de reconstruirse
  (`build` 70 → 23 ms).

| IANA | Ronda 12 | Ronda 13 |
|---|---:|---:|
| sharing | 379–391 ms | **312–317 ms** |
| revalidación | 230 ms | **152–154 ms** |
| construcción de contexto | 70 ms | **23 ms** |
| evaluaciones | 116.629 | **78.298** |
| `resolve` pre-script | 748–776 ms | **665 ms** |
| `styles` pre-script | 853–871 ms | **780 ms** |
| `styles` (A/B alterno, sin traza) | 868–896 ms | **792–796 ms** |
| `styles` (binario final, 2 pasadas) | — | **794–812 ms** |
| PNG md5 | `455245…` | `455245…` |

**100 snapshots** (A/B con los dos binarios seguidos, 0/100 md5 distintos):

| Métrica | Ronda 12 | Ronda 13 | Baseline |
|---|---:|---:|---:|
| total mediana | 208,4 ms | **197,8 ms** | 349,0 ms |
| total suma | 29.796,0 ms | **28.747,6 ms** | 48.155,7 ms |
| `styles` suma | 3.754,4 ms | **3.688,7 ms** | 6.169,5 ms |
| `images` suma | 9.212,2 ms | **8.662,4 ms** | 15.795,2 ms |

La mediana absoluta depende de la carga (la mejor pasada previa fue 186,9 ms);
la comparación alterna es la evidencia limpia de esta ronda. El binario final,
tras dividir el índice, da **190,1 ms de mediana y 27.957,7 ms de suma**
(1,84× / 1,72×), también con 0/100 md5. Tokio mantiene `ab8c68e2…` (4,61 s de
pared en la última pasada). Quedan ~19.000 evaluaciones de posición de ancestros y ~41.000 de
contextos con ancestros distintos; la siguiente palanca es una clave que
incluya posiciones de ancestros y solo los atributos que los selectores leen.

### Ronda 14: contexto proyectado y posiciones de ancestros

La ronda 13 dejaba 78.298 evaluaciones: 41.498 con contextos distintos y 19.189
de posición de ancestros. El desglose mostró que las diferencias **no** eran de
tags, clases ni ids (0 casos), sino de atributos no leídos: en IANA son los
`href` únicos de los `<a>` que envuelven a los spans.

Cambios:

- **Clave de posición de ancestros**: cadena de posiciones exactas
  `(índice, desde el final, tipo, tipo desde el final)` por ancestro. Elimina
  las 19.189 evaluaciones posicionales de ancestros, aunque su cálculo las
  compensa (sharing neutro); queda como base para la proyección.
- **Proyección del contexto**: en vez de hashear todos los atributos de los
  ancestros, solo se incluyen los que algún selector puede leer:
  clases/ids referenciados, nombres de atributos de selectores y los que leen
  pseudos (`lang`, `href`/`xlink:href`, estados de formulario, `data-cruor-*`).
  El valor solo entra si el selector compara el valor (`[attr=...]`, `:lang`),
  no para `[attr]`, `:link` o `:visited`. Así los `href` únicos dejan de
  bloquear el sharing: **41.498 → 0** evaluaciones con contexto distinto.
- La proyección usa **máscaras de 64 bits** por clase/id/atributo en vez de
  `HashSet`/`HashMap`; las colisiones solo hacen la clave más estricta.
- Se incluyen los pseudos del **sujeto** en la proyección porque `:lang()` en
  el sujeto lee el `lang` de los ancestros. Añadidos tests de regresión
  (`subject_language_selectors_project_ancestor_lang`,
  `subject_language_revalidation_uses_ancestor_lang`) y de presencia vs valor.

| IANA | Ronda 13 | Ronda 14 |
|---|---:|---:|
| sharing | 312–317 ms | **292–299 ms** |
| revalidación | 152–154 ms | **105–106 ms** |
| evaluaciones | 78.298 | **17.611** (solo posición de sujeto) |
| contexto distinto | 41.498 | **0** |
| `resolve` pre-script | 665 ms | **647 ms** |
| `styles` pre-script | 745–757 ms | **722–730 ms** |
| `styles` (binario final) | 794–812 ms | **785–804 ms** |
| PNG md5 | `455245…` | `455245…` |

**100 snapshots** (A/B controlado con la ronda 13, 0/100 md5 distintos):
`styles` mediana 11,1 → **10,3 ms**; suma 3.772 → 3.848 ms (dentro del ruido).
La pasada final da **194,9 ms de mediana y 28.195,9 ms de suma** (1,79× / 1,71×),
con `styles` 1,99× de mediana. Tokio conserva `ab8c68e2…`.

Quedan 17.611 evaluaciones de posición del sujeto; la siguiente palanca sería
prefiltrar candidatos por posición antes de revalidar, o pasar a imágenes/red.

### Ronda 15: rasterizado SVG en paralelo

El perfil de imágenes mostró dos costes distintos: IANA paga **1,0–1,6 s de
layout provisional** (4.817 referencias, tamaños intrínsecos desconocidos),
mientras tokio paga **418 ms rasterizando 28 SVG en serie** (el layout final
solo cuesta 9 ms). El prefiltrar candidatos de sharing por posición se probó y
se revirtió: perdía sharing válido y subía `match` de 44 a 80 ms.

Para las imágenes:

- Los SVG únicos (deduplicados por la misma clave de caché que usa el loop) se
  rasterizan en paralelo con hilos scoped (hasta 4; lotes de ≥8). Los
  resultados se aplican **en orden de documento**, así que los presupuestos de
  píxeles/bytes, los aciertos de caché y el orden de warnings no cambian.
- Los duplicados no se pre-renderizan: el loop los resuelve por caché o cae al
  render secuencial, igual que antes.
- Los lotes pequeños (<8 SVG) y las máquinas de 1 CPU siguen en secuencial.

| Métrica | Antes | Ahora |
|---|---:|---:|
| tokio `images` | 678 ms | **508–518 ms** |
| tokio `total` | 4,7–6,0 s | **4,33 s** |
| IANA `images` | 1,26 s | **1,22 s** |
| md5 tokio / IANA | `ab8c…` / `455245…` | iguales |

**100 snapshots** (A/B controlado, 0/100 md5): total mediana 208,5 → **202,0 ms**
y suma 30.627 → **28.360 ms**; la pasada final da 201,6 ms de mediana (1,73×) /
suma 1,68×. El cambio ayuda sobre todo a páginas con muchos SVG (tokio), no a
las de pocos.

El **layout provisional** de IANA sigue siendo el mayor coste de imágenes
(~1,0–1,6 s): es un layout completo con placeholders 300×150 para 4.817
imágenes sin tamaño. La siguiente palanca sería reutilizar tamaños del probe o
evitar ese layout, no el rasterizado.

### Ronda 16: límite del layout provisional de imágenes

El desglose mostró que el layout provisional de IANA (~1,0 s) es **121 ms de
árbol + 878 ms de flujo de bloques** con 4.817 placeholders 300×150; el layout
final con tamaños reales cuesta 425 ms de flujo. El probe pre-script no tenía
tamaños (`probe sizes=0`) porque descartaba los SVG al fallar `decode`; ahora
registra su tamaño intrínseco con el mismo parseo que usa la etapa de imágenes,
lo que además da a los scripts el `naturalWidth/Height` correcto de un SVG.

Pasar esos 512 tamaños al layout provisional **no** reduce el coste (siguen
4.305 placeholders), y paralelizar el flujo de bloques tampoco (955 ms frente a
878). Las dos variantes se descartaron.

La solución es un límite defensivo: por encima de
`MAX_PROVISIONAL_IMAGE_REFERENCES = 4096` referencias se omite el layout
provisional y se usa el fallback que ya existe cuando no hay geometría (orden
de documento, tope de `max_images`). Por debajo se mantiene la geometría exacta
para la banda. Así una página con miles de imágenes no puede gastar segundos
antes de la primera petición, y las páginas normales conservan el ranking.

| IANA | Antes | Ahora |
|---|---:|---:|
| `images` | 1,28 s | **0,19 s** |
| `layout` final | 0,53 s | **1,02 s** (frío) |
| `total` (A/B alterno) | 4,65–4,70 s | **4,22–4,34 s** |
| PNG md5 | `455245…` | `455245…` |

**100 snapshots:** 0/100 md5; total mediana **198,1 ms** (1,76×) y suma
**28.662,8 ms** (1,67×). Los tres fixtures que cambiaban al saltar siempre el
provisional (`tokio_rs`, `debian_org`, `nixos_wiki`; 40, 16 y 37 referencias)
conservan el layout provisional y vuelven a coincidir. Tokio mantiene
`ab8c68e2…`.

El límite cambia el ranking solo en páginas patológicas (>4096 referencias),
donde el coste del layout de placeholders es desproporcionado; queda documentado
como fallback de latencia acotada, no como geometría exacta.

### Ronda 17: deduplicación de peticiones warm repetidas

El perfil de tokio mostró `fonts` = 1,27 s. El desglose: la ola pedía **seis
caras que comparten dos woff2**, y la respuesta lleva `Cache-Control:
max-age=0, must-revalidate`. `load_many` gastaba una conexión warm por cada
petición de la ola, así que revalidaba el mismo font varias veces de forma
serial (~1,1 s para 16 KB; el loader aislado tarda 334 ms y el decode 7–18 ms).

Cambios en `ResourceLoader::load_many`:

- deduplicar por `(CORS, cache key)` antes de consumir el presupuesto de
  conexiones warm;
- recordar también el resultado de la rama de caché (revalidación), para que
  los duplicados de un recurso `max-age=0` no vuelvan a pedirlo;
- en el camino de una sola entrada pendiente, pedir una vez y compartir el
  `Arc` entre los índices duplicados (los errores siguen reintentando por
  índice).

Test de regresión con servidor local keep-alive: cuatro URLs duplicadas y
obsoletas deben revalidarse **una vez**. Verificado que falla sin el parche.

| tokio | Antes | Ahora |
|---|---:|---:|
| `fonts` | 1,27 s | **0,17–0,19 s** |
| `total` | 4,3–5,5 s | **3,20–3,36 s** |
| PNG md5 | `ab8c…` | `ab8c68e2…` |

IANA conserva `455245…`. **100 snapshots: 0/100 md5**, sin cambio de corpus
esperado: sus fuentes son archivos locales y no pasan por la rama warm HTTP
(pasada final 208,1 ms de mediana, 1,59× de suma bajo la carga de esa pasada).
El beneficio es de sitios reales con `@font-face` que repiten archivos.

### Ronda 19: caché de contexto sin el propio nodo

La caché de `context_key` guardaba el prefijo de cada ancestro **incluyéndolo**
(lo que necesita un hijo), pero también lo devolvía cuando se pedía la clave de
ese mismo nodo. Si un nodo se cacheaba al medir un hijo, su propia clave pasaba
a incluirse a sí mismo y dejaba de coincidir con la calculada antes del hijo.
El test de invariancia
`context_key_is_stable_after_children_populate_prefixes` falla con el código
anterior y pasa con el arreglo: la caché solo responde para **padres**; la
clave de un nodo se calcula siempre a partir del prefijo de su padre.

| IANA | Antes | Ahora |
|---|---:|---:|
| sharing | 345 ms | **339 ms** |
| PNG md5 | `455245…` | `455245…` |

**100 snapshots: 0/100 md5**; tokio conserva `ab8c…`; los tres tests del
showcase (file, HTTP y determinismo) pasan con el golden existente. El prewarm
de texto y la caché de hash proyectado se midieron y descartaron por marginales
(ver commits revertidos); el siguiente objetivo sigue siendo `styles`/matching y
la carga de scripts.

### Ronda 20: el preload especulativo bloqueaba el parseo

El desglose de `decode_parse` mostró que el tiempo no era parseo:

| | decode | preload | parse | shadow |
|---|---:|---:|---:|---:|
| IANA | 13,7 ms | **276 ms** | 285,7 ms | 8,7 ms |
| tokio | 0,04 ms | **575 ms** | 2,7 ms | 0,08 ms |

`preload_subresources` lanzaba las transferencias **de forma síncrona** antes de
parsear, así que bloqueaba el parser con todos los subrecursos. Las etapas
posteriores ya tienen sus propias olas HTTP/2 (scripts, probe de imágenes,
estilos), por lo que el preload era trabajo duplicado y serializado.

`RenderOptions::speculative_preload` pasa a **opt-in** (default `false`); la
opción sigue disponible para hosts que quieran calentar la caché asumiendo el
bloqueo. Los tests de preload ahora lo activan explícitamente.

| | Antes | Ahora |
|---|---:|---:|
| tokio `decode_parse` | 575 ms | **~10 ms** |
| tokio `total` | 2,92 s | **1,90–2,30 s** |
| IANA `decode_parse` | 276–584 ms | **313–391 ms** |
| IANA `total` | 4,29 s | **4,05 s** |
| md5 IANA / tokio | `455245…` / `ab8c…` | iguales |

**100 snapshots: 0/100 md5**. El corpus usa `--no-network`, donde el preload ya
era un no-op, así que no cambia; el beneficio es de páginas reales con
subrecursos de red. Sigue lejos del 100×: ahora el coste dominante de IANA es
`styles` (~0,8 s) y el layout frío (~1,0 s), y en tokio imágenes/scripts.

### Ronda 21: gate perezoso de geometría para el probe de imágenes

El probe de imágenes no estaba en la ruta crítica más allá de la carga de scripts:
en tokio `load=354–410 ms` y `probe=271–403 ms` corren en paralelo. Pero se hacía
`join` **antes de ejecutar** los scripts, así que la ejecución esperaba al más
lento aunque ningún script consultara geometría.

Ahora:

- el probe sigue lanzándose en segundo plano y precargando los bytes (es el
  prefetch que evita que la fase de imágenes tarde 3–5 s);
- la ejecución empieza al terminar la **carga de scripts**;
- `forced_layout` recibe un `ImageProbeGate`: el provider de geometría espera
  al probe **solo si un script consulta** `getBoundingClientRect`/offsets/etc.;
- el gate se señaliza también en pánico del hilo, así una consulta no puede
  quedarse colgada.

| IANA (A/B alterna) | Sin gate | Con gate |
|---|---:|---:|
| `scripting` | 278–286 ms | **249–276 ms** |
| `total` | 4.090–4.161 s | **3.846–3.872 s** |
| PNG md5 | `455245…` | `455245…` |

Tokio no cambia: su probe (335–452 ms) ya era más lento que la carga de scripts.
**100 snapshots: 0/100 md5** (sin scripting, el gate no interviene). Test
unitario: una consulta de geometría bloquea hasta `finish` y se libera con el
guard.

### Ronda 22: layout de tabla O(filas × celdas) → O(celdas)

El layout avanzado de la tabla de IANA (1.604 filas, 11.228 celdas) se desglosó
con `CRUOR_TRACE_PHASES`: columnas 14 ms, bordes 13 ms, **medición de celdas
420 ms**, alturas 63 ms, posicionamiento 93 ms.

Las fases de alturas y posicionamiento recorrían **todas las celdas para cada
fila** (~18M comprobaciones cada una). Se indexan las celdas por su fila de
inicio; el orden dentro de cada fila se conserva.

| Tabla IANA | Antes | Ahora |
|---|---:|---:|
| alturas de fila | 63 ms | **0,7 ms** |
| posicionamiento | 93 ms | **19 ms** |
| total tabla | 618 ms | **479 ms** |
| layout completo | ~966 ms | **~893 ms** |
| render total | ~4,05 s | **3,74 s** |
| PNG md5 | `455245…` | `455245a1c68a183787fe5f8040a0a4e7` |

También se probó paralelizar la medición de celdas (420 ms) por rangos
disjuntos de `flat_cells`: empeoró a **561 ms** por contención en las cachés
compartidas con solo 2 vCPU, así que se revirtió.

**100 snapshots: 0/100 md5**; `layout` suma 1,47× frente al baseline.

### Ronda 23: medición de texto — caché de glifos y reutilización de la cadena

El layout de la tabla de IANA ejecuta 11.068 contextos inline (11.244 líneas).
Con `CRUOR_TRACE_PHASES` se aisló la medición de texto: 5.111 fallos de la caché
de avances (41 KB de texto) costaban **168 ms**, porque cada palabra única
reparseaba el TTF dos veces (`ttf_parser::Face::parse`) para resolver glifo y
avance. Además, cada medición rehacía la consulta de la fuente primaria antes
de aprovechar la cadena de fallback ya cacheada.

Cambios:

- `FontDatabase::glyph_cache`: `(bytes de la cara, índice, carácter)` →
  `(glyph id, avance)`, con `None` para caracteres ausentes. Los caracteres sin
  glifo conservan el avance de `.notdef` de la cara primaria, que es lo que
  sumaba el camino anterior (imprescindible para no mover banderas/emoji).
- `cached_fallback_chain`: reutiliza la cadena cacheada (su primera entrada es
  la primaria) en lugar de resolver la familia en cada palabra.

| IANA (A/B alterna, sin traza) | Antes | Ahora |
|---|---:|---:|
| layout | 888–971 ms | **617 ms** |
| render total | 3,79–4,49 s | **3,43–3,65 s** |
| PNG md5 | `455245…` | `455245a1c68a183787fe5f8040a0a4e7` |

| Corpus (100 snapshots) | Antes | Ahora |
|---|---:|---:|
| total (mediana) | 349,0 ms | **203 ms** (1,72×; suma 1,79×) |
| fase `fonts` (mediana) | 41,1 ms | **18,6 ms** (2,21×; suma 2,75×) |
| suma `layout` | — | 1,76× |
| md5 | — | **0/100** |

Una primera versión ponía a 0 los caracteres sin glifo: cambió **5/100 PNG**
(banderas regionales 🇨🇦). El corpus lo detectó y se restauró el avance
`.notdef`; el test `measure_text_glyph_cache_preserves_widths_across_calls_and_databases`
fija esa igualdad bit a bit. Tokio conserva `ab8c68e22a29a615ceeaaff299433e0f`.

### Ronda 24: batching de texto en tablas y caché de máscaras de ancestros

Dos perfiles nuevos:

- **Parser HTML**: en IANA, `decode_parse` (349 ms) era casi todo tree building.
  Las celdas se construyen en modo `InCell`, que delega los caracteres en las
  reglas de `in body`, pero el *fast path* que agrupa texto solo se activaba en
  `InBody`. Cada carácter de cada celda se procesaba como token independiente
  (~140k tokens) con una asignación UTF-16 por carácter. El batching se extiende
  a `InCell` e `InCaption` (los únicos modos que delegan literalmente en
  `in body`): tokens 192.924 → 65.664 y bytes agrupados 896 → 128.156.
- **Índice de selectores**: `ancestor_element_mask` recorría y hasheaba la
  cadena completa de ancestros para cada elemento (110 ms por pasada y otra
  vez en pseudo-elementos). Ahora el scratch de la pasada guarda la máscara por
  nodo: `mask(child) = mask(parent) | claves(parent)`, así hermanos y filas
  repetidas reutilizan el prefijo. `index` 110 → 83 ms y `pseudo` 110 → 59 ms
  por pasada.

| Corpus (100 snapshots) | Antes | Ahora |
|---|---:|---:|
| total (mediana) | 349,0 ms | **194 ms** (1,80×; suma 1,73×) |
| `decode_parse` (mediana) | 9,3 ms | **7,6 ms** (1,23×) |
| `styles` (mediana) | 23,0 ms | **12,2 ms** (1,89×) |
| md5 | — | **0/100** |

IANA, A/B intercalado bajo carga alta (4 ejecuciones por binario):

| IANA | Antes | Ahora |
|---|---:|---:|
| `decode_parse` (mediana) | 474 ms | **264 ms** |
| `styles` (mediana) | 1.456 ms | **1.284 ms** |
| total (mediana) | 5.314 ms | **4.954 ms** |
| PNG md5 | `455245…` | `455245a1c68a183787fe5f8040a0a4e7` |

Tokio conserva `ab8c68e22a29a615ceeaaff299433e0f` (su HTML es pequeño: el
cambio es neutro). `cargo test -p cruor-html`, `-p cruor-css` y las suites de
render pasan completas.

### Ronda 25: reutilizar la cascada pre-script tras reemplazar un SVG inline

IANA ejecuta scripts pero el DOM queda **idéntico** (54.430 nodos, 0 cambios: se
comparó un fingerprint por nodo antes/después). La única mutación era la
sustitución de **un** `<svg>` inline (263 B) por un `<img>` sintético, y eso
cambiaba `style_dom_signature` → se descartaba el mapa pre-script y se pagaba otra
cascada completa (~870 ms).

Ahora la caché se comprueba **antes** del pase de SVG inline. Si la firma coincide
con el snapshot pre-script (los scripts no tocaron el DOM) y no hay shadow roots,
se reutilizan los estilos y `restyle_document` resuelve solo lo afectado con
`RestyleDamage::element_replaced`: direcciones del mapa de invalidación para los
tags viejo/nuevo y sus atributos (self, descendientes, hermanos posteriores,
ancestros `:has()`); `:has(+ …)` cae a la pasada completa. Los estilos de nodos
desasociados se purgan antes de `finalize`.

Además, `document_symbols` serializaba el HTML completo de **cualquier** elemento
con `id` (la tabla de IANA: 100 ms) aunque `<use>` solo puede referenciar
elementos SVG; ahora filtra por namespace. La firma pre-inline solo se calcula
cuando existe snapshot (el corpus sin scripts no paga el escaneo).

| IANA (A/B intercalado, 4 ejecuciones) | Antes | Ahora |
|---|---:|---:|
| `styles` (mediana) | 837 ms | **172 ms** |
| total (mediana) | 3.702 s | **2.938 s** |
| PNG md5 | `455245…` | `455245a1c68a183787fe5f8040a0a4e7` |

| Corpus (100 snapshots) | Antes | Ahora |
|---|---:|---:|
| total (mediana) | 182,4 ms | **181,8 ms** |
| md5 | — | **0/100** |

Tokio: `styles` 41,8 → **9,6 ms**; total dentro del ruido; mismo
`ab8c68e22a29a615ceeaaff299433e0f`. Nuevo test
`element_replacement_matches_a_cold_pass` compara el restyle incremental contra
una pasada fría con efectos de tag, combinador de hermanos y atributo.

### Ronda 26: cascada pre-script perezosa

La cascada pre-script se resolvía siempre que había scripts (~765 ms en IANA),
aunque solo es observable por `getComputedStyle`, las APIs de medición, la
timeline de animaciones y la base de transiciones. Ahora se recolectan las hojas
de estilo (que la pasada final necesita igualmente) y la cascada queda en un
`LazyStyleSnapshot` sobre una copia del DOM pre-script:

- `getComputedStyle`/geometría/timeline la resuelven bajo demanda (proveedores
  perezosos; la copia conserva los NodeIds).
- En el stage de recursos se compara `style_dom_signature`: si los scripts no
  mutaron el documento, la base de transiciones es idéntica a los estilos
  finales y **no se materializa**; la pasada final resuelve una sola vez.
- Si el DOM cambió y la página puede tener transiciones, se resuelve la copia y
  se usa como baseline (misma semántica que antes, incluido el estado inicial a
  t=0 del test de transiciones).
- El probe de imágenes ya no depende de que existan estilos pre-script, pero
  solo se lanza con scripts candidatos y hereda `allow_file` del documento
  (corrige el test de seguridad de documentos remotos con imágenes `file:`).

| IANA (A/B intercalado, 4 ejecuciones) | Antes | Ahora |
|---|---:|---:|
| trabajo pre-script | 765 ms | **137 ms** (solo recolección) |
| pasada final | 165 ms (restyle) | **735 ms** (cascada única) |
| trabajo de estilos total | 930 ms | **872 ms** |
| total (mediana) | 2.860 s | **2.830 s** |
| PNG md5 | `455245…` | `455245a1c68a183787fe5f8040a0a4e7` |

| Corpus 100 snapshots | Antes | Ahora |
|---|---:|---:|
| total (mediana) | 181,8 ms | **182 ms** (sin cambios: sin scripts no hay cascada pre-script) |
| md5 | — | **0/100** |

Tokio conserva `ab8c68e22a29a615ceeaaff299433e0f`; las suites completas de
render y CSS pasan (incluido el test de transiciones a t=0).

**Siguiente palanca medida**: codificar el PNG cuesta **55–100 ms** (37% del
total de una página simple del corpus). El deflate propio ya está optimizado
(hash chains, filtros en una pasada, scratch reutilizado) y su salida es
byte-idéntica por los goldens; cambiarla exige decidir explícitamente el nuevo
md5 y verificar igualdad de píxeles. Descartados en esta ronda: prefetch de
fuentes con un loader frío (el TLS nuevo tarda ~800 ms frente a 162 ms en
caliente) y clonar la base de fuentes bundled (añade ~7 ms de layout por render).

### Ronda 27: deflate del PNG byte-idéntico

El perfil del corpus mostró que codificar el PNG costaba **55–100 ms** (37% de
`68k_news`: 58 ms de 157 ms; 100 ms en IANA), con el deflate propio como coste
dominante. Dos optimizaciones que preservan **exactamente** la secuencia de bits
(los goldens PNG siguen siendo byte-idénticos):

- Se elimina el prefill de hashes de 3 bytes sobre todo el buffer (6 MiB de
  scratch): cada posición se inserta una sola vez, así que el hash se calcula en
  el punto de inserción. Mismo estado de tablas y mismo parseo greedy.
- `BitWriter` vuelca una palabra de 32 bits con un solo `extend_from_slice` en
  vez de cuatro `push` con comprobación de capacidad, más el byte restante. Los
  bytes emitidos y su orden no cambian.

| Página (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| `68k_news` | 158 ms | **140 ms** (−11%) |
| `wiki_sha2` | 284 ms | **272 ms** (−4%) |
| `sqlite_pragma` | 361 ms | **345 ms** (−4%) |
| IANA total (4 ejecuciones) | 2.842 s | **2.794 s** |
| PNG md5 | — | **idéntico** |

Corpus 100 páginas pareado: **0/100 md5**, mediana 181,7 → **181,0 ms** (la
página mediana tiene poco PNG; la mejora se concentra en las pesadas). IANA
conserva `455245a1c68a183787fe5f8040a0a4e7` y tokio
`ab8c68e22a29a615ceeaaff299433e0f`.

Queda como siguiente palanca el resto del deflate (búsqueda LZ77 e inserción de
cada posición, inherentes al formato) y, sobre todo, sharing CSS (~370 ms) y
layout (~607 ms) de IANA.

### Ronda 28: cadenas de fallback de fuentes sin clonar ni re-indexar

El perfil de las celdas de IANA mostró 5.111 fallos de la caché de avances
(41 ms de shaping) y ~50k mediciones de palabras. Cada medición clonaba el
`Vec<Font>` de la cadena de fallback (Strings de nombres por cara) y construía
la clave de la caché general, que **asigna un `Vec<String>` con cada familia en
minúsculas** y la hashea:

- La cadena se conserva como `Arc<Vec<Font>>`; ya no se clona por medición.
  Shaping 41,1 → **32,8 ms**.
- `FontDatabase::last_chain_match`: compara la lista de familias entrante con la
  última cadena (`eq_ignore_ascii_case`, sin asignar ni hashear). Shaping
  32,8 → **29,3 ms**; collect de celdas 144,8 → **140,2 ms**.
- La caché se reinicia en `new()`/`clone()` y cubre familia+peso+estilo; un test
  nuevo alterna familia/peso y compara contra una base fresca.

| Corpus 100 páginas (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| total (mediana) | 202,6 ms | **195,9 ms** |
| delta pareado (mediana) | — | **−2,1 ms** |
| md5 | — | **0/100** |

IANA conserva `455245a1c68a183787fe5f8040a0a4e7` y tokio
`ab8c68e22a29a615ceeaaff299433e0f`. El efecto en el corpus es pequeño porque
solo las páginas con mucho texto único pagan los fallos de shaping; en IANA el
coste de shaping de las celdas baja un 29%.

### Ronda 29: fast-path de familia y métricas en el medidor de texto

El perfil de las celdas de IANA mostró ~50k mediciones de palabras y ~31k
consultas de métricas. Cada una hasheaba la cadena de `font-family` (a menudo una
lista larga tipo `-apple-system, BlinkMacSystemFont, "Segoe UI", …`) para las
cachés de familias/métricas.

`MeasurerCache` guarda ahora:

- `last_family`: comparación exacta de la cadena antes de hashear; una sola
  asignación al cambiar de familia (no por medición) y se invalida si la caché de
  familias se vacía por capacidad.
- `last_metrics`: memo del último `MetricsEntry` comparando familia + tamaño +
  `line-height` + peso + estilo; el valor es intrínseco a esas entradas y no
  queda obsoleto al limpiar los mapas.

| Corpus 100 páginas (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| delta pareado (mediana) | — | **−6,8 ms por página** |
| delta pareado (media) | — | **−8,9 ms por página** |
| md5 | — | **0/100** |

Las medianas absolutas de los dos sweeps (179,0 vs 179,7 ms) quedan dentro del
ruido de carga del sistema; el estadístico fiable es el delta pareado por página,
que es negativo (el binario nuevo es más rápido en la mayoría de páginas).
IANA conserva `455245a1c68a183787fe5f8040a0a4e7` y tokio
`ab8c68e22a29a615ceeaaff299433e0f`; layout de IANA 578,7 ms en la ejecución de
validación.

### Ronda 30: codificador PNG por rachas con igualdad de píxeles

Decisión del usuario: se permite cambiar el flujo de bytes del PNG si los
píxeles decodificados son idénticos. No se añadió ninguna dependencia externa
(`AGENTS.md` §7 y la decisión D3 del encoder sin dependencias): se implementó
en `cruor-raster` un codificador propio `zlib_compress_runs` de una pasada que
solo emite literales y coincidencias de distancia 1.

Las filas filtradas del PNG están dominadas por rachas de bytes iguales, así que
una pareja longitud/distancia-1 sustituye a la búsqueda LZ77 con cadenas de hash.
El flujo decodifica exactamente a las mismas scanlines; cambian los bytes del
IDAT y, por tanto, los goldens versionados.

Verificación (píxeles decodificados, no md5 del PNG):

| Corpus 100 páginas (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| píxeles distintos | — | **0/100** |
| total (mediana) | 194,2 ms | **171,4 ms** |
| delta pareado (mediana) | — | **−21,8 ms por página** |
| bytes PNG totales | 10.206.002 | 15.411.577 (mediana ×1,345) |

| Página | Píxeles iguales | Bytes PNG | Total (8 ejecuciones alternadas) |
|---|---|---|---|
| IANA | sí | 74.896 → 111.989 | 2.994,6 → **2.869,7 ms**; delta pareado mediano **−63,2 ms** |
| tokio | sí | 129.485 → 207.549 | 2.029,6 → 2.179,8 ms; delta pareado mediano −98,5 ms, media −14,5 ms (ruido alto) |

**Goldens byte-exactos actualizados** (10 ficheros). Cada uno se regeneró con el
binario anterior, se comprobó que reproduce el golden de test píxel a píxel y
que el binario nuevo produce píxeles idénticos antes de sobrescribirlo:

| Golden | md5 antes | md5 después |
|---|---|---|
| `tests/fixtures/render/canvas_full/golden.png` | `45b3482a…` | `9147a265…` |
| `crates/render/tests/golden/dsd_slot.png` | `14379bbb…` | `55c26f25…` |
| `tests/fixtures/render/hn_title_mojibake.png` | `67ce3274…` | `d6cecd17…` |
| `crates/render/tests/golden/rust_nav.png` | `9711824b…` | `a761492d…` |
| `tests/fixtures/render/wiki_tabs.png` | `63ef30b5…` | `ef1df777…` |
| `tests/fixtures/render/webgl_triangle/golden.png` | `3d079f29…` | `83d3c6d1…` |
| `tests/fixtures/render/showcase/golden.png` | `a2a2eb45…` | `73b71378…` |
| `crates/render/tests/forms/golden/input_sizing.png` | `9d5ed782…` | `ea7fa30c…` |
| `crates/render/tests/forms/golden/input_pipeline.png` | `efb4608e…` | `643cedb0…` |
| `crates/render/tests/forms/golden/input_value_paint.png` | `b9316a21…` | `bce4a167…` |

El coste aceptado es PNG más grandes (mediana ×1,345 en el corpus), a cambio de
eliminar el trabajo superlineal de hash-chains en escaneos ya filtrados.

Tests: `cruor-raster` (58/58, con round-trip del nuevo codificador por el inflater
propio), suite de goldens de `cruor-render` tras la regeneración y `check_arch`
tras dividir los ficheros de `fonts` que superaban 500 líneas en `bundled.rs`,
`last_chain.rs` y `shape_metrics.rs`.

### Ronda 31: CRC slicing-by-8 y BitWriter de un solo flush (byte-idénticos)

Dos optimizaciones del encoder PNG que **no cambian ni un byte** de la
salida (mismos scanlines filtrados, mismo flujo DEFLATE, mismos checksums;
RFC 1950 §2.2/§9, PNG §5.4):

- `crc32_update` pasa de byte a byte a **slicing-by-8**: ocho tablas de
  256 entradas construidas en tiempo de compilación y ocho bytes por paso
  (con cola byte a byte). Es el coste dominante en las filas
  `png-encode-full/regions` con imagen no plana, donde el IDAT es grande.
- `BitWriter::write_bits` elimina el flush de un byte tras el de 32 bits:
  el resto es siempre < 32 bits (contrato `count <= 32`) y `finish` drena
  las 0–4 bytes restantes en orden LSB-first.

Fijado con tests de caracterización nuevos contra referencias
independientes: vectores CRC/Adler de Python `zlib` para 10.000 y 65.536
bytes LCG, pin de los scanlines filtrados de una imagen foto-ruido 64×48
(reproducido con una implementación Python independiente de los cinco
filtros §6.6) y pin del PNG completo 37×23 (3686 B, CRC `0x675e6fcf`).
Los goldens versionados no se tocan: `wiki_tabs_png_is_byte_identical`
(y canvas/dsd_slot) pasan byte a byte.

| Máquina A10-7300, release, `--filter png-encode` | Antes | Ahora | Ratio |
|---|---:|---:|---:|
| TOTAL (suma de medianas, 22 filas) | 678,1 ms | **479,4 ms** | **1,41×** |
| `png-encode-800x600-alpha` | 44,6 ms | **32,0 ms** | 1,39× |
| `png-encode-1024x768-alpha` | 77,0 ms | **57,3 ms** | 1,34× |
| `png-encode-full-800x600-10pct` | 41,5 ms | **28,1 ms** | 1,48× |
| `png-encode-full-1024x768-10pct` | 68,1 ms | **46,1 ms** | 1,48× |
| `png-encode-800x600` (plano) | 7,6 ms | **7,2 ms** | 1,05× |

Variante medida y **descartada**: scoring de filtros secuencial con
abandono anticipado (byte-idéntico, mismo pin verde), pero en A/B
intercalado ×3 perdió en alfa: 800×600 **36,3–37,5 → 68,9–70,0 ms** y
1024×768 **62,2 → 127,7–130,6 ms**: cinco pases sobre la fila cuestan más
que el escaneo combinado actual en esta máquina. Revertida.

Siguientes palancas medidas: Adler-32 con módulo diferido en u64, y el
scoring de filtros en un solo pase más barato (el predictor Paeth por
byte es el término caro), sin cambiar el filtro elegido.

### Ronda 32: Adler-32 diferido medido y descartado (sin cambio de código)

Se probaron dos reformulaciones del Adler-32 (RFC 1950 §9) con salida
byte-idéntica (pines de vectores `zlib` en verde en ambas), en A/B
intercalado ×3 contra el binario de `134f7057`, fila
`png-encode-800x600-alpha`:

| Variante | Medianas (3 rondas) | Veredicto |
|---|---|---|
| Base (bloques u32 de 8 B, módulo por chunk) | 37,1 / 37,3 / 36,9 ms | — |
| v1: módulo diferido u64, pesos inversos por byte | 38,7 / 39,5 / 39,7 ms | **descartada** (+6 %) |
| v2: bloques u64 con extracción explícita, pesos 8..1 | 38,5 / 38,7 / 38,5 ms | **descartada** (+5 %) |

La formulación vigente ya era la buena en esta CPU: sumas iteradas sobre
bloques fijos de 8 bytes que el compilador desrolla bien, con un solo
módulo por chunk de 5.552. El Adler es además una fracción pequeña del
encode (dominan el scoring de filtros y el escritor de literales
DEFLATE), así que ni la variante ganadora habría movido la fila. Árbol de
código limpio tras revertir; esta ronda queda solo documentada.

Siguientes palancas: scoring de filtros en un solo pase más barato (el
predictor Paeth por byte) sin cambiar el filtro elegido, y el lote de
literales del encoder runs para datos foto.

### Ronda 33: poda del scoring Paeth medida y descartada (sin cambio de código)

Variante sobre el escaneo combinado vigente: pre-pase barato con el coste
exacto de `None`, y flags de actividad por byte en el mismo escaneo para
dejar de acumular Sub/Up/Average/Paeth cuando su suma parcial alcanza el
coste `None` (en ese punto ya no puede ganar el desempate estricto, así
que el filtro elegido y los bytes emitidos no cambian; los pines de
scanlines filtrados y de PNG completo quedaron en verde).

Medida con un harness temporal aislado (60 iteraciones por patrón,
binarios intercalados ×3; mismo patrón foto-alfa y gradiente del bench):

| Patrón 800×600 | Base | Con poda | Veredicto |
|---|---:|---:|---|
| foto-alfa | 33,0 / 31,7 / 31,9 ms | 66,2 / 65,8 / 66,2 ms | **descartada (2,0×)** |
| gradiente | 30,3 / 30,3 / 30,3 ms | 60,7 / 60,7 / 60,7 ms | **descartada (2,0×)** |

Los CRC de salida son idénticos en ambas (`0x9cffcad4` foto,
`0x288b6a59` gradiente). La poda por byte sale el doble de cara: los
flags rompen la forma vectorizable del escaneo combinado (y en los
patrones del bench Paeth suele seguir vivo hasta el final de la fila,
porque su suma parcial no alcanza el coste `None`). Revertido; el
escaneo combinado actual sigue siendo la mejor formulación medida,
igual que concluyó la ronda 32 para el Adler.

Siguiente palanca: el lote de literales del encoder `runs` de DEFLATE
(dominante en datos foto, donde casi cada byte es un literal), sin
tocar la secuencia de símbolos.

### Ronda 34: lote de literales del encoder `runs` medido y descartado (sin cambio de código)

Dos variantes byte-idénticas (pines de PNG y CRC de salida idénticos en
duplex; RFC 1951 §3.2.6, códigos fijos):

- **v1, tramo literal empaquetado**: tabla `code|len<<16` de una carga y
  pre-escaneo del tramo sin runs ≥3 para empaquetar en registros locales.
  Harness aislado intercalado ×3: foto-alfa 33,2/33,0/33,2 ms frente a
  base 32,9/31,8/32,2 ms → **descartada** (el pre-escaneo cuesta lo que
  ahorra el empaquetado).
- **v2, tabla empaquetada por literal**: una sola carga código+longitud
  por literal, sin pre-escaneo. El harness aislado la midió ganadora
  (foto 30,6/30,5/30,8 frente a 31,6/31,7/31,6 ms), pero el bench
  canónico intercalado ×2 la dio **perdedora**: TOTAL png-encode
  490,7/488,9 frente a 480,3/477,4 ms (+2,3 %), y alfa/full-10pct más
  lentos en ambas rondas. Manda el bench canónico: el harness de un solo
  binario pequeño esconde efectos de layout/enlace → **descartada**.

El escritor vigente (`write_bits` inline con flush de 32 bits, ronda 31)
sigue siendo la mejor formulación medida. Lección de método: una
micro-ganancia de una carga no sobrevive al layout del binario real;
verificar siempre en `cruor-bench` antes de quedarse un cambio.

### Ronda 35: medición de texto por defecto y línea simple pre-dimensionada

Tres micro-rutas byte-idénticas en `cruor-layout`, atacando el coste por
palabra del IFC (muestreo de pilas sobre la fila `layout/realistic-1mb`:
IFC/tokenize y `measure_text` del measurer por defecto entre los marcos
calientes; fases medidas antes: árbol ~130 ms, bloque ~160 ms):

- `DefaultTextMeasurer::measure_text`: vía rápida ASCII (la longitud en
  bytes es el conteo de caracteres; el producto no cambia), evitando el
  bucle general de decodificación UTF-8 por palabra.
- Override `measure_text_styled` en el measurer por defecto: una sola
  llamada concreta en vez del doble salto vtable del default del trait
  (peso/estilo se ignoran en este measurer, como antes).
- `try_format_simple_text_line`: un primer pase valida la forma de línea
  simple (un estilo, tokens palabra/espacio/hifenación), acumula anchos
  en el mismo orden y dimensiona el texto exacto; el segundo construye
  el `String` con una sola asignación en vez de crecimiento amortizado.
  El contenido y las sumas f32 son idénticos.

| A10-7300, bench intercalado ×3 | Base | Ahora | Ratio |
|---|---:|---:|---:|
| `layout/realistic-1mb` | 307,2 ms | **291,6 ms** | **1,05×** |
| `layout/sticky-text-1mb` | 240,5 ms | **225,7 ms** | **1,07×** |

Fidelidad: `cargo test -p cruor-layout` completo en verde y goldens de
`cruor-render` (canvas, wiki_tabs, dsd_slot) byte-idénticos.

### Ronda 36: fast-paths sin asignación en los fixups del árbol de cajas

La fase de construcción del árbol (~130 ms de la fila realista, medida en
la ronda 35) asignaba en cada elemento: `split_blocks_out_of_inlines`
creaba un `Vec` de salida nuevo más un `Vec` de un elemento por hijo
incluso cuando ningún inline contenía bloques, y los fixups de tablas
asignaban dos `Vec` por fila/grupo/tabla aunque los hijos ya fueran
válidos. Cuatro fast-paths que devuelven la entrada intacta cuando ningún
hijo cambiaría (misma secuencia de cajas; CSS 2.2 §9.2.1.1/§17):

- `split_blocks_out_of_inlines`: sin hijo inline con un hijo directo de
  nivel bloque, ningún hijo se divide (la misma condición que usa
  `split_inline_box`); se devuelve el `Vec` de entrada.
- `table_fixup_children`: con solo hijos de nivel fila, el bucle empuja
  cada hijo en orden y no envuelve ni descarta nada.
- `row_group_fixup_children` / `row_fixup_children`: con todos los hijos
  ya filas/celdas, el buffer pendiente queda siempre vacío.

| A10-7300, bench intercalado ×3 | Base (r35) | Ahora | Ratio |
|---|---:|---:|---:|
| `layout/realistic-1mb` | 291,5 ms | **269,1 ms** | **1,08×** |
| `layout/sticky-text-1mb` | 226,3 ms | **207,5 ms** | **1,09×** |

Fidelidad: `cargo test -p cruor-layout` completo en verde y goldens de
`cruor-render` (canvas, wiki_tabs, dsd_slot) byte-idénticos.

### Ronda 37: un solo lookup de estilo por hijo de elemento en el tree builder

El bucle de hijos de `build_box_for_node` consultaba el mapa de estilos
tres veces por hijo de elemento: `is_contents` (display), la presencia
para el estilo heredado de anónimos (`styles.get(..).is_none()`) y la
propia del callee — tres hashes SipHash de la misma clave por elemento.
Ahora el bucle hace un único `styles.get` por hijo de elemento (los
nodos de texto ni lo hacen: su resultado era siempre `None`) y pasa el
`&ComputedStyle` ya obtenido al callee como `fetched_style`; los nodos
de texto y otros no-elemento pasan `None`, que la rama de texto ignora.
Los sitios raíz/paralelos pasan su único fetch igual. Mismo árbol de
cajas resultante (CSS Display 3 §2.5 intacto).

| A10-7300, bench intercalado ×3 | Base (r36) | Ahora | Ratio |
|---|---:|---:|---:|
| `layout/realistic-1mb` | 270,0 ms | **261,8 ms** | **1,03×** |
| `layout/sticky-text-1mb` | 207,3 ms | **203,2 ms** | **1,02×** |

Fidelidad: `cargo test -p cruor-layout` completo en verde y goldens de
`cruor-render` (canvas, wiki_tabs, dsd_slot) byte-idénticos.

### Ronda 38: coste de la igualdad en el interning de estilos, medido y descartado (sin cambio de código)

Diagnóstico temporal (revertido) para acotar la igualdad completa de
`ComputedStyle` en cada hit del bucket de fingerprint del
`StyleCache` de layout: confiar en el fingerprint y saltar el `eq`
daba, intercalado ×2, realista 246,2/247,4 ms frente a base
261,7/258,8 ms y sticky 193,2/195,7 frente a 201,3/199,8 ms. La cota
superior del `eq` es ~13 ms en la fila realista (~5 %).

**No se puede cobrar**: auditoría de `ComputedStyle::compute_fingerprint`
(`crates/css/src/properties/computed/chunk2.rs`) frente a los campos de
`ComputedStyleInner`: el fingerprint es parcial a propósito — mezcla
solo la *longitud* de `font_family` y de `counter_reset`/
`counter_increment`, el espejo `overflow` (no `overflow_x`/`overflow_y`
por separado) y no mezcla `top/right/bottom/left`, `z_index`,
`border_color`/`border_style`, `background_image` ni `transform`. Dos
estilos que difieren solo en esos campos comparten bucket y solo el
`eq` evita compartirlos por error (contadores, recorte vertical y
desplazamientos cambiarían lo pintado). Saltarlo sería incorrecto
aunque los pines del bench no lo noten.

La vía exacta rápida es identidad de asignación (compartir
`Arc<ComputedStyle>` desde la cascada hasta layout en vez de clonar a
`HashMap<NodeId, ComputedStyle>` owned): es un cambio de API
cross-crate (css → paint → layout → render) que queda registrado como
trabajo futuro, no como micro-opt. Código sin cambios tras revertir el
diagnóstico; esta ronda queda solo documentada.

### Ronda 39: hash Fx del testigo de texto del memo intrínseco

Diagnóstico temporal (revertido) acotando el hash SipHash del testigo
de texto en `IntrinsicMemo::measure` (cada probe de una caja de texto
rehasheaba su contenido): ~3 ms en ambas filas intercalado ×2. Se
sustituye por un hash Fx (rotar-xor-multiplicar sobre chunks de 8
bytes, resto por byte): sigue siendo una huella de 64 bits del texto
completo para el testigo, sin el coste del SipHash por probe.

| A10-7300, bench intercalado ×3 | Base (r37) | Ahora | Ratio |
|---|---:|---:|---:|
| `layout/realistic-1mb` | 262,0 ms | **260,4 ms** | **1,01×** |
| `layout/sticky-text-1mb` | 202,5 ms | **202,0 ms** | **1,00×** |

Ganancia pequeña (el diagnóstico sin hash ya marcaba la cota en
~1,2–1,8 %): se conserva por consistente en la fila realista (3/3
rondas) y sin cambio semántico. Fidelidad: `cargo test -p cruor-layout`
completo en verde y goldens de `cruor-render` byte-idénticos.

### Ronda 40: FxHash en las cachés del `FontTextMeasurer` (ruta caliente)

La ruta de producción del IFC mide cada palabra con
`measure_text_styled`: lock del mutex de la caché + `get` SipHash en
`advances` (y `ensure_family`/`metrics` en los caminos de familia/métricas).
Los tres mapas de `MeasurerCache` pasan a un hasher FxHash en árbol
(rotar-xor-multiplicar sobre chunks de 8 bytes, sin dependencias
nuevas): solo cambia la colocación en buckets — la igualdad de clave
sigue verificando cada hit, y los anchos devueltos no cambian.

Medido con harness temporal sobre el pipeline real (documento realista
de 1 MiB, `layout_document_with_measurer` con
`FontTextMeasurer::bundled()`, pin geométrico del árbol idéntico en
todas las corridas), intercalado ×3:

| Fase | Base (SipHash) | Ahora (FxHash) |
|---|---:|---:|
| caché caliente (hits) | 359,7 ms/layout | **357,0 ms** |
| caché fría (measurer nuevo/página) | 422,3 ms/layout | **422,3 ms** |

Ganancia pequeña y solo en caliente (~0,7 %, 3/3 rondas): en frío el
coste lo domina el shaping de las palabras distintas, no el hash. Se
conserva por consistente en la ruta de hits repetidos (forced layouts
de scripts sobre la misma página reutilizan el measurer).

Fidelidad: pin geométrico idéntico (105.573 cajas, misma suma), `cargo
test -p cruor-layout` completo en verde, goldens de `cruor-render`
byte-idénticos.

### Ronda 41: recorrido de descendientes con bitset y pila directa

`Document::descendants` era el denominador común de muchos barridos completos
por render (`collect_svgs_and_symbols`, `stylesheet_signature`,
`has_inline_timeline_hints`, recolección de hojas/estilos, fondos, medios…).
Cada llamada construía un `HashSet<NodeId>` con SipHash por nodo y, para cada
elemento, un `Vec` temporal de hijos vía `collect_siblings`, antes de devolver
la instantánea pre-order.

`collect_descendants` usa ahora:

- un bitset de visitados indexado por slot del arena (`Vec<u64>`), sin hashes
  ni asignaciones por nodo;
- un recorrido directo desde `last_child` por `prev_sibling`, empujando los
  hijos en orden inverso sobre la pila para conservar exactamente el pre-order;
- el mismo límite por nodos vivos y el bitset para seguir terminando ante
  cadenas de hermanos/padres corruptas.

Test nuevo: orden pre-order con ramas y terminación/no repetición con ciclo de
hermanos y hijo apuntando al padre.

| Corpus 100 snapshots (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| md5 distintos | — | **0/100** |
| total (mediana absoluta) | 156,0 ms | 157,8 ms (ruido de carga) |
| delta pareado mediano | — | **−6,01 ms/página** |
| delta pareado medio | — | **−4,06 ms/página** |

| Página (6 rondas alternadas, 1024×768) | md5/píxeles | Total antes → ahora | Delta pareado mediano |
|---|---|---|---:|
| IANA local | idénticos | 1.478,9 → **1.412,6 ms** | **−74,8 ms** (medio −87,9) |
| tokio snapshot | idénticos | 91,1 → **87,2 ms** | **−4,9 ms** (medio −10,7) |

En IANA el parche reduce sobre todo `styles` (332,2 → 301,3 ms; delta pareado
−35,5 ms) y `paint` (124,5 → 115,6 ms; −9,0 ms). `cruor-core` 95/95,
`clippy -p cruor-core -D warnings`, golden de canvas y `fmt` en verde.
`check_arch` sigue reportando 7 violaciones preexistentes de `origin/main`
(`selector/chunk3.rs`, `fonts/db.rs`, `fonts/db/shape.rs`, `render/main.rs`,
`render/pipeline/resources.rs`, `js/vm/dom_interfaces.rs`, `js/vm/heap.rs`);
`crates/core/src/iter.rs` queda en 180 líneas.

### Ronda 42: fusión de fragmentos de texto por identidad de estilo y `Cow` en elipsis

El perfil interno de `format_line` en IANA (11.089 IFC, 17.526 llamadas a
`format_line`, 45.724 tokens genéricos) repartió el coste de `format` (~102 ms):
`text` 36,1 ms, `boxend` 13,7 ms, `simple` 8,2 ms, `close` 7,0 ms, `pass1`
6,7 ms, `atomic` 6,3 ms, `setup` 4,7 ms, `boxstart` 1,9 ms.

Dos causas byte-idénticas en la ruta caliente:

- `push_text_fragment` comparaba `last.style.as_deref() == Some(style)`, una
  igualdad profunda de `ComputedStyle` (~85 campos) por cada palabra/espacio
  para decidir si fusionaba el fragmento. Ahora comprueba antes la identidad de
  asignación (`shares_allocation_with`) y solo cae a la igualdad profunda si
  las `Arc` son distintas; el resultado de la fusión es exactamente el mismo.
- `ellipsize_text` devolvía `String` y asignaba `text.to_owned()` en cada token
  aunque el contenedor no tuviera `text-overflow: ellipsis`. Ahora devuelve
  `Cow<'a, str>`: los tokens que no necesitan elipsis no asignan, y solo se
  construye el `String` del nodo de texto nuevo o del texto elidido.
- `translate_box` traduce primero la raíz y evita asignar la pila para cajas
  hoja; para cajas con hijos usa una pila con capacidad exacta.

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| delta pareado mediano | **−1,16 ms/página** | **−2,19 ms/página** |
| delta pareado medio | **−6,19 ms/página** | **−7,19 ms/página** |
| `layout` delta pareado mediano | −0,38 ms | −0,86 ms |
| `layout` delta pareado medio | −1,46 ms | −3,25 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Total delta pareado mediano (r1 / r2) | Layout delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | **−45,9 / −18,2 ms** | **−30,2 / −6,4 ms** |
| tokio snapshot | idénticos | +0,4 / −1,6 ms (ruido) | −0,1 / +0,2 ms |

Validación: `cruor-layout --lib` 26/26, `fmt` y `diff --check` limpios. El
objetivo 100× sigue lejos; esta ronda reduce el coste por token de la
formación de líneas y el layout de IANA.

### Ronda 43: evitar DFS paralelos inútiles, fast path de una línea y `Cow` en intrínsecos

Tres mejoras byte-idénticas en `cruor-layout`:

1. **Guard paralelo**: `layout_block_children` llamaba a
   `is_parallel_safe_subtree` (DFS completo, con `Vec` nuevo) para cada hijo
   aunque el contenedor tuviera menos de `MIN_PARALLEL_BLOCK_CHILDREN` (16)
   hijos restantes y nunca pudiera entrar en `run_parallel_slice`. En IANA los
   ancestros de la tabla (~50k cajas) recorrían su subárbol completo 6–7 veces
   antes de llegar a `layout_table`. El guard `total_children - index >= 16`
   elimina esos recorridos.
2. **`break_into_lines`**: fast path cuando no hay `ForcedBreak` y el ancho
   acumulado nunca supera `container_width`: recorta la línea final con
   `finalize_line(tokens)` directamente, sin `VecDeque` ni drenaje/conversión.
3. **Intrínsecos de texto**: `collect_intrinsic_widths` usa `Cow` para no
   asignar cuando el colapso de espacios es identidad y reutiliza
   `max_content` como `min_content` cuando el texto tiene una sola palabra
   completa, evitando una segunda medición idéntica.

| Corpus 100 snapshots (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| md5 distintos | — | **0/100** |
| total, delta pareado mediano | — | **−0,64 ms/página** |
| total, delta pareado medio | — | **−2,00 ms/página** |
| `layout`, delta pareado mediano / medio | — | **−0,58 / −3,47 ms** |

| Página (6 rondas alternadas) | md5 / píxeles | Total antes → ahora | Delta pareado mediano |
|---|---|---|---:|
| IANA local | idénticos | 1.393,1 → **1.266,8 ms** | **−133,1 ms** (medio −125,0) |
| tokio snapshot | idénticos | 86,5 → 87,6 ms (ruido) | −0,6 ms |

En IANA `layout` baja de 540,8 a **417,3 ms** (delta pareado −123,4 ms); el
resto es el guard paralelo más los fast paths de línea/intrínsecos.
Validación: `cruor-layout --lib` 26/26, `fmt` y `diff --check` limpios.

### Ronda 44: sharing sin revalidación inútil, índice de tags sin minúsculas y firma DOM opcional

Tres mejoras byte-idénticas en la cascada y el pipeline de estilos:

- **Sharing sin selectores de contexto**: `Candidate` precomputa
  `context_dependent` (`selector.depends_on_context()`) y `SharingEntry` guarda
  `has_context`. En `can_share`, si ni la entrada ni los candidatos del nodo
  tienen selectores dependientes de contexto, se devuelve `true` justo después
  de las comprobaciones de sujeto/parent_key/atributos, sin calcular
  `context_key`, sin construir el contexto perezoso y sin entrar en `revalidate`.
  Con `depends_on_context() == false` en ambos lados, `revalidate` ya devolvía
  `true` sin evaluar selectores ni consumir presupuesto.
- **Índice de tags**: `Buckets::extend_element_name` hacía
  `local_name.to_ascii_lowercase()` para cada elemento aunque el nombre ya fuera
  minúsculas (el caso común); ahora consulta el nombre prestado y solo asigna
  si contiene mayúsculas ASCII.
- **Firma DOM**: `resources.rs` calculaba `style_dom_signature(&document)`
  siempre; ahora solo se calcula cuando hay una entrada cacheada que pueda
  consumirla (en `--no-scripting` no existe).

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | −0,41 ms | 0,00 ms |
| `styles`, delta pareado mediano / medio | −0,76 / −0,49 ms | −0,25 / −1,34 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Total delta pareado mediano (r1 / r2) | Styles delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | **−26,3 / −68,5 ms** | **−20,0 / −40,1 ms** |
| tokio snapshot | idénticos | +1,0 / −1,0 ms (ruido) | +0,5 / −0,8 ms |

Validación: `cruor-css --lib` **258/258**, `fmt` y `diff --check` limpios.

### Ronda 45: paint sin recorridos vacíos, índice inline en una pasada y parse sin copias de 1 MB

Lote byte-idéntico en `paint`, `net` y `render`:

- **Flags de paint**: `tree_paint_flags` recorre el árbol una vez y devuelve
  `effects`, `has_floats` y `has_stacking_contexts` (excluyendo al raíz, que
  siempre es contexto de stacking). Si solo existe el contexto raíz no se
  construye el índice de stacking contexts; si no hay floats se omiten las
  pasadas `paint_floats`.
- **`push_inline_children`**: una sola pasada hacia delante con ordinal
  creciente de list items y una inversión del tramo de pila, en vez de contar
  list items y volver a recorrer los hijos en reversa.
- **Imágenes**: sin transform se reutiliza `Arc::clone` del bitmap pintado en
  vez de clonar el `RgbaImage` completo.
- **Referrer**: `ReferrerPolicy::from_meta_html` busca `<meta` y `>` con un
  helper ASCII case-insensitive sobre los bytes, sin `to_ascii_lowercase()` de
  todo el HTML (~1 MB en IANA).
- **Hints HTML**: un único barrido busca `<svg` y `<template`; si no hay
  `<template` no se ejecuta `expand_declarative_shadow_roots` (recorría el DOM
  completo para no encontrar plantillas).

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | −0,42 ms | **−0,58 ms/página** |
| total, delta pareado medio | −9,66 ms | **−2,12 ms/página** |
| `paint`, delta mediano / medio | −0,17 / −5,35 ms | −0,15 / −2,12 ms |
| `decode_parse`, delta mediano / medio | −0,27 / −3,45 ms | −0,19 / −1,61 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Total delta pareado mediano (r1 / r2) | Paint (r1 / r2) | Decode (r1 / r2) |
|---|---|---|---:|---:|---:|
| IANA local | idénticos | **−17,7 / −35,7 ms** | **−16,8 / −20,0 ms** | **−9,4 / −13,0 ms** |
| tokio snapshot | idénticos | −3,8 / −1,5 ms | −0,04 ms | −0,9 / −0,3 ms |

Validación: `cruor-paint --lib` **23/23**, `fmt` y `diff --check` limpios.
La suite de `cruor-net` no se ejecutó completa para no lanzar una compilación
larga de dev-dependencies; la ruta `from_meta_html` queda cubierta por los 100
snapshots y por IANA/tokio con md5/píxeles idénticos.

### Ronda 46: layout legacy sin memo en celdas inline y sin allocations por celda

Lote byte-idéntico en `cruor-layout`:

- `intrinsic_content_widths_uncached` omite el `IntrinsicMemo` (locks,
  `Witness`, hashes y dos `HashMap`) para celdas legacy cuyos hijos son todos
  inline. Ese recorrido sondea cada caja una sola vez y el primer IFC hace
  `pos.memo.clear()`, así que no había ningún hit que conservar; las celdas con
  bloques/flex/grid mantienen el camino memoizado. Test nuevo de igualdad
  bit-a-bit cached/uncached.
- `intrinsic_content_height` recorre los hijos una vez sin construir
  `Vec<&LayoutBox>`.
- La tabla legacy reutiliza los edges horizontales ya resueltos en el cálculo
  de columnas cuando `table_content_width` y `available_width` tienen los
  mismos bits (evita un segundo `resolve_horizontal_edges` por celda).
- Se salta la segunda pasada de `vertical-align` cuando la altura resultante es
  bit-idéntica a la intrínseca, `layout_out_of_flow_children` cuando no hay
  posiciones estáticas, y se comprueba `float_extent` antes de clasificar el
  contenedor como formatting context independiente.

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | −0,02 ms | +0,65 ms (ruido) |
| `layout`, delta mediano / medio | −0,03 / −1,44 ms | +0,02 / +1,61 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Layout antes → ahora | Layout delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | 445,0 → **393,0 ms** (r1) / 418,8 → **380,4 ms** (r2) | **−52,3 / −37,9 ms** |
| tokio snapshot | idénticos | 4,1 → **4,0 ms** / 4,0 → **3,8 ms** | −0,08 / −0,12 ms |

En IANA el total baja −38,3 / −34,9 ms de mediana pareada. El corpus no muestra
una señal distinguible del ruido de la máquina en esta ronda (el ahorro se
concentra en tablas con muchas celdas inline como IANA). Validación:
`cruor-layout --lib` **27/27**, `fmt` y `diff --check` limpios.

### Ronda 47: índice CSS y sharing con claves UTF-16 prestadas

Lote byte-idéntico en `crates/css`:

- `Buckets::by_id`/`by_class` usan claves `Vec<u16>`; la consulta lee
  `element.get_attribute_units("id"/"class")` prestado, sin decodificar un
  `String` por elemento (~10k clases en IANA). Los tokens de `class` se separan
  por whitespace ASCII exactamente como `split_ascii_whitespace`; cualquier
  unidad sustituta aislada cae al decodificado lossy para conservar la
  igualdad de `.�` con U+FFFD. `RuleIndex::insert` codifica la clave una sola
  vez.
- `collect_cached` cuenta las extensiones de buckets: solo hace
  `sort_unstable()+dedup()` si hay más de una fuente (o un token de clase
  repetido); un único bucket ya está en orden de fuente y sin duplicados.
- El Bloom de ancestros y `subject_key`/`ancestor_key` hashean las unidades
  UTF-16 en streaming con la misma secuencia UTF-8 lossy que antes, sin
  `value_str()`; `ancestor_key` añade guardas por máscara (`classes/ids/
  attributes != 0`).
- `state_mask` lee una sola vez `StateContext` y usa `get_attribute_units`
  para `data-cruor-*`.

| Corpus 100 snapshots (A/B pareado) | Antes | Ahora |
|---|---:|---:|
| md5 distintos | — | **0/100** |
| total, delta pareado mediano / medio | — | −0,37 / −0,10 ms |
| `styles`, delta pareado mediano / medio | — | **−0,22 / −0,28 ms** |

| Página (6 rondas alternadas) | md5 / píxeles | Styles antes → ahora | Delta pareado mediano |
|---|---|---|---:|
| IANA local | idénticos | 287,4 → **260,0 ms** | Total **−42,3 ms**; styles **−26,5 ms** |
| tokio snapshot | idénticos | 12,8 → **12,5 ms** | Total −2,8 ms |

Validación: `cruor-css --lib` **258/258**, `fmt` y `diff --check` limpios.

### Ronda 48: parser HTML sin clones/copias por nodo y texto de tabla agrupado

Lote byte-idéntico en `cruor-core` y `cruor-html`:

- `Document::create_element` aplica `make_ascii_lowercase()` en sitio para
  elementos HTML, en vez de asignar una `String` nueva por elemento.
- `Attribute::new_utf8` codifica un valor `&str` directamente a UTF-16; lo usan
  `build_attributes` y `create_foreign_element`, evitando clonar el `String` del
  token y descartarlo.
- `append_text`/`insert_text_before` consumen su `Vec<u16>` al crear un nodo de
  texto nuevo, sin `to_vec()` adicional; las variantes `*_units` conservan su
  API.
- El tokenizador reutiliza el buffer de `last_start_tag` en cada start tag en
  vez de asignar una `String` nueva.
- `InTableText` conserva la capacidad de `pending_table_characters` entre runs
  y agrupa los runs de whitespace ASCII en un único `insert_text_run` cuando
  comprueba que el nodo de texto resultante y el límite de 16 MiB coinciden
  con el bucle carácter a carácter; en caso contrario usa el camino original.

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | **−4,04 ms/página** | −0,91 ms/página |
| total, delta pareado medio | **−8,98 ms/página** | **−13,17 ms/página** |
| `decode_parse`, delta mediano / medio | −0,96 / −2,70 ms | −0,21 / +0,07 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Decode antes → ahora | Decode delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | 265,0 → **231,4 ms** (r1) / 250,1 → **230,8 ms** (r2) | **−20,7 / −16,2 ms** |
| tokio snapshot | idénticos | 6,0 → 4,1 ms / 4,6 → 4,0 ms | −1,9 / −0,1 ms |

En IANA el total baja −17,2 / −11,4 ms de mediana pareada. Validación:
`cruor-core --lib` **95/95**, `cruor-html --lib` **65/65**, `fmt` y
`diff --check` limpios.

### Ronda 49: sharing sin candidatos innecesarios, buckets podados y FastHash en CSS

Lote byte-idéntico en `crates/css`:

- `SharingEntry` ya no guarda `candidates_hash`: en `can_share` con listas sin
  selectores de contexto se devuelve antes; en el resto, `lookup` compara
  exactamente `source.candidates.as_ref() == candidates` y, si coinciden, mueve
  la lista y el contexto ya probados sin asignar ni copiar. Las entradas sin
  contexto guardan `Box::default()` y `context: None`.
- `insert_entry` poda del mapa `buckets` las claves cuyo `Vec<NodeId>` queda
  vacío al reemplazar o expulsar entradas (los `<a>` con subject único ya no
  dejan ~1.700 buckets vacíos acumulados).
- `context_matches` usa `FastBuildHasher`; los cuatro mapas de `Buckets`
  (`by_id/by_class/by_tag/by_attribute`) también, manteniendo igualdad exacta.
- Fast path ASCII (`unit < 0x80`) en los hashes UTF-16 de `subject_key`/
  `ancestor_key` y del Bloom de ancestros, con la misma secuencia de bytes que
  el decodificado lossy general.

| Corpus 100 snapshots (2 rondas A/B pareadas) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | +0,04 ms | +0,34 ms (neutro) |
| `styles`, delta mediano / medio | **−0,67 / −1,26 ms** | **−0,47 / −0,70 ms** |

| Página (6 rondas alternadas) | md5 / píxeles | Styles antes → ahora | Styles delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | 279,7 → **250,3 ms** (r1) / 261,8 → **252,8 ms** (r2) | **−20,8 / −10,6 ms** |
| tokio snapshot | idénticos | 11,9 → 12,1 ms / 12,5 → 12,0 ms | −0,4 / −0,2 ms |

En IANA el total baja −38,8 / −9,3 ms de mediana pareada. Validación:
`cruor-css --lib` **258/258**, `fmt` y `diff --check` limpios.

### Ronda 50: merge de DisplayList en bloque y texto sin `chars().collect()`

Dos micro-optimizaciones byte-idénticas en `display` y `paint`:

- `DisplayList::merge`: si la lista del worker no contiene nodos espaciales ni
  clips (`spatial_nodes`/`clip_nodes` vacíos), no hay nada que remapear; se
  trunca al tope `MAX_DISPLAY_LIST_ITEMS` y se hace `append` del `Vec` completo
  en vez de recorrer item a item con `remap_item_nodes` + `push`.
- `paint_text_run`: para runs dentro de `MAX_TEXT_RUN_CHARS` se usa
  `text.to_owned()` en vez de `text.chars().take(..).collect()`; los runs
  truncados conservan el camino general.

| Corpus 100 snapshots (3 rondas A/B pareadas) | R1 | R2 | R3 |
|---|---:|---:|---:|
| md5 distintos | **0/100** | **0/100** | **0/100** |
| total, delta pareado mediano | +0,34 ms | −0,45 ms | **−0,90 ms** |
| total, delta pareado medio | +1,78 ms | −4,16 ms | **−7,50 ms** |
| `paint`, delta pareado mediano | −0,05 ms | −0,03 ms | −0,02 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Paint delta pareado mediano (r1/r2/r3) | Total delta pareado mediano |
|---|---|---|---:|
| IANA local | idénticos | −5,7 / −2,7 / +1,3 ms | +12,7 / +13,3 / **−8,4 ms** |
| tokio snapshot | idénticos | −0,02 / −0,03 / −0,03 ms | +4,4 / +2,5 / +4,1 ms |

La señal de `paint` es pequeña y el total de IANA queda dentro del ruido de la
máquina (±13 ms); se conserva por reducir trabajo real en el merge paralelo y
en la construcción de items de texto, con 0/100 md5 y píxeles idénticos.
Validación: `cruor-display --lib` **11/11**, `cruor-paint --lib` **23/23**,
`fmt` y `diff --check` limpios.

### Ronda 51: perfil determinista por defecto (el paralelo era más lento en 2 vCPU)

Medición pareada en esta máquina de 2 vCPU con el mismo binario:

| IANA local (perfil) | Determinista | Performance |
|---|---:|---:|
| `styles` (mediana de 4) | **166,3 ms** | 286,3 ms |
| `paint` (mediana de 4) | **96,2 ms** | 134,2 ms |
| total (mediana de 4) | **1.037,4 ms** | 1.282,6 ms |

En 30 snapshots el total mediano también favorecía al determinista
(**81,9 vs 102,1 ms**; delta pareado mediano −16,0 ms, medio −23,4 ms).
La salida es byte-idéntica entre perfiles: **0/100 md5 distintos** en el corpus
y md5/píxeles idénticos en IANA y tokio. Se restaura `ExecutionProfile::Deterministic`
como default del CLI y `--profile performance` queda como opt-in explícito; los
límites de scripting siguen ligados a un `--profile performance` explícito.

| Corpus 100 snapshots (2 rondas A/B pareadas, default CLI) | Ronda 1 | Ronda 2 |
|---|---:|---:|
| md5 distintos | **0/100** | **0/100** |
| total, delta pareado mediano | **−14,68 ms/página** | **−17,70 ms/página** |
| total, delta pareado medio | **−19,01 ms/página** | **−22,65 ms/página** |
| `styles` delta mediano | −2,51 ms | −3,02 ms |
| `layout` delta mediano | −2,95 ms | −3,34 ms |
| `paint` delta mediano | −3,30 ms | −3,52 ms |
| `raster` delta mediano | −4,77 ms | −4,73 ms |

| Página (6 rondas alternadas) | md5 / píxeles | Total antes → ahora | Delta pareado mediano (r1 / r2) |
|---|---|---|---:|
| IANA local | idénticos | 1.152,2 → **1.011,7 ms** / 1.150,8 → **1.012,6 ms** | **−136,4 / −144,0 ms** |
| tokio snapshot | idénticos | 85,8 → **77,0 ms** / 83,4 → **74,0 ms** | **−10,0 / −9,8 ms** |

Validación de fidelidad frente a Chromium: `hn_visual_parity_tests` pasa con
**MAE 10,683** frente al límite de 18,0 usando la captura real
`hn_chrome_reference.png`. Tests del binario `render`: **11/11**.

**Descartado (Ronda 51b)**: pase rápido global de bloques de paint con
`block_paint/clips/hidden` y recorrido mínimo de hit regions. Medido A/B dos
veces: `paint` +0,02/+0,01 ms en corpus y +3,2/+3,4 ms en IANA, total +1,0/−0,3 ms
en corpus; se revirtió sin commitear. El pase de bloques original ya usa el
paralelismo y el recorrido secuencial mínimo no compensa.

### Ronda 52: caché estructural de layout de celdas complejas repetidas

La instrumentación temporal de IANA desglosó el layout final (374 ms):
`tree_build` 91,7 ms, anchos intrínsecos de columnas 77,6 ms y layout de filas
199,3 ms. Dentro de las filas, las IFC costaban 180,9 ms: 7.262 IFC, de ellas
4.816 celdas complejas con `inline-flex` (estados/tipos `Active`, `Generic`,
`Retired`…). 7.199 de las 11.236 celdas repiten exactamente su subárbol.

- **Descartado**: caché de anchos intrínsecos. Las celdas únicas (4.029) siguen
  costando 71,3 ms de medición y el sondeo estructural añade 17,5 ms; la caché
  de avances de `FontTextMeasurer` ya abarata los textos repetidos, así que el
  balance neto no compensa (se revirtió).
- **Descartado**: extender la caché de celdas planas `<td>texto</td>`. El camino
  de acierto (clonar línea + `calculate_block_height`) cuesta casi lo mismo que
  maquetar una línea de texto simple; el layout de IANA subía ~+8–10 ms.
- **Conservado**: `legacy/cache.rs` cachea solo celdas no planas y solo
  materializa la plantilla cuando una clave estructural se repite por segunda
  vez, de modo que las celdas únicas solo pagan un hash y no clonan/retienen
  plantillas. La clave incluye punteros de estilo, ancho de contenido, wrap,
  bordes verticales de la celda y el subárbol crudo (tipo, texto, flags,
  `intrinsic_size`). En acierto se clonan los hijos relativos al origen, se
  traducen a la celda actual, se remapean los `NodeId` de elementos en preorden
  y se reutiliza la altura intrínseca ya calculada. Celdas con posición no
  estática, floats, pseudos, stacking contexts o contenido no inline caen al
  camino regular, igual que cerca del límite de profundidad de layout.

| Corpus 100 snapshots (A/B pareado) | Resultado |
|---|---:|
| md5 distintos | **0/100** |
| `layout` delta pareado mediano / medio | +0,01 / −0,56 ms |

| IANA local (A/B pareado) | md5 / píxeles | Layout antes → ahora | Delta pareado |
|---|---|---|---:|
| 6 pares directos | idénticos | mediana 417,5 → **341,8 ms** | **−61,0 a −76,5 ms** (un par −140,0) |
| `paired_iter` (6 rondas) | idénticos | 397,9 → **354,7 ms** | **−46,95 ms** mediana |

El total de IANA en la máquina compartida tuvo ruido (±100 ms en esa ventana),
pero el layout mejoró de forma consistente en todos los pares. tokio mantiene
md5 y píxeles idénticos. `cruor-layout --lib`: **27/27**. La ronda CSSOPT4
(recorrido único de atributos en índice/ancestros/state_mask) se midió y se
descartó: corpus +0,55 ms y `styles` de IANA +2,2 ms, revertida.

### Ronda 53: parser HTML — menos allocaciones y transiciones fusionadas

El trazado de `decode_parse` en IANA mostró que el parse HTML puro costaba
212,5 ms (de 222 ms totales de la fase): `Tokenizer::from_str_input` 7,8 ms,
bucle de tokens ~264 ms con instrumentación (tok ~67 ms, árbol ~130 ms,
+fusión de caracteres/texto). Un benchmark aislado (`parse_bench` temporal,
mediana de 21 ejecuciones sobre IANA en release) sirvió para medir cada lote.

- `cruor-core`: `Document::append_text` / `insert_text_before` codifican UTF-16
  con capacidad reservada (`text.len()`) y extienden el nodo de texto existente
  sin construir un `Vec<u16>` temporal; `Attribute::new`/`new_utf8`/
  `with_namespace` reservan igual. Se eliminan los helpers `append_text_owned`
  / `insert_text_owned_before` que quedaron sin uso.
- `cruor-html`: `open_html_counts` conserva las entradas con contador cero como
  caché de nombres de etiqueta (se limpian cuando la pila queda vacía), de modo
  que abrir/cerrar `td`, `span`, `img`… deja de clonar/liberar su `String` en
  cada elemento; las consultas observables siguen mirando solo contadores > 0 y
  el test interno de bookkeeping compara el mapa activo. `build_attributes`
  retorna vacío sin recorrer nada cuando no hay atributos.
- Tokenizer: desde el estado Data se fusionan `<name` y `</name` directamente
  con el escaneo rápido de nombre de etiqueta (sin pasos intermedios
  TagOpen/EndTagOpen), y una comilla de cierre seguida de `>` emite la etiqueta
  en el acto. El bucle del parser omite `sync_cdata_context` en documentos
  HTML sin contenido foráneo (manteniendo el estado al entrar/salir de SVG/
  MathML).
- InBody: guardas tempranas para `span` e `img` con las mismas reglas que sus
  ramas genéricas/void, evitando recorrer la cadena larga de guardas en las
  ~9.600 etiquetas más frecuentes de IANA.

| Medición | Antes | Ahora | Cambio |
|---|---:|---:|---:|
| IANA parse aislado (mediana) | 171,3 ms | **129,3 ms** | **−42,0 ms (−24,5 %)** |
| IANA decode_parse (A/B pareado) | 223,0 ms | **177,4 ms** | **−44,9 ms** |
| IANA total (A/B pareado) | 953,6 ms | **901,2 ms** | **−44,5 ms** |
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus total: delta pareado mediano / medio | — | **−4,37 / −4,86 ms** | — |
| Corpus decode_parse: delta mediano | — | **−1,00 ms** | — |
| tokio snapshot: md5 / píxeles | — | **idénticos** | decode_parse −0,51 ms |

Validación: `cruor-core --lib` **95/95**, `cruor-html --lib` **65/65**; fmt y
diff-check limpios.

### Validación de fidelidad Chrome/Firefox (2026-12-14)

Referencias reales capturadas en local (ver `docs/VISUAL-PARITY.md`): en HN
1000×700 Cruor queda en MAE **10,683** contra el golden Chromium (límite 18,0),
**10,317** contra Chromium fresco y **19,671** contra Firefox real; Chromium
fresco contra Firefox difiere **20,310** en la misma página. Se versiona
`hn_firefox_reference.png` y se añade
`hn_snapshot_firefox_visual_parity_is_within_the_cross_browser_gate`
(MAE ≤ 22,0), además del gate Chromium existente. En `example.com` 1024×768:
Cruor vs Chrome 1,401, Cruor vs Firefox 1,476, Chrome vs Firefox 0,856. Los dos
tests `hn_visual_parity_tests` pasan (2/2). La cobertura sigue limitada a
páginas autocontenidas, no a los 100 sitios live.

### Ronda 54: paint — poda de hojas en los recorridos de bloques e inline

El trazado de paint en IANA (53.089 items, 50.291 regiones de hit-test) midió
~16 ms en `paint_text_run`, ~14 ms en `paint_background_border` y ~8 ms en
`record`, sobre un total de ~88–90 ms; el resto era recorrido de tareas. Los
dos recorridos iterativos visitaban hojas que nunca pintan:

- `push_block_children` encolaba `TextNode` y `LineBreak` (hojas sin
  background/border ni hijos) para que `run_block_stack` las descartara; ahora
  no se apilan.
- `push_inline_children` encolaba `LineBreak` y nodos de texto compuestos solo
  de espacios, que la visita inline ya ignoraba (ni items ni regiones); ahora
  se filtran antes de apilar.
- `paint_text_run` usa `text.len()` como número de caracteres cuando el texto
  es ASCII (evita un `chars().count()` extra por run).

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `paint` mediano / medio | 1,4 ms | 1,4 ms | **−0,03 / −0,77 ms** |
| Corpus total mediano / medio | 125,3 ms | 127,5 ms | **−0,24 / −3,41 ms** |
| IANA paint | 90,4 ms | **83,8 ms** | **−5,59 ms** |
| IANA total mediano | 927,6 ms | **911,3 ms** | **−16,00 ms** |
| tokio total mediano | 74,8 ms | 74,6 ms | −0,86 ms |

IANA y tokio mantienen md5 y píxeles idénticos; `cruor-paint --lib`: **23/23**.

### Ronda 55: caché de sharing CSS con slots reutilizables

La caché de style sharing usaba `HashMap<NodeId, SharingEntry>`, un bucket
`HashMap<(u128,u8), Vec<NodeId>>` y una lista `recency`. Cada acierto (26.175 de
27.978 elementos en IANA) hacía `remove` de la entrada, `retain` del bucket,
`Vec::remove/insert(0)` en recency y reconstruía la entrada; el perfil CSS
medía ~55 ms en `sharing`. Ahora las entradas viven en slots reutilizables:
un acierto reemplaza solo `entry.node` en su slot (el bucket `(subject,state)`
es el mismo por definición) y mueve el slot al frente de recency. Los slots
fríos se reciclan desde una lista libre y la evicción limpia el bucket.

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `styles` mediano / medio | 11,3 ms | 11,1 ms | **−0,00 / −0,05 ms** |
| IANA `styles` | 157,9 ms | **149,7 ms** | **−7,78 ms** |
| IANA total mediano / medio | 908,7 ms | **892,7 ms** | **−10,43 / −14,70 ms** |
| tokio snapshot | idénticos md5/píxeles | — | total −1,51 ms mediano |

`cruor-css --lib`: **258/258**. Los tests de bookkeeping de la caché comprueban
ahora el orden/evicción sobre los slots.

### Paridad visual ampliada (5 snapshots más, Chrome + Firefox)

Además de HN y example.com, se midieron cinco instantáneas versionadas a
1024×768 contra Chrome y Firefox reales (tabla completa en
`docs/VISUAL-PARITY.md`): `arch_wiki` (Cruor-Chrome 4,134 / Cruor-Firefox
4,275; Chrome-Firefox 4,525), `frogfind` (2,938 / 3,497; 3,681), `semver_org`
(4,846 / 5,196; 5,211), `zig_learn` (7,995 / 7,955; 4,272) y `wiki_css`
(5,335 / 5,643; 5,823). En 4/5 Cruor queda dentro de la dispersión entre
navegadores; `zig_learn` marca una brecha pendiente. Siguen siendo snapshots
bajo `file://` sin CSS externo, no la paridad live de 100 sitios.

### Ronda 56: cascada CSS — evitar allocaciones y recorridos por elemento

- `presentational_declarations` creaba `Vec::with_capacity(2)` en cada elemento
  HTML (27.978 allocaciones en IANA) aunque no hubiera pistas; ahora empieza
  vacío y solo reserva al extender.
- `StyleCollection` registra `has_revert`; `apply_revert_for` retorna sin
  asignar `Vec` ni comparar todas las declaraciones ganadoras cuando ninguna
  regla usa `revert` (con el chequeo de índice obsoleto como `revert-layer`).
- `apply_animations_to_styles` comprueba si algún estilo tiene animaciones antes
  de recorrer `doc.descendants` (54k nodos/allocación de Vec en IANA).
- `finalize_resolved_styles` omite el escaneo de `styles.keys()` para
  `::backdrop` cuando la colección no tiene reglas de backdrop.
- `resolve_single_element` mueve las búsquedas de `parent_style`/`root_style`
  al camino de miss de la caché de estilos (26k elementos compartidos ya no
  hacen dos lookups al mapa).

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `styles` mediano / medio | 10,9 ms | 9,3 ms | **−0,16 / −0,70 ms** |
| Corpus total mediano / medio | 121,1 ms | 129,4 ms | **−0,89 / −2,53 ms** |
| IANA `styles` | 152,2 ms | **147,2 ms** | **−4,97 ms** |
| tokio `styles` / total | 12,4 / 87,4 ms | **9,9 / 78,9 ms** | **−1,50 / −5,71 ms** |

IANA y tokio mantienen md5 y píxeles idénticos. El total de IANA en esa ronda
tuvo ruido en `decode_parse` (+13,5 ms, fase no tocada); `styles` mejoró de
forma consistente. `cruor-css --lib`: **258/258**.

### Paridad con CSS externo real (IANA servida por HTTP local)

Se sirvió `iana.html` + `iana.css` reales mediante un servidor HTTP local
mapeando `/static/css/iana_website…css` y se capturaron Chrome, Firefox y Cruor
a 1024×768 (3 s virtual time; Cruor release `--no-scripting`). Resultados:
Cruor-Chrome **MAE 6,160** (11,98 % píxeles cambiados), Cruor-Firefox
**7,070** (13,27 %), Chrome-Firefox **4,210** (4,11 %). Es la primera medición
con la hoja de estilos externa aplicada en ambos motores; los iconos/fuentes
del snapshot no están disponibles en local y siguen explicando parte de la
diferencia. Documentado en `docs/VISUAL-PARITY.md`.

### Ronda 57: pintura — menos lecturas de estilo y poda del pre-pase de efectos

- `tree_paint_flags` (pre-pase de 13,5 ms en IANA) ya no inspecciona cajas
  generadas por layout (`LineBox`, `AnonymousBlock`, `AnonymousTableRow/Cell`)
  ni hojas de texto/salto: sus campos de posicionamiento/float/stacking son
  siempre los de fábrica y los efectos de estilo sólo pueden venir de un
  ancestro que ya se inspecciona; se siguen recorriendo sus hijos.
- `InlineTask::Visit` guarda visibilidad y `text-decoration` ya combinados al
  empujar cada tarea, evitando releer el estilo de cada caja en el bucle de
  pintura inline (45,6 ms en IANA). El camino paralelo precalcula la
  decoración antes de repartir tareas.

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus total mediano / medio | 121,6 ms | 118,8 ms | **−0,18 / −0,36 ms** |
| IANA `paint` (10 pares alternos) | 86,9 ms | **86,0 ms** | **−0,75 ms** (medio −0,49) |
| IANA total (10 pares alternos) | 904,5 ms | **901,6 ms** | **−1,63 / −4,96 ms** |

IANA y tokio mantienen md5 y píxeles idénticos; `cruor-paint --lib`: **23/23**.

### Ronda 58: carga de imágenes — recorridos sin Vec por nodo, `<img src>` directo y deduplicación file:

- `image_reference_bound` y `collect_image_candidates` recorrían el DOM
  construyendo un `Vec<NodeId>` de hijos por cada nodo (dos asignaciones por
  nodo, ~80k nodos en IANA). Ahora usan `Document::descendants_inclusive`,
  `has_attribute` sin decodificar valores y para `<img src>` simple fuera de
  `<picture>`/`srcset` deciden existencia y URL sin parsear `srcset` ni
  asignar candidatos/respuestas intermedias.
- `resolve_element_image_source` y `select_image_candidate` tienen un camino
  directo para `<img src>` sin `srcset` (fuera de `<picture>`), que devuelve
  el `src` recortado con densidad 1.0 sin construir `Vec` de candidatos,
  ordenar ni clonar tuplas. Semántica idéntica a WHATWG HTML §4.8.4.3.5.
- `ResourceLoader::load_many` también deduplica peticiones no HTTP de un lote
  (`file:`, `data:`, ...): 513 referencias a 13 iconos locales ausentes se
  convertían en 513 aperturas fallidas; ahora es una carga por URL única y los
  duplicados reciben el recurso o el error clonado (los errores con `io::Error`
  no clonable reintentan como antes).

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `images` mediano / medio | 14,0 ms | 13,5 ms | **−0,29 / −0,24 ms** |
| Corpus total mediano / medio | 126,3 ms | 129,7 ms | **−2,11 / −0,84 ms** |
| IANA total (6 pares) | 901,7 ms | **875,4 ms** | **−32,30 / −29,19 ms** |
| IANA fase imágenes (traza) | 47,9 ms | **25,5 ms** | **−22,4 ms** |

IANA y tokio mantienen md5 y píxeles idénticos; `cruor-net --lib`: **233/233**.

### Ronda 59: parser HTML — fusionar estados, contadores O(1) y atributos propios

- El tokenizer fusiona `BeforeAttributeName` + `AttributeName` y
  `BeforeAttributeValue` + valor entrecomillado en el fast path ASCII, además
  de copiar nombres/valores ASCII en bloques y absorber el espacio posterior a
  la comilla; las etiquetas con atributos reducen sus pasos manteniendo
  exactamente las transiciones, errores y posiciones de html5lib.
- `process_text_mode_run` agrupa RCDATA/RAWTEXT/script/plaintext en una sola
  inserción de texto (con la misma supresión del LF inicial) en vez de un
  `append_text` por carácter.
- El libro de elementos abiertos usa flags por slot (`OpenNodeSet`) y
  contadores densos para etiquetas HTML frecuentes con mapa de respaldo
  (`OpenHtmlCounts`); las listas de etiquetas de `InBody`/tablas/scope se
  compilan a `match`.
- Las rutas calientes `span`, `img`, `td`/`th` y `tr` consumen el token por
  valor y mueven `name` y los atributos al DOM sin clonar sus `String`.
- `cruor-core`: codificación ASCII directa a UTF-16 en `Attribute::new_utf8` y
  `append_text`/`insert_text_before`; `cruor-fonts`: `GlyphMetricCache` con
  hasher Fx y lectura perezosa de `.notdef`; `cruor-net`: búsqueda de `<meta`
  filtrando por `<`.

| Medición (A/B pareado) | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `decode_parse` mediano / medio | 6,8 ms | 6,5 ms | **−0,57 / −2,51 ms** |
| Corpus `layout` mediano / medio | 8,7 ms | 8,1 ms | **−0,60 / −0,86 ms** |
| Corpus total mediano / medio | 125,6 ms | 127,8 ms | **−1,69 / −5,40 ms** |
| IANA `decode_parse` | 185,5 ms | **167,6 ms** | **−16,25 ms** |
| IANA `layout` | 324,6 ms | **315,0 ms** | **−8,67 ms** |
| IANA total | 879,6 ms | **847,3 ms** | **−35,94 / −36,68 ms** |
| tokio `decode_parse` / total | 4,8 / 76,7 ms | **4,3 / 76,8 ms** | **−0,45 / −1,14 ms** (mediana pareada) |

IANA y tokio mantienen md5 y píxeles idénticos. Tests: `cruor-core` **95/95**,
`cruor-html` **65/65**, `cruor-fonts` **33/33**, y el gate de conformance
`closed_loop` **8/8** (7.050/7.050 tokenizer, 3.904/3.904 árbol, 2.779
anotaciones de error, serializador y WPT CSS).

### Ronda 60: CSS/layout — estilos canónicos, hash de sharing y línea de texto

- La caché de estilos computados de la cascada guarda cada conjunto de
  declaraciones desde la primera aparición (límite 8192, eliminando
  `style_seen`): los elementos posteriores con la misma clave comparten el mismo
  `Arc` de `ComputedStyle`, de modo que el interning de layout acierta por
  identidad de puntero en vez de comparar ~117 campos.
- `subject_key`/`context_key` del sharing usan un hash por bloques de 8 bytes
  (UTF-8) y de 4 unidades `u16` (UTF-16), manteniendo la comprobación exacta de
  atributos y namespaces ante colisiones.
- `StyleCache` de layout usa el hasher Fx de `text_cache`; la línea simple de
  texto mueve el `String` ya construido en vez de clonarlo al pasar por
  `ellipsize_text`; las referencias a familias de fuentes se montan en una pila
  `[&str; 8]` en el camino de miss de avances; el debug por línea de flex
  comprueba primero `row && items.len() == 9`.

Dos pasadas A/B pareadas intercaladas contra `render-parsefast2`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `styles` mediano (2 pasadas) | 10,8 / 9,7 ms | 9,9 / 8,8 ms | **−0,67 / −0,71 ms** (medio −2,29 / −3,09) |
| Corpus `layout` mediano | 9,2 ms | 8,1 / 9,4 ms | **−0,25 / −0,15 ms** |
| Corpus total mediano | 116,0 / 123,6 ms | 116,4 / 118,1 ms | **−1,58 / −1,45 ms** (medio −4,16 / −0,08) |
| IANA `styles` (pasada limpia) | 151,8 ms | **144,1 ms** | **−6,46 ms** |
| IANA `layout` | 324,4 ms | **320,3 ms** | **−4,32 ms** |
| IANA total (pasada limpia) | 870,6 ms | **857,3 ms** | **−13,05 / −27,53 ms** |
| tokio `styles` / total | 9,2 / 75,5 ms | **8,4 / 72,4 ms** | **−0,73 / −3,27 ms** |

La primera pasada de IANA tuvo ruido externo en fases no tocadas (`total`
+4,17 ms con medio +53,6 ms), pero `styles` mejoró −4,87 ms y `layout` −0,59 ms
en ambas. IANA y tokio mantienen md5 y píxeles idénticos; `cruor-css --lib`:
**258/258**, `cruor-layout --lib`: **27/27**.

### Ronda 61: render — recorridos DOM sin snapshots y hojas de estilo sin allocar nombres

- `stylesheets_helpers::visit_nodes_in_document_order` recorre el DOM con una
  pila de `NodeId` prestada al documento, sin construir el `Vec` de ~54k nodos
  ni un `Vec` de hijos por nodo; lo usan `find_base_url`, `collect_stylesheets`,
  `inline_svg::collect_svgs_and_symbols` y el escaneo de imágenes
  (`image_reference_bound` y `collect_image_candidates`).
- `collect_stylesheets` compara `style`/`link` sin `to_ascii_lowercase()` por
  cada elemento HTML (27.977 `String` evitados en IANA).
- `webfonts::load_webfonts_for_document` omite también `used_face_keys(styles)`
  cuando no hay reglas `@font-face`, no solo el recorrido de codepoints.

Dos pasadas A/B pareadas intercaladas contra `render-cssfast2`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `styles` mediano (2 pasadas) | 9,9 / 8,3 ms | 9,5 / 8,4 ms | **−0,20 / −0,11 ms** |
| Corpus `fonts` mediano | 8,6 / 8,8 ms | 8,4 / 8,7 ms | **−0,17 / −0,08 ms** |
| Corpus total mediano | 118,0 / 113,7 ms | 123,5 / 116,4 ms | **−0,27 / +0,03 ms** (medio −3,90 / +9,42 con outliers) |
| IANA `styles` | 142,7 / 145,0 ms | **135,5 / 138,1 ms** | **−6,79 / −6,68 ms** |
| IANA total (pasada 1) | 848,3 ms | **823,7 ms** | **−26,03 / −24,16 ms** |
| IANA total (pasada 2, ruido en fases no tocadas) | 848,4 ms | 850,5 ms | +0,26 ms mediana |
| tokio total | 77,3 / 74,0 ms | **77,0 / 72,5 ms** | **−1,40 / −2,02 ms** (mediana) |

La pasada 2 de IANA tuvo ruido en `decode_parse`/`layout`/`paint` (+2,4/+4,5/+3,9 ms
mediana) ajenos a la ronda; `styles` bajó −6,7 ms en ambas. IANA y tokio mantienen
md5 y píxeles idénticos. `cruor-render --lib`: **196/196**.

### Paridad live adicional (2026-12-15)

`tools/live_parity.py` contra Chrome 159 en tres sitios live nuevos:
`lobsters` MAE 8,481 (10,72 % píxeles), `httpbin_forms` 5,338 (6,88 %) y
`sqlite_lang` 25,768 (17,28 %). Firefox headless no pudo capturar en esta
máquina por fallo SWGL (`RenderCompositorSWGL failed mapping default
framebuffer`); el gate versionado `hn_visual_parity_tests` (Chrome y Firefox)
pasa 2/2. Detalle en `docs/VISUAL-PARITY.md`.

### Ronda 62: IFC — camino rápido para celdas de texto plano en una línea

- `layout_inline_formatting_context_with_measurer_and_pos` reconoce el caso de
  un contenedor con un único hijo `TextNode` ASCII, `white-space: normal|nowrap`,
  sin transformación, bidi ni guiones, cuya anchura sin recortar cabe en la
  línea. Reproduce exactamente `tokenize_text` + fast path de una línea +
  `finalize_line` + `try_format_simple_text_line` (colapso de espacios,
  acumulación f32 de anchos en orden de tokens, strut/baseline,
  `text-decoration`, alineación y caja de línea) sin asignar los buffers
  intermedios de tokens/estilos/líneas. Cualquier caso no elegible cae al IFC
  general sin cambios.
- **Descartado**: caché estructural de anchos intrínsecos por celda. Medía
  7.199 aciertos de 11.228 celdas, pero el coste de hash+igualdad exacta era
  7,9 ms y el ahorro de medición ~8 ms (neto ≈0); revertido.

Dos pasadas A/B pareadas intercaladas contra `render-base3`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** | — |
| Corpus `layout` mediano | 8,0 ms | 7,8–8,8 ms | −0,03 / −0,07 ms (medio ruidoso) |
| Corpus total mediano | 124,6 / 116,5 ms | 125,8 / 115,8 ms | +0,05 / −0,41 ms |
| IANA `layout` | 313,6 / 314,7 ms | **292,8 / 294,7 ms** | **−21,23 / −20,88 ms** |
| IANA total | 823,8 / 829,6 ms | **796,9 / 801,0 ms** | **−32,22 / −30,71 ms** (medio −31,78 / −26,68) |
| tokio `layout` | 3,2 ms | 3,2 ms | −0,04 / +0,01 ms |

IANA y tokio mantienen md5 y píxeles idénticos en ambas pasadas. `cruor-layout --lib`:
**27/27**.

### Ronda 63: caché de métricas de fallback por cadena + carácter

- `FontDatabase::measure_text` resolvía cada carácter fuera de la cadena de
  fallback (CJK, árabe, índico, etc.) volviendo a recorrer y puntuar todas las
  caras de la base en cada palabra única, aunque el glifo ya estuviera resuelto.
  Ahora `cached_fallback_metric` memoiza `(advance, units_per_em)` por hash de
  cadena + verificación exacta de identidades de cadena, peso, estilo y carácter.
  La caché se invalida al cargar fuentes/alias o cambiar
  `allow_system_fallback`, y conserva exactamente la métrica `.notdef` cuando no
  hay cara de fallback.
- **Evidencia A/B pareada (2 pasadas intercaladas contra `render-base4`)**:
  - Corpus 100: **0/100 md5 distintos** en ambas pasadas; `layout` pareado
    −0,01 / −0,03 ms mediano; total +0,87 ms (ruido) / −0,13 ms.
  - IANA: **md5 y píxeles idénticos**; `layout` 293,5 → **255,4 ms**
    (−37,42 mediana) y 298,6 → **264,9 ms** (−35,05 mediana);
    total 795,2 → **765,9 ms** (−26,46) y 818,8 → **781,7 ms** (−42,93).
  - tokio: **md5 y píxeles idénticos**; `layout` 3,2 → 3,2 ms (sin cambio).
- Tests: `cruor-fonts` lib **33/33** + integración `font_engine` **34/34**
  (incluye test nuevo de consistencia e invalidación al cargar fuentes),
  `cruor-layout --lib` **27/27**, `cruor-render --lib` OK.

### Ronda 64: IFC — camino rápido de texto ASCII con salto de línea y menos reservas

- `plain_wrap.rs`: el camino rápido de un único nodo de texto ASCII se extiende
  a texto que envuelve en varias líneas por espacios (`white-space: normal`,
  sin guiones, bidi, justificación ni ellipsis). Reproduce exactamente
  `tokenize_text` + `break_into_lines` (incluido el algoritmo voraz, los anchos
  f32 acumulados/restando y las líneas justificadas) + `try_format_simple_text_line`,
  y cae al camino general ante cualquier caso no elegible. Test unitario compara
  árbol completo fast vs general en anchos y alineaciones distintos.
- Camino genérico IFC: estimación recursiva de tokens/texto para reservar una
  vez `tokens`, `text_pool` y `styles`; `VecDeque` del breaker dimensionado al
  número real de tokens en vez de 32; `push_child_box` asigna capacidad 1 en el
  primer hijo de cajas inline en lugar de la capacidad 4 de `Vec::push`, y
  `line_children` deja de sobre-reservar `tokens.len()/2+1`.
- **Evidencia A/B pareada (2 pasadas intercaladas contra `render-fallbackcache2`)**:
  - Corpus 100: **0/100 md5 distintos** en ambas pasadas; `layout` pareado
    −0,11 / −0,17 ms mediano (medio −0,73 / −0,89); total −1,40 / −1,76 ms
    mediano (medio −3,36 / −2,97); `images` también baja (el layout provisional
    se cronometra dentro de esa fase).
  - IANA: **md5 y píxeles idénticos**; `layout` 267,3 → **243,5 ms** (−23,20) y
    258,6 → **240,1 ms** (−18,52); total 795,6 → **760,4 ms** (−31,13) y
    774,4 → **755,0 ms** (−18,82 mediana / −17,80 medio).
  - tokio: **md5 y píxeles idénticos**; `layout` 3,3 → 3,1 / 3,2 ms.
- Tests: `cruor-layout --lib` **28/28** (nuevo test fast vs general),
  `cruor-render --lib` **196/196**.

### Ronda 65: construcción del árbol de cajas — identidad exacta de estilos, texto ASCII y controles

- `StyleCache` usa `ComputedStyle::allocation_id()` (puntero de la carga interna)
  para un atajo exacto de identidad antes de hashear/recorrer buckets, tanto en
  `intern` como en `anonymous_for`. La caché guarda un handle que mantiene viva
  la carga mientras dura la pasada, así que un puntero no puede reutilizarse
  para otro estilo. Por perfilado, `intern` hacía 16.502 comparaciones profundas
  de `ComputedStyle` (≈16 ms en IANA) para valores iguales con asignaciones
  internas distintas; el atajo las evita.
- `text_from_utf16` convierte nodos de texto todo-ASCII con una ruta directa
  (`Vec<u8>` → `String`) y conserva `from_utf16_lossy` para el resto.
- `replaced_size::intrinsic_size` solo parsea/minúscula el atributo `type` para
  `<input>` (antes asignaba un `String` por cada `<img>`/replaced).
- **Evidencia A/B pareada contra `render-head64`**:
  - Pasada 1: corpus 100 **0/100 md5 distintos**; `layout` 8,6 → **7,5 ms**
    (pareado −0,22 mediana / −0,91 medio); total −6,06 ms medio (mediana
    +1,93 por ruido). IANA **md5 y píxeles idénticos**: `layout` 237,6 →
    **214,0 ms** (pareado **−24,39 ms**); total 741,5 → **721,9 ms** (−19,14
    mediana / −11,89 medio). tokio **md5 y píxeles idénticos**: `layout`
    3,3 → **3,0 ms** (−0,26).
  - Pasada 2 (máquina con carga concurrente, absolutos inflados): pareado
    `layout` IANA **−28,11 ms**, corpus −0,16 ms, total corpus −0,50 ms;
    IANA/tokio md5 y píxeles idénticos.
- Tests: `cruor-css --lib` **258/258**, `cruor-layout --lib` **28/28**,
  `cruor-render --lib` **196/196**.

### Ronda 66: caché de celdas sin reallocaciones, `translate_box` sin heap y `cmap` crudo de fuentes

- `CellCache::probe_layout` conserva `key_scratch`/`ids_scratch` también en
  `Skip` y `Miss` (clona solo al guardar la clave única), evitando reallocaciones
  por fila al alternar celdas únicas y repetidas.
- `translate_box` recorre recursivamente hasta 16 niveles sin asignar `Vec`;
  solo las subtrees más profundas usan el walker iterativo (sin riesgo de pila).
- `FontDatabase` localiza la tabla `cmap` una vez por cara (clave
  `(data_ptr, face_index)` con el `Arc` retenido) y consulta directamente los
  subtables Unicode en el mismo orden que `Face::glyph_index`. El escaneo de
  fallback y la cadena evitan parsear caras candidatas ausentes; solo se
  construye la cara ganadora. Se conserva la comprobación exacta de
  `unicode-range` y del glifo.
- **Evidencia A/B pareada contra `render-treeopt`**:
  - Pasada 1: corpus 100 **0/100 md5 distintos**; `layout` 7,5 → **7,1 ms**
    (pareado −0,10 mediana / −0,52 medio); total −0,35 mediana / −0,52 medio.
    IANA **md5 y píxeles idénticos**: `layout` 216,8 → **203,2 ms**
    (pareado **−13,88 ms**); total 731,2 → **715,6 ms** (pareado −19,83
    mediana / −9,74 medio). tokio **md5 y píxeles idénticos**: `layout`
    3,1 → 3,1 ms (+0,03).
  - Pasada 2 (carga concurrente alta, absolutos inflados): corpus 0/100 md5;
    pareado `layout` IANA **−25,51 ms**, corpus −0,02 mediana; total corpus
    −0,23; IANA/tokio md5 y píxeles idénticos.
- Tests: `cruor-fonts --lib` **33/33**, `font_engine` **34/34**,
  `cruor-layout --lib` **28/28**, `cruor-render --lib` **196/196**.

### Ronda 67: parser HTML — fusión de atributos, mutaciones directas y caminos de tabla

- Tokenizer: `AttributeName` fusiona `=` + `BeforeAttributeValue` + valor
  entrecomillado en el mismo paso; tras el espacio de un nombre de atributo se
  consume el espacio restante y se enlaza directamente el siguiente atributo,
  `>`, `/` o `=` sin pasar por `AfterAttributeName`; `BeforeAttributeName`
  fusiona `>`/`/`. Se conservan posiciones de error y transiciones (gate
  html5lib exacto).
- `cruor-core`: `append_child`/`append_text` validan y enlazan usando slots
  resueltos una vez (en lugar de repetidos `try_node`/`node_mut`), manteniendo
  las mismas comprobaciones de ciclos, plantillas, doctype y root.
- `cruor-html` tree builder: `push_active_formatting_owned` evita clonar de
  nuevo nombre/atributos de `<a>`; `push_open_html_element`/índice caliente
  actualizan contadores sin releer el nodo; la redirección de `<template>` se
  omite si no hay plantilla abierta; caminos rápidos por nodo actual para
  `</td>/</th>`, `<tr>`, `</tr>` y `</tbody>/…`.
- **Evidencia A/B pareada contra `render-cmap`**:
  - Pasada 1: corpus 100 **0/100 md5 distintos**; `decode_parse` 5,9 → 6,1 ms
    (pareado −0,11 mediana / −0,45 medio); total −0,05 mediana / −1,69 medio.
    IANA **md5 y píxeles idénticos**: `decode_parse` 166,3 → **150,3 ms**
    (pareado **−16,18 ms**); total 696,3 → **687,0 ms** (pareado −5,74
    mediana / −9,70 medio). tokio **md5 y píxeles idénticos**: `decode_parse`
    4,2 → 4,2 ms (−0,24 pareado); total 76,3 → 75,4 ms (−1,17).
  - Pasada 2 (carga concurrente alta, absolutos distorsionados): corpus
    0/100 md5; `decode_parse` pareado −0,20 mediana / −2,45 medio; IANA
    `decode_parse` pareado −6,25 ms; IANA/tokio md5 y píxeles idénticos.
- Tests: `cruor-core --lib` **95/95**, `cruor-html --lib` **65/65**,
  `cruor-render --lib` **196/196**; conformance `closed_loop` tokenizer
  **2/2** (14 ficheros exactos + errores) y tree-construction **62 suites**
  exactas.

### Ronda 68: pipeline de estilos — eliminar recorridos DOM innecesarios y podar sharing/index

- `resources_cascade::resolve_transition_baseline`: el escaneo de estilos inline
  (`has_inline_timeline_hints`) se ejecutaba siempre bajo `feature = "js"` aunque
  no hubiera snapshot pre-script ni transición que resolver (≈9,9 ms de recorrido
  DOM en IANA sin scripting). Ahora solo corre cuando todas las comprobaciones
  baratas previas pasan y la colección no tiene reglas `transition*`.
- `has_inline_timeline_hints` y `stylesheet_signature` usan el visitante sin
  asignación `visit_nodes_in_document_order` en vez de materializar `Vec<NodeId>`
  con `Document::descendants(root)` (este último también reservaba un bitset de
  visitados por recorrido).
- CSS sharing: `state_mask` lee los cuatro atributos `data-cruor-*` en un único
  recorrido de atributos con rechazo rápido por primera letra; `Candidate` lleva
  el flag `shadowed` precomputado al indexar la regla, evitando releer
  `collection.rules[rule].shadow` en cada hit/registro/búsqueda cross-parent.
- Índice de selectores: `Buckets::collect_cached` omite la consulta/hash de la
  máscara Bloom de ancestros cuando ninguno de los candidatos recogidos para el
  elemento requiere claves de ancestro (la mayoría de celdas `td`/`tr`/enlaces
  solo recogen selectores de hoja).

Dos pasadas A/B pareadas intercaladas contra `render-base68`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: md5 distintos | — | **0/100** (2 pasadas) | — |
| Corpus total mediano | 124,8 / 111,0 ms | 119,5 / 112,1 ms | **−5,97 / −0,30 ms**; medio −1,25 / −0,11 |
| Corpus `styles` mediano | 9,1 / 9,1 ms | 8,4 / 8,0 ms | −0,45 / −0,58 ms (medio −1,25 / −1,32) |
| IANA `styles` | 137,4 / 137,2 ms | **111,1 / 110,9 ms** | **−26,51 / −26,21 ms** |
| IANA total | 685,5 / 686,9 ms | **667,5 / 665,1 ms** | **−26,53 / −25,97 ms** (medio −24,08 / −29,43) |
| tokio `styles` | 10,7 / 10,4 ms | 10,1 / 10,0 ms | −0,66 / −0,49 ms |
| tokio total | 75,3 / 74,7 ms | 74,7 / 73,5 ms | −1,37 / −1,13 ms |

IANA y tokio mantienen md5 y píxeles idénticos en ambas pasadas. Tests:
`cruor-css --lib` **258/258**, `cruor-render --lib` **196/196**; `check_arch.py`
OK y `check_parity_docs.py` OK.

### Ronda 69: PNG — filtro `Sub` determinista sin scoring adaptativo

El PNG costaba ~55–75 ms por página (medido como `total − suma de fases`):
`filter_row` puntuaba los cinco filtros PNG (`None/Sub/Up/Average/Paeth`) en
cada fila y aplicaba el ganador en una segunda pasada (≈22–25 ms solo de
filtrado en 1024×768). Ahora todas las filas usan el filtro `Sub` (`tipo 1`,
resta el byte una píxel a la izquierda), lineal y sin scoring; `encode_pixels`
deja de mantener el buffer de fila anterior y `PngRegionEncoder` solo
refiltra las filas cambiadas (el filtro `Sub` no depende de la fila previa).
Los bytes del PNG cambian, pero los píxeles decodificados son idénticos:
se verificó píxel a píxel (PIL, RGBA) en las 100 páginas del corpus, IANA,
tokio y los 11 goldens versionados antes de actualizarlos (10 de render +
`tests/fixtures/chrome/compact.png`).

Dos pasadas A/B pareadas intercaladas contra `render-base69`, comparando
píxeles decodificados en vez de md5 del PNG:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** (2 pasadas) | — |
| Corpus total mediano | 118,2 / 118,5 ms | **90,3 / 97,8 ms** | **−17,84 / −18,49 ms**; medio −18,28 / −16,76 |
| IANA total | 673,0 / 669,8 ms | **647,6 / 654,1 ms** | **−24,24 / −20,56 ms** (medio −16,74 / −27,36) |
| tokio total | 80,2 / 74,4 ms | **63,3 / 64,1 ms** | **−16,40 / −11,21 ms** (medio −21,84 / −12,20) |

IANA y tokio mantienen píxeles idénticos en ambas pasadas. Tests:
`cruor-raster --lib` **61/61**, `cruor-paint` `png_format` **12/12** y
`png_regions` **9/9**, `cruor-render --lib` **196/196**, `forms` **28/28**,
`import_media_tests` **13/13**, goldens de render (wiki/hn/dsd/rust/canvas/
webgl) y `shell_tests content` **8/8**; `check_arch.py` OK.

### Ronda 70: pipeline — un solo recorrido DOM para metadatos y medios

- Nuevo `pipeline/document_meta.rs`: un único visitante sin asignación
  (`visit_nodes_in_document_order`) recoge en orden de documento la primera
  `<base href>` (con las mismas advertencias/fallback que `find_base_url`), los
  `<meta http-equiv="Content-Security-Policy">` combinados con las cabeceras
  igual que `document_csp`, y los nodos `<video>`/`<audio>`. Sustituye las tres
  pasadas completas del DOM que hacía la etapa de scripting (IANA: ~20 ms de
  recorridos y `Vec<NodeId>` de `Document::descendants`).
- `media`: `load_media_nodes` consume los nodos ya recogidos; `media_nodes` usa
  el visitante sin asignación; `composite_media_elements` recibe `has_media`
  (nodos pre-script o scripts ejecutados) y evita por completo el recorrido
  cuando no hay medios, además de no recorrer dos veces cuando los hay.
- `final_stage`: la tabla de `alt_texts` de imágenes rotas usa el visitante sin
  asignación en vez de materializar `Document::descendants(root)`.

Dos pasadas A/B pareadas intercaladas contra `render-base70` comparando píxeles
decodificados (más una pasada dedicada de 20 pares en tokio y 10 en IANA):

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** | — |
| Corpus total mediano | 91,5 / 93,2 ms | 92,6 / 98,6 ms | **−0,76 / −0,34 ms** (medio −0,47 / +1,21, ruido de carga) |
| IANA total | 650,4 / 649,4 ms | **611,8 / 619,5 ms** | **−31,37 / −33,47 ms** (medio −38,33 / −32,47) |
| tokio total (pasada dedicada 20 pares) | 59,7 ms | 59,7 ms | **+0,04 ms** mediana / **−0,30 ms** medio |

IANA y tokio mantienen píxeles idénticos. Tests: `cruor-render --lib`
**196/196**, `csp_tests` **7/7**, `media_render_tests` **2/2**,
`media_preload_tests` **1/1**; `check_arch.py` OK.

### Ronda 71: recorridos DOM — visitante de una sola resolución por nodo

`visit_nodes_in_document_order` resolvía cada nodo dos veces en la arena
(`slot_of` para leer el siguiente hermano al apilar y otra vez al desapilar) y
mantenía la lista de pendientes con dos recorridos por nivel. Ahora desciende
al primer hijo empujando el siguiente hermano pendiente y lo recupera al
terminar el subárbol, con una sola resolución de arena por nodo visitado, el
mismo orden pre-order y el mismo límite por `doc.len()` ante cadenas cíclicas.
El visitante lo usan firma de hojas, colección de hojas, metadatos de
documento, `inline-svg`, `alt_texts`, medios, límites/fuentes de imágenes y
`backgrounds::collect`, que además deja de materializar `Document::descendants`.

Dos pasadas A/B pareadas intercaladas contra `render-r70`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** (2 pasadas) | — |
| Corpus total mediano | 94,4 / 93,1 ms | 98,4 / 97,1 ms | **−0,47 / +0,05 ms**; medio **−1,76 / −1,01** |
| IANA `styles` | 111,2 / 111,2 ms | **104,0 / 102,1 ms** | **−7,84 / −9,26 ms** |
| IANA `paint` | 69,7 / 67,8 ms | **64,8 / 66,4 ms** | **−5,72 / −2,97 ms** |
| IANA total | 614,6 / 619,0 ms | **593,3 / 592,4 ms** | **−23,90 / −25,15 ms** (medio −19,45 / −25,90) |
| tokio total | 63,5 / 62,7 ms | 63,6 / 61,6 ms | +1,69 (ruido) / −1,68 ms |

IANA y tokio mantienen píxeles idénticos. Tests: nuevo test unitario del
visitante frente a `Document::descendants`, `cruor-render --lib` (incluye el test
nuevo) y `backgrounds_tests`; `check_arch.py` OK.

### Ronda 72: paint — reservar display list y regiones según el árbol

`TreePaintFlags` (pre-paso que ya recorría el árbol de cajas) cuenta ahora las
cajas; `build_display_list_inner` usa ese recuento para dimensionar la
`DisplayList` (en vez de reservar siempre 20.480 items, incluso en páginas
diminutas) y `RegionCollector::reserve` para las regiones de hit-test. Evita
reallocaciones grandes en páginas con decenas de miles de items y reduce la
reserva fija en el corpus. Salida verificada píxel a píxel idéntica.

Pasada A/B dedicada intercalada de 12 pares en IANA contra `render-r71`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| IANA `paint` | 71,08 ms | **66,19 ms** | **−4,74 ms** mediana / **−4,85** medio |
| IANA `raster` | 18,36 ms | 20,51 ms | +2,11 ms (variación de pila/código) |
| IANA total | 599,69 ms | **596,05 ms** | **−4,68 ms** mediana / **−6,53** medio |

Dos pasadas completas intercaladas contra `render-r71`: corpus 100 **0/100**
píxeles distintos, `paint` pareado −0,03 / −0,06 ms y total −0,41 ms en la
pasada 2 (+0,36 mediana en la pasada 1 con ruido de carga); IANA y tokio
mantienen píxeles idénticos. Tests: `cruor-display --lib`, `cruor-paint --lib` y
`cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 73: CSS — revalidación de sharing sin trabajo redundante

El perfilado por subetapas del cascade mostró que, de los ~28k elementos de
IANA, 26 175 reutilizan estilo y que `SharingCache::lookup` gastaba tiempo en
tres frentes evitables:

- La revalidación (`revalidate`, `revalidate_cross_parent`) y la construcción
  perezosa de contexto (`build_context`) volvían a buscar regla/selector y a
  recorrer el árbol de selector con `depends_on_context()` para cada candidato,
  aunque el índice ya guarda `Candidate.context_dependent`; ahora se filtra por
  ese bit antes de resolver la regla y, en el bucle de contexto, se comprueba
  la equivalencia antes de buscar el selector.
- Cada acierto de sharing volvía a buscar el estilo fuente y su clave en
  `scratch.styles` y `scratch.style_keys`; `SharingEntry` conserva ahora el
  handle `ComputedStyle` y la clave, y el acierto los devuelve directamente.
- El camino caliente sin selectores de contexto muta la entrada en su sitio en
  vez de sacarla/moverla/reinsertarla en la tabla de slots.

Dos pasadas A/B pareadas intercaladas contra `render-r72paint` comparando
píxeles decodificados:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** (2 pasadas) | — |
| Corpus total mediano | 109,6 / 93,2 ms | 107,1 / 95,4 ms | +2,65 / −0,67 ms (medio −3,42 / −1,31, ruido) |
| Corpus `styles` | 13,0 / 11,3 ms | 11,4 / 10,5 ms | −0,02 / −0,09 ms |
| IANA `styles` | 101,8 / 103,5 ms | **97,7 / 98,7 ms** | **−4,05 / −4,73 ms** |
| IANA total | 587,4 / 581,1 ms | 580,7 / 585,2 ms | −3,87 mediana / −5,90 medio; +0,94 mediana / −2,42 medio (carga) |
| tokio total | 63,9 / 64,6 ms | 63,8 / 63,3 ms | +0,09 / −0,50 ms (medio −0,08 / −5,32) |

IANA y tokio mantienen píxeles idénticos en ambas pasadas. Tests:
`cruor-css --lib` **258/258**, `cruor-render --lib` **197/197**;
`check_arch.py` OK.

### Ronda 74: layout — índice por slot de estilos en la construcción del árbol

La construcción del árbol de cajas consultaba `styles.get(&child_id)` en el
`HashMap<NodeId, ComputedStyle>` (hasher SipHash por defecto) una vez por cada
hijo elemento; el perfilado lo situaba en ~10 ms en IANA. `StyleTable` indexa
el mapa una sola vez por pasada en un `Vec` por slot de arena (con el `NodeId`
completo para verificar generación y fallback exacto al mapa si el slot queda
fuera de rango), y el constructor secuencial, el paralelo y el aplanado de
`display: contents` hacen lookups O(1). Se elimina además un binding `selector`
sin uso en `build_context` de CSS (warning del compilador).

Dos pasadas A/B pareadas intercaladas contra `render-r75` comparando píxeles
decodificados:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** (2 pasadas) | — |
| Corpus `layout` | 8,0 / 7,6 ms | 7,7 / 8,1 ms | −0,04 / −0,01 ms mediana (medio −0,88 / +1,00) |
| Corpus total | 106,3 / 87,5 ms | 104,7 / 94,4 ms | −2,15 / +0,15 ms mediana (medio −6,44 / +2,83, carga) |
| IANA `layout` | 206,3 / 205,6 ms | **204,0 / 203,8 ms** | **−3,74 / −3,99 ms** |
| IANA total | 584,2 / 587,1 ms | 590,0 / 585,1 ms | +3,07 (pico de `decode_parse` en pasada 1) / −5,26 ms mediana; medio +59,96 / +2,63 |
| tokio total | 61,6 / 60,9 ms | 62,7 / 61,4 ms | +0,78 / +0,74 ms (ruido) |

IANA y tokio mantienen píxeles idénticos. Tests: `cruor-layout --lib`
**28/28**, `cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 75: CSS — hash de sujeto 64 bits, índice en un solo recorrido y reservas

- `subject_key` pasa de dos flujos de mezcla de 128 bits a un hash de 64 bits
  (el hash solo elige bucket; `can_share` sigue verificando igualdad exacta de
  namespace, nombre y atributos) y mezcla el discriminante de `Namespace` en
  vez de volver a hashear su URI en cada elemento y atributo.
- `Buckets::collect_cached` recorre los atributos una sola vez para buckets de
  `id`, `class` y `[attr]` (respetando el primer `id`/`class` con prefijo nulo
  y la comparación HTML case-insensitive), en vez de escanear tres veces; las
  extensiones múltiples mantienen el `sort_unstable` + `dedup` y una sola
  extensión conserva el orden de su bucket.
- `can_share` compara primero las listas de atributos y evita el segundo
  escaneo de `id`/modalidad cuando son idénticas (solo comprueba `dialog` si el
  nombre local coincide).
- El scratch del cascade reserva una vez `styles` (`doc.len()`) y `style_keys`
  (`doc.len()/2 + 16`) para no rehashear las ~28k inserciones.

Dos pasadas A/B pareadas intercaladas contra `render-r76` comparando píxeles
decodificados:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| Corpus 100: píxeles distintos | — | **0/100** (2 pasadas) | — |
| Corpus `styles` | 13,3 / 10,8 ms | 10,8 / 10,2 ms | **−0,27 / −0,26 ms** mediana (medio −0,80 / −0,58) |
| Corpus total | 107,7 / 94,7 ms | 101,4 / 96,2 ms | +0,95 / −0,55 ms mediana (medio +6,06 / +0,77, ruido) |
| IANA `styles` | 97,2 / 97,4 ms | **91,4 / 91,5 ms** | **−5,37 / −6,30 ms** |
| IANA total | 583,6 / 580,9 ms | 577,1 / 590,5 ms | −4,51 mediana / −4,47 medio; +7,15 mediana / +6,55 medio (pico aislado de `decode_parse` +8,10 ms) |
| tokio total | 66,7 / 63,9 ms | 66,1 / 62,8 ms | −3,19 / −0,74 ms mediana (medio −0,29 / −1,85) |

IANA y tokio mantienen píxeles idénticos. Tests: `cruor-css --lib`
**258/258**, `cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 76: parser HTML — dispatch por estado, inserción owned y menos lookups DOM

Perfilado fino de `drive_tokenizer` sobre IANA (temporizadores retirados tras
medir): start tags 50,1 ms, end tags 16,8 ms, `step` del tokenizer ~65 ms
(`fast` 28,1 + Data 33,1, que incluye el escaneo `fast_tag_open` lanzado desde
el brazo `<`), flush de texto 30,8 ms (insertar 21,0 + reconstruir
formatting 2,4).

- `Tokenizer::step` despacha una sola vez por `match self.state` al handler
  correcto (match exhaustivo sobre los 84 estados; el compilador garantiza la
  cobertura) en vez de probar hasta ocho `step_*`.
- `fast_before_attribute_name_run` delega el primer carácter ordinario al
  escaneo bulk de nombre de atributo (una copia reservada) en vez de un push
  de un carácter más crecimiento.
- Los brazos calientes de start-tag en `in body`/`in head`/tablas/dispatch
  (div/p y demás bloques, headings, li/dd/dt, table, plaintext, frameset,
  input —con `hidden` calculado antes del move—, void, applet/marquee/object,
  rb/rtc, form, button, textarea/xmp/iframe/noembed/noscript, select/
  optgroup/option, genérico, base/link/meta/title/script/style/template,
  html/head/body, caption/colgroup/tbody/col/frame y el `input` oculto de
  tabla) usan `insert_html_element_owned`: sin clonar nombre de tag ni
  nombres de atributo. `<a>` mantiene el camino anterior (el registro de
  formatting necesita los pares originales y clonar valores saldría más caro).
- `insert_node_at_adjusted_location` tiene fast path sin foster parenting ni
  template abierto ni contexto de fragmento (append directo al nodo actual), y
  `insert_element` reutiliza el índice hot de tag ya resuelto. El conteo de
  `<template>` abiertos se lee del slot denso 52 sin re-matching de string.
- El adoption agency clona nombre/atributos del elemento de formatting solo
  cuando existe bloque furthest (el camino común solo necesita id y nombre).
- `Document::append_child`/`append_text` reutilizan el slot del padre cuando
  no hay redirección a contenido de `<template>`.

Medición dedicada intercalada de 20 pares en IANA contra `render-r77`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| IANA `decode_parse` | 155,5 ms | **150,9 ms** | **−3,66 ms** mediana (medio +6,53 por picos de carga) |
| IANA total | 589,0 ms | 578,0 ms | −6,43 ms mediana (medio +7,51 por picos) |

Pasada completa intercalada contra `render-r77` comparando píxeles
decodificados: corpus **0/100** píxeles distintos, corpus `decode_parse`
pareado **−0,20 ms** mediana / −0,86 medio, total corpus −1,09 ms mediana;
IANA `decode_parse` **−6,49 ms** mediana en esa pasada; IANA y tokio píxeles
idénticos. Tests: `cruor-html` + `cruor-core` completos OK, `cruor-render --lib`
**197/197**; `check_arch.py` OK.

### Ronda 77: layout — menos locks de métricas y String de texto reutilizado

- `FontTextMeasurer` conserva dos entradas de métricas recientes (la última y
  la anterior): el camino de texto plano alterna estilo de hijo y de contenedor
  (strut) por celda, así que una sola entrada fallaba siempre y caía al
  `HashMap` de métricas en cada llamada.
- `format_line` cachea las métricas de `BoxStart` y las de decoración de
  fragmentos por style-id dentro de la línea (los fragmentos consecutivos de un
  mismo nodo de texto comparten estilo), evitando el lock del measurer por
  fragmento.
- El camino rápido de texto plano en una línea detecta si el texto ya está
  normalizado (espacios simples interiores, sin runs en los bordes) y mueve el
  `String` original al fragmento en vez de asignar y copiar otro; el resto
  reconstruye la cadena colapsada en un segundo paseo sin medir.
- Los tests de `text.rs` se mueven a `text/tests.rs` por el límite de 500
  líneas de `check_arch.py`.

Medición dedicada intercalada de 30 pares en IANA contra `render-r76p`:

| Medición | Antes | Ahora | Delta pareado |
|---|---:|---:|---:|
| IANA `layout` | 203,2 ms | 203,9 ms | +2,36 ms mediana / −0,23 medio (dentro del ruido) |
| IANA total | 577,6 ms | 576,9 ms | +0,72 mediana / −3,80 medio |

Pasada de corpus contra `render-r76p`: **0/100** píxeles distintos, corpus
`layout` pareado +0,03 ms mediana / +0,02 medio, IANA `layout` −1,04 ms
mediana en esa pasada; IANA y tokio píxeles idénticos. Es decir: sin cambios
medibles sobre el ruido de la máquina, pero con estrictamente menos trabajo
por construcción (menos locks del measurer y un `String` menos por celda
plana). Tests: `cruor-layout --lib` **28/28**, `cruor-render --lib`
**197/197**; `check_arch.py` OK.

### Ronda 81: fuentes — cachés de glifos en `RwLock` (lectura en el camino caliente)

`FontDatabase::measure_text` bloqueaba un `Mutex` exclusivo por palabra medida
incluso en el fast path de solo lectura. Las cuatro cachés calientes
(`glyph_cache`, `last_chain`, `fallback_glyph_cache`, `face_coverage`) pasan a
`RwLock`: el fast path toma lectura compartida (y si falta la entrada `.notdef`
—la única escritura que podía necesitar— delega al camino lento, que inserta
con write lock), los redondeles de inserción existentes toman escritura, y la
invalidación al cargar fuentes se mantiene. Salida byte-idéntica verificada.

Medición dedicada intercalada de 30 pares en IANA contra el binario anterior:
`layout` pareado **−1,04 ms** mediana / −2,77 medio, total −4,11 ms mediana.
Pasada de corpus: **0/100** píxeles distintos, corpus `layout` −0,03 ms
mediana / −0,29 medio; IANA y tokio píxeles idénticos. Tests: `cruor-fonts`
completo OK, `cruor-layout --lib` **28/28**, `cruor-render --lib` **197/197**;
`check_arch.py` OK.

### Ronda 82: layout — anchos intrínsecos aditivos (medir cada palabra una vez)

El cálculo intrínseco de texto medía el run completo para el max-content y
después cada palabra para el min-content: dos mediciones caras por nodo
(la del run completo además pobla la caché de avances con la clave larga).
`TextMeasurer::measure_is_additive()` (default `false`) declara los measurers
cuyo ancho es la suma secuencial de avances independientes por carácter —el
backend de fuentes real y su variante por worker (sumas sin kerning)— y la
rama de texto intrínseco los usa: mide cada palabra una vez, suma los avances
en orden de tokens (los espacios una sola vez por nodo) y deriva min/max con
la misma semántica. La puerta excluye `text-transform` y whitespace
preservado (`pre`/`pre-wrap`), que quedan en la medición exacta anterior;
measurers personalizados conservan su contrato sin cambios. El mínimo sale
de las mismas llamadas por palabra (bits idénticos); el máximo puede diferir
en ULPs de `f32` por la asociación de la suma, validados sin cambios de
píxeles en corpus/IANA/tokio. Nuevo test `additive_measurer_intrinsic_...`
que compara ambas vías (min exacto, max a <0,01 px).

Medición dedicada intercalada de 30 pares en IANA contra `render-r84`
(solo RwLock): `layout` pareado **−6,42 ms** mediana / **−9,73** medio,
total −6,93 mediana. Pasada de corpus contra `render-r84`: **0/100** píxeles
distintos, corpus `layout` −0,10 ms mediana / −0,25 medio, IANA `layout`
−6,36 ms mediana y total −14,47 ms en esa pasada; Tokio píxeles idénticos
(tiempos con ruido al alza en esa pasada). Tests: `cruor-layout --lib`
**29/29** (incluye el nuevo), `cruor-render --lib` **197/197**;
`check_arch.py` OK (helpers en `block/intrinsic/additive.rs`).

### Ronda 83: core — arena sin nodos tumba y `append_text` sin re-resoluciones

El flush de texto del parser (~21 ms en IANA) pagaba dos re-resoluciones de
slot por nodo de texto nuevo y una escritura de nodo tumba por slot fresco:

- `alloc_slot` empuja ahora el nodo real directamente cuando el slot es
  fresco (antes empujaba una tumba y la sobrescribía en el acto); la ruta de
  reutilización desde la free list no cambia.
- `append_text` reutiliza el slot del padre ya resuelto tras crear el nodo
  (los índices no se mueven al crecer la arena) y toma el slot del hijo de su
  `NodeId`, en vez de dos `slot_of` adicionales por nodo de texto.

Medición dedicada intercalada de 30 pares en IANA contra `render-r85`:
`decode_parse` pareado **−2,44 ms** mediana / **−3,25** medio. Pasada de
corpus contra `render-r85`: **0/100** píxeles distintos, corpus
`decode_parse` −0,04 ms mediana / −1,53 medio, IANA `decode_parse` −2,37 ms
mediana en esa pasada; IANA y tokio píxeles idénticos. Tests: `cruor-core` y
`cruor-html` completos OK, `cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 84: CLI — salida inmediata tras escribir (sin teardown de destructores)

El proceso pasaba ~64 ms en bajar el DOM, el árbol de layout, la display
list y las cachés de fuentes al terminar una página grande (fuera del total
interno cronometrado, dentro del wall-clock del CLI). El binario es de un
solo uso: tras escribir el PNG y vaciar stdout, `run()` sale con
`process::exit(0)` y deja que el sistema operativo recupere la memoria. Los
errores conservan el camino normal con destructores. La salida (bytes) no
cambia.

Medición dedicada de wall-clock intercalada (30 pares, subproceso completo)
contra `render-r85`: IANA **−63,62 ms** mediana pareada / **−67,69** medio
(656,4 → 590,4 ms); tokio −0,23 ms (su teardown es ~2 ms; el resto del gap
allí es arranque de proceso, ~8 ms medidos con `--help`). Pasada interna
contra `render-r85`: **0/100** píxeles distintos en corpus, IANA/tokio
idénticos, fases internas neutras como se esperaba. Tests:
`cruor-render --lib` **197/197** + binario 11/11; `check_arch.py` OK.

### Ronda 85: measurer — tabla abierta de avances (un probe por hit)

El caché de avances del measurer era un `HashMap<String, Vec<AdvanceEntry>>`:
cada hit pagaba hash de la palabra + probe + desreferencia del `String` de la
clave (dos misses de caché), y es el lookup más caliente de layout (intrínsecos
e IFC miden cada palabra). Se sustituye por una tabla abierta propia
(`text/advance.rs`): array de slots potencia de dos con probing lineal,
indexado por un hash u64 de (texto, familia, tamaño, peso, italic) con
avalancha splitmix; el hit verifica hash + campos + texto exactos antes de
servir el ancho, así que las colisiones no pueden aliasar. La cota de bytes
y la limpieza al desalojar familias se conservan (la tabla retiene capacidad
al limpiar). Semántica idéntica: mismos hits, mismos anchos bit a bit.

Medición dedicada intercalada de 30 pares en IANA contra el binario del HEAD
anterior: `layout` pareado **−2,55 ms** mediana / **−3,25** medio, total
−5,58 ms mediana. Pasada de corpus: **0/100** píxeles distintos, corpus
`layout` −0,10 ms mediana (páginas pequeñas miden poco), IANA `layout`
−2,69 ms mediana en esa pasada; tokio píxeles idénticos. Tests:
`cruor-layout --lib` **29/29**, `cruor-render --lib` **197/197**;
`check_arch.py` OK. De paso se retira un import sin uso en
`block/intrinsic.rs` arrastrado de la Ronda 82.

### Ronda 86: layout — spacing resuelto una vez por estilo en la medición por palabras

`shaped_width` resolvía `letter-spacing`/`word-spacing` (dos `calc::length`)
en cada palabra medida, aunque el estilo es el mismo para todo el run. Nueva
`shaped_width_with_spacing` (la antigua delega en ella): tokenización,
texto plano, wrap, división de palabras largas e intrínsecos aditivos
resuelven el spacing una vez por estilo/nodo y lo pasan a cada medida. Es un
hoist puro —mismos valores, mismas operaciones `f32`, salida bit-idéntica—
así que el riesgo es nulo por construcción; el ahorro esperado (~1 ms de
layout) queda dentro del ruido de la máquina: dedicada de 30 pares en IANA
`layout` −0,53 ms mediana / −1,68 medio; pasada de corpus **0/100** píxeles
distintos con layout plano (−0,04/+0,08) e IANA/tokio idénticos. Se conserva
por ser estrictamente menos trabajo por medida sin cambio semántico. Tests:
`cruor-layout --lib` **29/29**, `cruor-render --lib` **197/197**;
`check_arch.py` OK (`split_long_words` se mueve a
`inline/line_breaking/split_words.rs` por el límite de líneas).

### Ronda 87: tabla — probe de `CellCache` en dos fases (hash streaming primero)

El probe de cada celda no trivial construía la clave de firma completa
(bytes + ids), la hasheaba recorriéndola y, si era única, clonaba la clave
para guardarla en `seen` — pagando construcción+hash+clonación por cada
celda distinta antes de saber si repetiría. Ahora la fase 1 pliega la misma
información en un hash streaming (`hash_signature`/`hash_box`, espejo de
`encode_box`) sin construir bytes ni ids; solo si el hash ya existe en
`layouts` (posible hit) o en `seen` (posible miss) se construye la clave
exacta para comparar y remapear. `seen` pasa de claves completas a un
`HashSet` de hashes u64. La igualdad exacta sigue decidiendo: una
divergencia del hash solo costaría una plantilla perdida, nunca geometría.

Medición dedicada intercalada de 30 pares en IANA contra el binario del HEAD
anterior: `layout` pareado **−3,53 ms** mediana / −2,00 medio. Pasada de
corpus: **0/100** píxeles distintos, IANA `layout` −6,33 ms mediana en esa
pasada, corpus plano (páginas pequeñas apenas usan el caché); tokio
idéntico. El diff contra Chrome/Firefox no cambia (iana 14,49%/15,15% de
píxeles, tokio 16,92%/17,57%, example 1,33% en ambos — salida Cruor idéntica
a la captura previa). Tests: `cruor-layout --lib` **29/29**, `cruor-render
--lib` **197/197**; `check_arch.py` OK.

### Ronda 88: PNG — conteo de runs SWAR y filtro Sub sin zero-fill

La codificación PNG (fuera del temporizador `raster` pero dentro del total)
pagaba el conteo de runs byte a byte en `deflate_runs` y un `resize(0)`
previo a cada fila en `filter_row` (memset de ~3 MB que luego se
sobrescribía). Ahora el run se cuenta en chunks u64 comparados contra el
byte repetido (`trailing_zeros` sobre el xor) con el mismo tope de 258, y el
filtro Sub se escribe con `extend`+`map` sobre la capacidad ya reservada
(mantiene la vectorización del bucle indexado; la variante con `push` por
byte medía peor y se descartó en el proceso). La secuencia de matches y
literales es idéntica: goldens byte-idénticos sin actualizar, PNG de IANA
con el mismo md5, y salida de píxeles idéntica en corpus (0/100) e IANA/tokio.

Medición dedicada intercalada de 30 pares en IANA (el efecto vive solo en el
total): **−4,80 ms** mediana pareada en la primera muestra y **−3,69 ms** en
la segunda (medias −1,59/−6,32), con las fases internas planas como se
esperaba. Tests: `cruor-raster` completo OK (incluidos goldens byte a byte),
`cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 89: core/parser — `append_fresh_child` para inserciones del tree builder

Cada elemento creado pagaba en `append_child` la validación completa de un
handle arbitrario (slot del hijo, kind, raíz, escaneo de ciclo, detach) sobre
un nodo recién alocado que no puede violar ninguna. Nuevo
`Document::append_fresh_child(parent, child)`: conserva la redirección de
`<template>` y el chequeo de kind del padre (también en release) y omite solo
la validación del lado del hijo, con debug_asserts del contrato (slot vivo,
sin padre, sin hijos). El fast path de `insert_node_at_adjusted_location`
lo usa para toda inserción ordinaria; foster parenting, adoption agency y
template siguen por `append_child`/`insert_before`.

Medición dedicada intercalada de 30 pares en IANA: `decode_parse` pareado
**−1,50 ms** mediana / −2,32 medio; en la pasada de corpus, IANA
`decode_parse` −7,73 ms mediana y **0/100** píxeles distintos (corpus plano:
las páginas pequeñas insertan pocos elementos). IANA/tokio píxeles
idénticos; el diff contra Chrome/Firefox no cambia (iana 14,49%/15,15% de
píxeles, salida idéntica a la captura Cruor previa). Tests: `cruor-core` y
`cruor-html` completos OK, `cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 90: layout — fast-exit en `replaced_content_size` sin nada especificado

Para la forma replaced común (sin `width`/`height`/`min`/`max`/`calc` ni
`aspect-ratio`), la computación general reducía a la talla intrínseca tras
~15 resoluciones que devuelven `None`. Un fast-exit con exactamente esas
condiciones devuelve la talla intrínseca directamente (mismos clamps
finales `max(0)`), sin tocar el camino general. Es trabajo estrictamente
menor por construcción y salida idéntica verificada.

Medición dedicada intercalada de 30 pares en IANA: `layout` −0,16 ms
mediana / +1,60 medio (primera muestra, dentro del ruido); en la pasada de
corpus, IANA `layout` −2,23 ms mediana. Corpus **0/100** píxeles distintos,
IANA/tokio idénticos. Tests: `cruor-layout --lib` **29/29**,
`cruor-render --lib` **197/197**; `check_arch.py` OK.

### Ronda 91: raster — refresco LRU de la caché de máscaras con umbral

`MaskCache::get` movía la entrada al frente del `BTreeMap` LRU (`remove` +
`insert` + clonado de clave) en **cada** hit de glifo. Ahora la entrada guarda
el tick bajo el que está indexada (`lru_tick`) y solo se refresca cuando ha
quedado más de 256 ticks por detrás del global; `last_pass` (expiración por
inactividad) se actualiza en cada hit como antes. El orden LRU pasa a ser
aproximado dentro de esa ventana de ticks: solo afecta a la política de
expulsión (una máscara expulsada se re-rasteriza en su próximo uso), nunca a
los píxeles.

Medición pareada en IANA (30 pares, dos muestras): fase `raster` mediana
pareada −0,40 ms / media +0,25 ms en la segunda (la primera, por totales:
mediana −0,01 ms, media −1,52 ms) — dentro del ruido; el coste del `BTreeMap`
por hit estaba sobreestimado. Corpus **0/100** píxeles distintos, IANA/tokio
idénticos. Se conserva como trabajo estrictamente menor por hit (sin
`remove`/`insert`/clonado en el camino caliente), documentado como neutro.
Tests `cruor-raster --lib` (mask_cache) OK.

### Ronda 92: layout — imagen rota como replaced 16×16 y strut por modo de documento

Dos diferencias de layout frente a Chrome medidas con repros mínimos
capturados en ambos motores (bandas de tinta a ±1px):

1. **Imagen rota sin texto `alt`** visible: Chrome la deja como elemento
   replaced con intrínseco de 16×16 (su icono de imagen rota, de tamaño fijo);
   con `alt=""` exacto el intrínseco es 0×0; con `width`/`height` de atributo
   se pliega a ese tamaño con el ratio 1:1 del icono (`width="40"` → 40×40).
   CSS especificado sigue ganando vía el sizing replaced normal. Cruor la
   convertía en caja inline con un espacio-em como sustituto del icono
   (línea de strut, ~18px a 16px de fuente, ignorando atributos y CSS). Con
   texto `alt` visible se mantiene la caja inline con la etiqueta actual
   (verificado igual que Chrome).
2. **Altura de línea del strut según el modo**: en standards el strut y las
   extents de las cajas inline participantes siempre cuentan (una imagen de
   16px en contenedor de 16px hace una línea de ~20px: icono sobre la
   baseline, descenso del strut debajo); en quirks (`BackCompat`) una línea
   solo-replaced se dimensiona solo con los ítems (la misma imagen hace
   16px, y 10px en un contenedor de 40px). Una línea sin ningún participante
   (span vacío, fragmento final tras un `<br>`) vale 0 en ambos modos; una
   línea vacía terminada en salto forzado toma max(strut, extents de la caja
   propietaria) en standards y solo las extents de la caja en quirks. El
   breaker consume el token `<br>` al cortar, así que la terminación viaja
   ahora explícita (`Line::ends_with_forced_break` → `LineContext`), y el
   modo quirks baja por `PositioningContext` desde `doc.quirks_mode`.

Verificación: la batería de repros (imagen válida/rota, inline-block,
`<br>` en span, spans vacíos, `<pre>` con líneas vacías) reproduce las
bandas de Chrome al píxel en standards y quirks. Impacto medido contra las
capturas de Chrome 159: **tokio 16,92% → 13,28%** de píxeles distintos
(dy residual −16px → −4px: queda el redondeo de métricas verticales de
Blink, ~0,5px por línea de icono × 8 floats); iana 14,49% → 14,68%
(+0,19%: jitter de layout por el icono fijo frente al espacio-em variable,
con la brecha de fuente serif dominando); example idéntico (0,00%).
Corpus: 51/100 páginas cambian píxeles por diseño (iconos rotos en todas
partes); tiempos neutros (layout pareado +0,03 ms mediana). Tests:
`cruor-layout` completo y `cruor-render --lib` **197/197** OK;
`check_arch.py` OK (la primera pasada de `format_line` se extrajo a
`inline/format_line/extents.rs` y `finalize_layout_metadata` a
`metadata.rs` para cumplir el tope de 500 líneas). Limitación conocida:
el icono roto se pinta como placeholder genérico, no como el glifo exacto
de Chrome (área de 16×16).

### Ronda 93: fonts — Noto Sans empaquetado para `system-ui`

Chrome en Linux resuelve `system-ui` a Noto Sans (ya primero en
`SYSTEM_UI_FALLBACKS`), pero el bundle determinista no traía Noto y la
resolución caía a DejaVu Sans (+7% de avance en example.com). Se
empaquetan `NotoSans-Regular.ttf`/`-Bold.ttf` (SIL OFL 1.1, texto completo
en `assets/LICENSE-Noto.txt`) en `BUNDLED_FONTS` (movido a `db/bundled.rs`
para el tope de 500 líneas de `db.rs`). `sans-serif` no cambia: sigue
Arial→Liberation, como el Chrome de este host.

Medido contra las capturas de Chrome: example **1,33% → 1,05%**
de píxeles distintos (idéntico a `--system-fonts`, anchos de tinta
377/413px exactos; píxeles oscuros >16: 92,9% → 80,4%, dominado ahora por
el rasterizado sin hinting a 16px); iana/tokio sin cambio (0,00% adicional).
Corpus: solo 2/100 páginas cambian píxeles (`example.html`,
`zig_learn.html`, ambas con pilas `system-ui`). Coste: la fase `fonts`
sube ~+2,4 ms medianos en páginas pequeñas del corpus (parseo de dos caras
más al arrancar); total pareado neutro dentro del ruido. Tests:
`cruor-fonts`, `cruor-layout --lib`, `cruor-render --lib` (197/197) y los de
paridad visual HN/rust_launch OK; `check_arch.py` OK.

### Ronda 94: raster — claves fingerprint u128 en las cachés de texto

`TextCache::shape` construía dos `String` por llamada (texto y familia) y
hasheaba ambas con SipHash antes de sondear; en miss además clonaba la
lista de familias entera, y `face_index` hacía un `format!` por run. Las
dos cachés pasan a clave fingerprint u128 de doble stream sobre las
mismas entradas (con la misma confianza que las claves de contexto del
sharing CSS: igualdad de fingerprint = mismas entradas de shaping), y la
lista de familias se toma prestada in-place con `get_mut` (sin clon por
miss ni alloc de clave por llamada).

Medición pareada en IANA (30 pares, dos muestras): fase `raster` mediana
pareada **−0,33/−0,42 ms** y media −0,39/−0,52 ms en ambas (dirección
consistente); corpus raster −0,14/−0,30 ms. Corpus **0/100** píxeles
distintos, IANA/tokio idénticos. Es una ganancia pequeña pero repetida en
tres pasadas, más la eliminación de ~12k allocs por render. Tests
`cruor-raster --lib` OK; clippy limpio.

### Ronda 95: layout — texto inline (≤24B) en las slots de la caché de advances

Cada probe del measurer comparaba contra un `String` heap-allocated
dereferenciado desde su slot. Los textos de hasta 24 bytes (la inmensa
mayoría de palabras/filas) viven ahora inline en la propia slot
(`AdvanceText::Inline`), con fallback heap para textos largos; la
comparación sigue siendo exacta byte a byte y los anchos cacheados son
idénticos por construcción.

Medición pareada en IANA (30 pares, dos muestras): fase `layout` mediana
pareada **−1,80/−0,91 ms** y media −7,90/−2,77 ms (dirección consistente;
la magnitud exacta queda dentro del ruido del host). Corpus **0/100**
píxeles distintos, IANA/tokio idénticos. Tests `cruor-layout --lib` OK
(incluye test de frontera 24/25 bytes); clippy limpio.

### Ronda 96: layout — hints de ancho de palabras de la fase intrínseca para celdas planas

En tablas legacy, la fase de anchos de columna ya medía palabra a palabra
cada celda de texto plano, y la fase de filas repetía exactamente las
mismas sondas (vía la caché de advances ya caliente). Ahora
`plain_cell_intrinsic` (mismas puertas que el path aditivo genérico y que
`try_plain_text_child`: celda simple de un nodo de texto estático no
flotante, ASCII sin `-`, sin colapso de espacios pendiente, dirección
LTR/bidi normal, measurer aditivo) calcula el `(min, max)` genérico de
forma bit-idéntica — mismos edges desde `dimensions` ya resueltos y misma
agrupación de sumas — y devuelve además un `PlainHint`
`(text_len, width, untrimmed_width)` con el acumulado recortado en el
orden exacto de `try_plain`. Los hints viajan en paralelo a las celdas
por orden de recorrido y `try_plain` los consume saltándose las sondas
(el testigo `text_len` + las puertas existentes protegen cualquier
desalineación); cualquier duda → `None` y el path genérico intacto.

Medición pareada en IANA (30 pares, dos muestras): fase `layout` mediana
pareada **−0,36/−0,31 ms** (medias −0,69/+0,16; la pasada de corpus marca
−4,37 ms en una sola muestra por página). El análisis estático esperaba
4–7 ms, pero la fase A ya calienta la caché de advances, así que las
sondas de la fase B eran hits baratos: la ganancia real es ~0,3–1 ms,
consistente en mediana. Corpus **0/100** píxeles distintos (los anchos
reutilizados son bit-idénticos en las 100 páginas), IANA/tokio idénticos.
Se conserva como trabajo estrictamente menor con salida idéntica
verificada. Tests `cruor-layout` completo y `cruor-render --lib` 197/197
OK; `check_arch.py` OK (captions extraídas a `legacy/captions.rs`).

### Ronda 97: layout — hit de CellCache en una sola caminata con fingerprint u128

Desglose medido de la tabla principal de IANA (instrumentación temporal,
ya retirada): fase A (intrínsecos) ~26 ms; fase B (filas) ~92 ms de los
cuales skip de primera vista/col0 47,7 ms (1619 celdas × 29µs, el IFC
general completo), hits 28,7 ms (3178 × 9µs), plain 12,8 ms. El hit
pagaba tres caminatas (hash, encode de clave exacta, clone+remap) más la
traducción. Ahora una sola caminata hace fingerprint u128 de doble
stream sobre los mismos campos que serializaba `encode_box` (misma
confianza que las claves de contexto CSS: igualdad = mismas entradas) y
recolecta los ids en preorder; en hit, clone+remap+translate se fusionan
en una caminata. Desaparecen `build_signature`/`encode_box` y la clave en
bytes.

Medición pareada en IANA (30 pares, dos muestras): fase `layout` mediana
pareada **−2,71/−3,33 ms** y media −3,40/−6,17 ms. Corpus **0/100**
píxeles distintos, IANA/tokio idénticos. Tests `cruor-layout` completo OK.
Siguiente palanca en la misma tabla, ya medida: el bucket skip/col0
(47,7 ms) — un fast path estrecho para celdas anidadas de una línea
replicando `tokenize`+`format_line` en el subconjunto (riesgo alto: el
intento genérico R62 rompió 386px por el pivote de espacios finales).

### Ronda 98: layout — el merge de fragmentos ya no compara el ComputedStyle entero

`push_text_fragment` comprobaba `last_style == style` (igualdad profunda
de todo el `ComputedStyle`) cuando los `Arc` diferían. Los estilos de
fragmentos vienen del caché de estilos del tree builder, así que estilos
computados iguales ya comparten allocation (`shares_allocation_with`):
el fallback profundo casi nunca fusionaba y costaba el walk completo por
comprobación. Se elimina; el merge queda solo por identidad de `Arc`.

Medición pareada en IANA (30 pares, dos muestras): fase `layout` mediana
pareada **−1,06/−0,52 ms** (medias −2,09/+0,25). Corpus **0/100** píxeles
distintos, IANA/tokio idénticos (los fragmentos que ya no se fusionan se
pintan en las mismas posiciones). Tests `cruor-layout` completo OK.

Contexto medido para la siguiente palanca (sin cambio de código): el
bucket skip/col0 de la fase B (1619 celdas, 47,7 ms) se reparte por
etapas del IFC general en ~0,8µs de entrada, ~4µs de collect (tokenize),
~2,7µs de break y ~11µs de format por llamada (extents ~0,65µs/línea,
assembly ~2,7µs/línea en 4000 llamadas). Un builder directo para ese
subconjunto ahorraría como mucho ~15µs/celda (~24 ms) pero debe replicar
`finalize_line` (recorte de espacios finales) y el pivote `BoxStart`
exactos — el intento genérico R62 rompió 386px por ahí; solo merece la
pena con puertas muy estrechas y los gates de píxeles actuales.

### Ronda 100: core/html — reserva anticipada del arena de nodos al parsear

Desglose medido de `decode_parse` (~145 ms en IANA): data-run 5,9 ms,
`tok.step` (tokenizer) ~53 ms, proceso del tree builder ~80 ms (start
tags ~41,5 ms, flushes de texto batched ~19–25 ms, end tags ~13 ms).
Dentro del start-tag, `build_attributes_owned` ≈14,8 ms y
`create_element` ≈9,9 ms (25k llamadas). El arena crecía por duplicación
(`nodes`/`generations`/`occupied`) copiando ~2× el tamaño final en cada
nivel. `Document::reserve_nodes` pre-dimensiona las tres vecs desde la
longitud de entrada (≈1 nodo/12 bytes, clampado a `max_nodes`) en los
dos entry points de parseo. Solo capacidad: asignación de slots e ids
idénticos por construcción.

Medición pareada en IANA (30 pares, tres muestras): `decode_parse`
mediana pareada **−5,59 / +1,33 / −6,25 ms** (la intermedia coincide con
un pico de carga del host; medias −5,67/+1,82/−7,75). Corpus 0/100
píxeles distintos, IANA/tokio idénticos. Tests `cruor-core` (95) y
`cruor-html --lib` OK.

### Ronda 101: html — valores de atributo en UTF-16 directo desde el tokenizer

Cada atributo pagaba dos asignaciones y una copia: el tokenizer
acumulaba el valor en un `String` y el tree builder lo re-codificaba a
`Vec<u16>` (la forma nativa del DOM) en `build_attributes_owned`
(~14,8 ms en 25k llamadas medidas). Ahora `PendingTag.current_attr_value`
es `Vec<u16>` desde el inicio (runs ASCII vía `append_ascii_run_u16`,
char-refs vía `push_cp_to_utf16`, `FFFD` como unidad), `Token::StartTag/
EndTag.attributes` lleva `Vec<(String, Vec<u16>)>` y el builder mueve
los valores sin re-codificar. El truncado anti-DoS tiene gemelo UTF-16
con longitud en bytes UTF-8 y corte seguro ante parejas surrogadas; la
coerción XML decodifica→coerciona→re-codifica solo en documentos XML.
Semántica idéntica: mismas unidades, mismo orden, mismos límites.

Medición pareada en IANA (30 pares, dos muestras): `decode_parse`
mediana pareada **−5,24/−6,08 ms** (medias −7,31/−6,15). Corpus **0/100**
píxeles distintos, IANA/tokio idénticos. Tests `cruor-html` completos y
`cruor-core` OK; clippy limpio en ambos crates.

### Ronda 102: html — reserva inicial del vector de atributos en start tags

Desglose medido del tokenizer `step` (~53 ms): `BeforeAttributeName`
26,5 ms (16.760 llamadas, incluye el run fusionado de nombre y el
`finish_attribute` anterior) y `Data` 25,2 ms (50.980 llamadas ≈ tags,
con la apertura fusionada). El vector de atributos de cada start tag
crecía 1→2→4 con reallocaciones por tag; `PendingTag::new_start` ahora
lo reserva con capacidad 4 (los tags típicos llevan 1–4 atributos). Solo
capacidad: el contenido y el orden no cambian.

Medición pareada en IANA (30 pares, dos muestras): `decode_parse`
mediana pareada **−0,87/−1,97 ms** (medias −2,06/−3,75). Corpus **0/100**
píxeles distintos, IANA/tokio idénticos. Es una ganancia pequeña pero
repetida en ambas muestras, a costa de una asignación para los tags sin
atributos. Tests `cruor-html` completos OK.

### Ronda 103: raster — rasterización fraccional real de glifos (fin del resampling lineal)

Las variantes subpixel (buckets de cuarto de pixel) se derivaban
resampleando linealmente las columnas de la máscara entera, lo que
difumina los stems de 1px sobre dos píxeles. Ahora cada bucket se
rasteriza con el outline desplazado en fracción real
(`Font::rasterize_glyph_frac`, vía `Glyph::with_scale_and_position` de
ab_glyph), alineado a la rejilla del bucket 0 (una columna extra cuando
el desplazamiento cruza el borde de píxel; `left`/`top` intactos), con el
resampling clásico como fallback si la cara no rasteriza. El bucket 0 no
cambia (misma ruta de código con fracción 0).

Medido contra las capturas de Chrome 159: example **1,05% → 0,88%**
(píxeles oscuros >16: 80,4% → 63,2%), tokio 13,28% → **12,48%** (oscuros
>16: 60,2%), iana 14,68% → **13,93%**. Coste: la fase `raster` de IANA
sube ~+2,9ms medianos (hasta 4 rasterizaciones por glifo/tamaño frente a
1 + resamples; la caché de máscaras de proceso las amortiza entre
frames). Corpus: las 100 páginas cambian píxeles por diseño (todo el
texto con orígenes fraccionarios). Tests `cruor-fonts`, `cruor-raster
--lib`, `cruor-render --lib` (197/197) y paridad visual HN OK sin tocar
goldens. Sigue sin hinting: el techo restante es el snap de stems de
Skia, inalcanzable sin un rasterizador con hinting (ab_glyph no lo
provee).

### Ronda 104: css/display — `font_family` como `Arc<str>` (clones sin asignación)

`ComputedStyle.font_family` y los campos homónimos de `DisplayItem`
pasaron de `String` a `Arc<str>`: clonar un estilo o un item de texto ya
no copia la cadena (cada run de paint clonaba la familia con asignación
+ copia). Igualdad y hash por contenido (la unidad es `str`), herencia y
cascada intactas. De paso se regeneró `tests/fixtures/phase4/basic.rgba`,
desactualizado desde la R103 (2,38% de píxeles difieren, máximo 88: solo
texto fraccionario).

Medición pareada en IANA (30 pares, dos muestras): fase `paint` mediana
pareada **−0,54/−1,43 ms**; `styles`/`layout` dentro del ruido.
Corpus **0/100** píxeles distintos, IANA/tokio idénticos. Tests de
css/layout/paint/display/raster/render en verde.

### Ronda 105: core/css — nombres de elemento internados (`NameId`)

`ElementData.local_name` pasó de `String` a `NameId(u32)`: índice al pool
de nombres del propio `Document` (`names` + `name_ids` con hasher FNV-1a,
en `document/name_pool.rs`). Cada nombre distinto se asigna una sola vez
por documento; el clonado/copia de elementos y la igualdad pasan a ser
por entero, y `tag_name()` se movió a `Document` (resuelve el pool).
Rutas calientes con comparación/hash por id: `subject_key` y
`ancestor_key` del sharing de estilos, `same_element_type` (fast-path por
id con fallback case-insensitive para nodos crudos) y la tabla de
hermanos, que ya no asigna el nombre plegado por hijo. Los nombres de
atributo quedan como `String` (alcance acotado). `import_shallow`
remapea el id al pool destino al clonar entre documentos.

La sonda de interning al crear elementos costó al principio
`decode_parse` +2,4/+2,0 ms (mediana pareada, dos muestras de 30 pares);
una caché MRU de 8 ids recientes en el pool (la creación repite un
conjunto pequeño de etiquetas) lo eliminó: **−0,17/−2,23 ms**. `styles`
mejoró de forma consistente: **−1,82/−3,23 ms** de mediana pareada.
`layout` dentro del ruido (+2,02/+0,82 ms) y `total` −4,55/−10,00 ms de
mediana (medias +0,93/−7,03). Corpus **0/100** píxeles distintos e
IANA/tokio byte-idénticos; difs contra las capturas Chrome existentes
sin cambios (tokio 12,48%, iana 13,93%, example 0,88%), como corresponde
a una salida píxel-idéntica. Suites core/html/css/layout/paint/display/
raster/render/js/browser/webview en verde; `check_arch` sin violaciones
tras extraer `name_pool.rs` y `selector/chunk2/sibling_table.rs`.

### Ronda 106: fonts — Y-autohint ópt-in de stems horizontales (`CRUOR_AUTOHINT_Y`)

Primer incremento del rasterizador con hinting, en Rust seguro (sin FFI):
`crates/fonts/src/autohint.rs` detecta aristas casi-horizontales del contorno
en espacio de píxel, las empareja en stems y deforma todos los puntos con un
mapa monótono lineal a trozos para llevar cada borde de stem a filas enteras
(conservando la altura redondeada del stem). La rasterización replica
exactamente la de `OutlinedGlyph::draw` con `ab_glyph_rasterizer` (ya en el
árbol como dependencia transitiva de `ab_glyph`; ahora directa en
`cruor-fonts`). Opt-in: sin la variable, la ruta es la original y los goldens
quedan byte-idénticos.

Validación vs capturas Chrome (1024×768, sin red/scripts):

| Página | off | on (autohint) |
|---|---:|---:|
| example | 0,877% (oscuro 0,634) | **0,859% (0,614)** |
| iana | 13,935% (10,365) | **13,729% (10,175)** |
| tokio | 12,476% (11,529) | **12,386% (11,507)** |

Mejora consistente pero pequeña (~0,1–0,2 pp). Coste medido en IANA
(10 pares): fase `raster` **+0,89 ms** de mediana. Decisión: se mantiene
**opt-in**, no por defecto: la ganancia no compensa ~1 ms de raster ni el
cambio masivo de goldens que exigiría activarlo. Tests de `cruor-fonts`
(35, dos nuevos: snapping de un stem fraccional y no-op con stem alineado)
y `cruor-render` (197) en verde; clippy limpio; `check_arch` OK.

Extensión probada y descartada: incluir también los extremos horizontales
de curvas Quad/Cubic como aristas de stem. Medidos los diffs vs Chrome en
tokio/iana/example, son idénticos al dígito a la R106 (12,386/13,729/
0,859%): no cambia ningún píxel, así que se revirtió.

### Ronda 107: fonts — blue zones (x-height/cap-height) en el Y-autohint opt-in

Sobre la R106: las filas de x-height y cap-height del font (OS/2 vía
`ttf_parser`, en unidades de fuente) se añaden al mapa de deformación como
restricciones prioritarias, redondeadas a fila entera, de modo que todas
las letras alinean esas líneas igual (el mismo papel que las blue zones del
autohint ligero de FreeType). Los stems se insertan después solo si
mantienen la monotonía del mapa.

Diffs vs Chrome (1024×768, sin red/scripts; oscuro >16 entre paréntesis):

| Página | R106 (stems) | R107 (+ blue zones) |
|---|---:|---:|
| example | 0,8593% (0,6137) | **0,8563% (0,6120)** |
| iana | 13,7295% (10,1746) | **13,6241% (10,0666)** |
| tokio | 12,3859% (11,5067) | 12,3922% (11,5233) |

Mejora neta (2 de 3 páginas; tokio +0,006 pp, ~50 píxeles, dentro del
ruido de cuantización). Se mantiene **opt-in**: con la variable desactivada
la salida es byte-idéntica a la R106 (md5 verificado), goldens intactos.
Las métricas OS/2 se parsean por glifo solo cuando la variable está activa
(si se promoviera habría que cachearlas). `cruor-fonts` 35 tests en verde,
clippy limpio, `check_arch` OK.

Corrección posterior (R108): un test de integración a nivel de glifo
(`round_letter_mask_changes_when_hinted`: la máscara de la «o» debe cambiar
con el hint) reveló que las blue zones no se aplicaban a letras sin stems
rectos: los early-returns de «sin aristas» y «sin constraints» ocurrían
antes de insertarlas. Corregido el orden y añadida una variante de test
`rasterize_glyph_frac_with_hint` (solo tests) con el hint inyectable.
Nuevos diffs vs Chrome: example **0,8416%** (oscuro 0,5984), iana
**13,5466%** (9,9743), tokio 12,4163% (11,5663; +0,03 pp frente a la R106,
el único que empeora). Neto mejor que R106 y que R107. Desactivada la
variable, la salida sigue byte-idéntica (md5), goldens intactos;
`cruor-fonts` 36 tests en verde, clippy limpio, `check_arch` OK.

R109: blue zones completas y métricas cacheadas. Se añaden baseline y
descendente a las filas alineadas (antes solo x-height y cap-height) y las
métricas OS/2 se parsean una sola vez por font (`Arc<OnceLock>` compartido
entre clones) en vez de por glifo. Nuevos diffs vs Chrome: example 0,8582%
(0,6016), iana **13,4369%** (9,9227), tokio 12,4363% (11,5721). Suma neta
mejor que R108 (26,73 vs 26,80) pero example y tokio empeoran ligeramente
y iana mejora 0,11 pp; se mantiene por la regla de mejora neta,
documentando el reparto desigual. Desactivada la variable, la salida
sigue byte-idéntica (md5), goldens intactos.

R111 probado y descartado: stem fitting ponderado (los pares de stem se
insertan por peso = longitud de arista mínima y error de redondeo, en vez
de en orden vertical). Diffs vs Chrome: example 0,8556% (0,5993), iana
13,4366% (9,9219), tokio 12,4424% (11,5793); suma neta 26,735 frente a
26,731 de la R109: sin mejora neta, revertido.

### Ronda 112: core y consumidores — nombres de atributo internados (`NameId`)

`Attribute.local_name` pasa de `String` a `NameId` contra el `NamePool`
del documento (el mismo de la R105 para elementos). `ElementData` recibe
`&Document` en sus lookups de atributo y las mutaciones se hacen con
`Document::{get,set,remove}_attribute` (evitan el doble préstamo de
`node_mut` + pool). Migrados core, html, css, layout, paint, display, js,
render, webview, browser, rune y los harness. `import_shallow` remapea
elemento y atributos al pool destino.

Validación en la rama `attr-nameid-migration`: `cargo check --workspace
--all-targets` **0 errores**; `cargo test --workspace --lib` sin fallos (18
crates en verde); corpus **0/100** píxeles distintos e IANA/tokio
byte-idénticos; dos muestras pareadas de IANA contra la R109:
`decode_parse` −3,54/−2,65 ms de mediana, `styles` −1,44/+0,84 ms (neto
neutro), `layout`/`paint` dentro del ruido. Los difs contra las capturas
Chrome no cambian (salida píxel-idéntica).

### Ronda 113: fonts — X-stem snapping en el hinting opt-in

Contrapartida horizontal del snapping Y: en `autohint/x.rs` (submódulo para
respetar el tope de líneas) se emparejan aristas verticales de segmentos
rectos y se deforma la coordenada x con el mismo mapa monótono, de modo que
el ancho de los stems verticales pasa a píxeles enteros. Se aplica junto al
Y bajo la misma variable `CRUOR_AUTOHINT_Y`.

Diffs vs Chrome (1024×768; oscuro >16 entre paréntesis):

| Página | R109 (solo Y) | R113 (Y + X) |
|---|---:|---:|
| example | 0,8582% (0,6016) | 0,8807% (0,6997) |
| iana | 13,4369% (9,9227) | **12,9623% (9,5170)** |
| tokio | 12,4363% (11,5721) | 12,3816% (11,8197) |

Suma neta 26,22 vs 26,73: mejora clara, concentrada en iana (−0,47 pp);
example empeora (+0,02 pp) y en tokio mejora el total pero empeora el
oscuro, documentado. Desactivada la variable, la salida es byte-idéntica
(md5 verificado), goldens intactos. `cruor-fonts` 36 tests en verde.

R114 probado y descartado: emparejamiento de stems por winding number
(intervalos donde la dirección acumulada deja cero y vuelve) en lugar del
vecino más cercano. Diffs vs Chrome: example 0,8845% (0,7038), iana
12,9913% (9,5572), tokio 12,5050% (11,9174); suma neta 26,38 frente a
26,22 de la R113: peor en las tres páginas, revertido.

R115 probado y descartado: overshoot de blue zones con extremos de curva
como testigos (las formas redondas se ajustan a su propia fila entera en
vez de heredar el desplazamiento de la fila plana). Diffs vs Chrome
idénticos al dígito a la R113 (example 0,8807%, iana 12,9623%, tokio
12,3816%): no cambia ningún píxel, revertido. Junto a la R114, confirma
que el modelo de warp monótono sobre stems ya está en su punto fijo para
estas tres páginas: más fidelidad exige un autohint distinto (bytecode
TrueType o fitting con métricas de fuente), no más constraints.

### Fidelidad frente a otros navegadores (medido, sin cambio de código)

Capturas a 1024×768 de Cruor, Chrome 159 y Firefox 153 ESR sobre iana/tokio/
example (sin red útil: los subrecursos externos fallan en ambos motores), y
tiempos in-page de Chrome vía CDP (excluyen el arranque del proceso):

| Página | Cruor vs Chrome | Cruor vs Firefox | Chrome loadEnd | Chrome first-paint | Cruor interno |
|---|---:|---:|---:|---:|---:|
| iana | 14,49% difieren | 15,15% | 4 730 ms | 936 ms | ~575 ms |
| tokio | 16,92% | 17,57% | 625 ms | — | ~62 ms |
| example | 1,33% | 1,35% | 237 ms | — | ~36 ms |

Experimentos que acotan la causa: `--system-fonts` en Cruor no cambia iana/
tokio (0,00% vs bundled) y mejora example (1,33% → 1,05% vs Chrome); Chrome
con `--disable-javascript` es idéntico pixel a pixel a Chrome con JS en las
tres páginas. El perfil por bandas y la búsqueda de desplazamiento (±4 px)
descartan un offset sistemático: el resto es rasterización/shaping de texto
y regiones temáticas, la brecha de fidelidad real a cerrar.

Refinamiento posterior (blur y máscara de texto): difuminar ambas capturas
con box blur 3×3/5×5 no reduce el diff (el % con error >16 incluso sube al
extenderse la diferencia a píxeles vecinos; la media apenas baja, p. ej.
tokio 20,46 → 18,76), así que no es AA en bordes de glifo. Enmascarando por
píxeles oscuros de texto, el 98,7% (iana) y 98,6% (tokio) de ellos difieren
>16/255: prácticamente todo el texto se rasteriza distinto (cobertura y
posiciones de glifo), la brecha dominante.

Corrección posterior (diagnóstico por bandas y probes mínimos, Ronda 92):
la banda del h1 de iana mide 265px de tinta en Chrome y 266px en Cruor
(Liberation Serif Bold en ambos, verificado con un probe UA mínimo) — la
cifra de 300px era una medición errónea de otra banda. La diferencia real
en iana es vertical: el h1 está 69px más abajo en Cruor porque con
`--no-scripting` Cruor renderiza el banner del `<noscript>` de la página y
Chrome headless no lo renderiza ni con `--disable-javascript` (captura
idéntica, 0,00%); con scripting activado en Cruor (scripts externos
bloqueados por `--no-network`) el diff baja a 13,04%. La causa dominante
del 98% de píxeles oscuros distintos en tokio era el desplazamiento dy
de −16px por las líneas de imagen rota (Ronda 92: dy residual −4px) y en
example la cara DejaVu vs Noto de `system-ui` (bundled sin Noto;
`--system-fonts` lo clava: anchos de tinta 377/413px exactos); en iana
domina el desplazamiento por el banner y el layout de la tabla con
miles de iconos. El residual tras alinear (MAD ~7, IoU 0,945 en tokio) es
el rasterizado sin hinting y el resampling subpixel por columnas enteras,
con suelo comparable al de Firefox-vs-Chrome (19,1% de píxeles oscuros).

### Experimentos estructurales descartados (medidos y revertidos)

- **Memo por documento del hash de nombres de atributo** (en
  `subject_key`/`ancestor_key`/`attribute_hash_bit`): medido antes de
  implementarlo con contadores temporales del perfilador de cascada sobre
  IANA: el hashing de nombres de atributo en sharing suma **2,10 ms**
  (cota superior: el timer de `ancestor_key` envuelve el bucle completo de
  atributos) sobre un sharing total de 35,5 ms. Una memo indexada por la
  propia cadena del nombre paga el mismo hashing para buscar la entrada
  más sonda y comparación, así que no puede recuperar más que una
  fracción de esos 2 ms — por debajo del ruido del host (±2–6 ms) y muy
  lejos del objetivo. Descartado sin implementar; solo un `NameId` real
  (rediseño de la API de `Attribute`) eliminaría el hashing.
- **SSO en `Attribute`/`ElementData` (SmallString ≤22B)**: se introdujo
  `cruor_core::SmallString` (inline ≤22B, heap en caso contrario) para
  `local_name` de elemento/atributo y los buffers de nombre del tokenizer
  (`PendingTag.name`/`current_attr_name`, `Token.name`), con
  comparaciones por bytes sin validación en los sitios calientes
  (`subject_key`, `context_key`, matching de selectores,
  `hot_html_tag_index` sobre bytes). Resultado medido: **regresión** de
  `decode_parse` +28/+34 ms medianas pareadas en dos muestras de 30
  pares (y +5ms en styles), pese a eliminar ~56k asignaciones de nombres
  por página. El desglose por etapas no cambió (step ~51ms, process
  ~73–80ms en ambos árboles): el sobrecoste está en el uso generalizado
  de `Deref<str>` (validación UTF-8 por coerción en sitios calientes
  dispersos) y en llamadas cross-crate no inlinadas de los métodos del
  tipo nuevo, que superan el ahorro de asignaciones en este host.
  Revertido por completo tras la medición; el diseño queda descartado
  salvo que se cambie la representación sin pasar por `&str` (p. ej.
  ids internados de nombre en el arena, cambio mucho mayor).
- **Rasterización fraccional vertical (Y)**: se extendió la R103 al eje Y
  (buckets de cuarto de pixel también en vertical, con filas extra al
  cruzar el borde). Resultado mixto medido contra Chrome: tokio/iana
  prácticamente neutros (12,48%→12,41% y 13,93%→13,90%) pero example
  empeora (0,88%→0,90% global; píxeles oscuros >16 del 63,2% al 70,2%):
  con hinting slight, Chrome snapea la Y a la rejilla entera, así que la
  Y fraccional se aleja de Chrome en texto pequeño. Revertido a la R103
  (X fraccional + Y entera) tras la medición.
- **Helper intrínseco especializado para celdas inline-chain (fase A)**:
  desglose medido del walk genérico (~15ms): texto ~5ms, edges ~1,4ms,
  replaced ~1,2ms, resto en el overhead del brazo InlineNode
  (contributing-range, dispatch, acumulación). Se implementó un helper
  que replica la agregación genérica para la forma
  `cell > span > (span > img, texto)` delegando las hojas en
  `measure_subtree`: correcto (corpus **0/100**, IANA idéntico) pero sin
  ganancia demostrable en dos muestras pareadas de 30 pares (`layout`
  +1,16/+0,69 ms medianas): el walk genérico ya ejecuta las hojas por la
  misma ruta y el overhead de dispatch ahorrado queda bajo el ruido del
  host. Revertido tras la medición.
- **Fast path de una línea para celdas col0 (builder directo)**: se
  implementó un builder estrecho que reutiliza `collect_inline_tokens`,
  `finalize_line`, `compute_line_extents` y `push_text_fragment` reales y
  sustituye break+assembly de `format_line` en el subconjunto gated
  (tokens balanceados, sin floats/breaks, cajas baseline sin bordes,
  ancho en una línea), con declinación a tokens intactos. Geometría
  correcta: IANA/tokio idénticos y corpus **0/100**. Pero las tres
  muestras pareadas de 30 pares difieren en `layout` en
  **+0,80/+1,53/+0,41 ms** medianas (sin ganancia): el coste del bucket
  skip (47,7 ms) vive en collect/tokenize (~4µs), el despacho de
  `layout_box_contents` y el propio assembly con `push_text_fragment`,
  que el builder también paga, más el impuesto de puertas en las celdas
  que declinan. Revertido tras la medición, sin tocar el path general.
  Desglose por etapas medido después (timers temporales retirados):
  por IFC de celda general ≈ entrada 0,8µs, collect 4,0µs, break
  2,7µs, format ~11µs por IFC (≈2,7 líneas de media; extents ~0,65µs/
  línea y assembly ~2,7µs/línea en 4000 llamadas a `format_line`), y el
  resto hasta los 29µs/celda del bucket skip está en el probe de la
  CellCache, el despacho de `layout_box_contents` y el cierre. No queda
  ningún hunk individual >2ms en collect: son ~3 tokenize con
  `metrics_styled` hit + anchos hit por la caché de advances, un
  `layout_atomic_inline` de la imagen rota y walks de estimación.
- **Adler-32 SWAR en el encoder PNG**: micro-benchmark en el mismo binario
  (3,15 MB, 300 iteraciones × 3): la implementación actual por iteradores
  desenrollados tarda 2,78 ms; las variantes con carga `u64` y extracción
  por shifts, 4,11 ms (8 bytes/iter) y 4,69 ms (32 bytes/iter). LLVM ya
  genera buen código desde la forma por iteradores; el SWAR manual es más
  lento en este host. Descartado sin cambio.
- **Memoización de candidatos CSS por fingerprint del sujeto**: se medía la
  lista pre-prune de `collect_cached` por fingerprint dual-stream (namespace,
  tag, atributos en orden con presencia de prefijo) y se podaba por elemento
  tras el hit. Píxeles idénticos en IANA, pero `styles` empeoró **+3,57/+4,54 ms**
  medianas pareadas en dos muestras de 30 pares: el fingerprint hashea todos
  los valores de atributos (hrefs/srcs largos que el collect nunca lee) y ese
  pase extra cuesta más que el walk de buckets ahorrado en los hits (el coste
  «index» trazado estaba inflado por la instrumentación). Una variante
  «lean» (solo id/class/valores de nombre) quedaría dentro del ruido con
  riesgo semántico de orden. Revertido.


- **Slot table de máscaras de ancestros en CSS**: regresión consistente de
  `styles` en IANA (+4,5/+4,7 ms mediana en dos muestras emparejadas; corpus
  neutro). Revertido.
- **Fast path IFC de una línea para inline anidado** (celdas típicas de tabla):
  con `--no-network` los iconos SVG del snapshot no decodifican (intrínseco
  300×150 por defecto), el contenido desborda la celda y el camino general
  envuelve a dos líneas; solo 210/1942 IFCs eran elegibles y el prescan
  costaba más de lo que ahorraba (layout pareado +8/+9 ms). Primera versión
  además rompía píxeles (386 px) por no replicar el pivote `BoxStart` de
  `trim_trailing_collapsible_spaces`; corregido el pivote los píxeles quedaron
  idénticos pero la regresión de tiempo se mantuvo. Revertido.
- **`append_ascii_run` con `extend` directo para valores (sin lowercase)**:
  mediana pareada de `decode_parse` exactamente 0,00 ms en 30 pares (el
  staging por buffer de 64 B + `push_str` ya era óptimo); píxeles idénticos.
  Revertido por no ganar.
- **Caché de extents por allocation en `tokenize_text`**: sin ganancia
  demostrable (layout pareado +1,29/+2,14 ms mediana en dos muestras
  dedicadas/de corpus; píxeles idénticos): el probe al `HashMap` por nodo
  iguala al lock+compare del measurer que ahorraba. Revertido.
- **Reservas de buffers del tokenizer** (`PendingTag` con capacidades
  iniciales para nombre/atributos y eliminación de stores muertos de
  `current_cp` en los runs de datos): regresión consistente de
  `decode_parse` en IANA (+5,6/+5,1 ms mediana pareada en dos muestras
  dedicadas de 30 pares; píxeles idénticos) — las reservas asignan en cada
  atributo/tag más de lo que ahorran en realocaciones de crecimiento.
  Revertido.
- **`format_line` fusionado a una pasada** (subconjunto baseline/sin anclas):
  píxeles idénticos en corpus (0/100) e IANA/tokio en ambas pasadas, pero el
  layout medido quedó dentro del ruido con signo mixto (IANA +0,73/+0,38 ms
  mediana pareada en dos muestras; corpus −0,18 mediana / −0,45 medio): el
  escaneo de elegibilidad y la duplicación de la lógica de placement
  cancelaban el ahorro de la segunda pasada. Revertido por no ganar de forma
  demostrable.
- **Filas de tabla legacy en paralelo** (modo Performance, patrón
  provisional+traducción de los hijos de bloque): píxeles idénticos en
  secuencial y en paralelo, pero el layout empeoró +35 ms medianos pareados
  en modo performance. Se reintentó sobre la Ronda 81 (`RwLock`) y con un
  espejo thread-local de la caché de glifos (sin locks en el fast path):
  seguía en +39 ms —en este host (Celeron N3060, 2 núcleos) todo el
  paralelismo pierde, incluido el resolver CSS paralelo preexistente
  (~2× peor que el secuencial). El espejo thread-local por sí solo fue
  neutro en secuencial (+0,58 ms mediana) y también se revirtió.
  Revertido en ambos casos.

### Próximos pasos estructurales (plan, pendiente de decisión)

Las rondas acotadas restantes están agotadas con datos. Quedan dos rediseños
con mecanismo demostrado para mover las métricas, ambos de varios días:

1. **Rasterizador con hinting propio (fidelidad).** Evidencia de dónde
   está el residual: con el binario actual (R105) y las capturas Chrome
   existentes a 1024×768, el mejor desplazamiento global por página solo
   explica una parte pequeña de la diferencia: tokio (0,−4) 12,48%→9,90%
   (oscuro >16: 11,53%→8,04%), iana (0,2) 13,93%→13,92%, example (0,0)
   0,88%→0,88%. Es decir, el grueso no es offset de métricas sino la
   rasterización de glifos (ab_glyph no hace hinting; FreeType de Chrome sí).
   Primer incremento acotado: snapping vertical de stems horizontales
   (autohint Y) en `rasterize_glyph_frac` como variante opt-in, validado con
   diffs vs Chrome en tokio/iana/example y goldens regenerados solo si mejora.
   Sin FFI ni `unsafe` (veto §2): intérprete/autohint en Rust seguro.
2. **Nombres de atributo internados (`NameId`) con pool del documento
   alcanzable desde `ElementData` (velocidad).** Es la única vía que elimina
   el hashing de nombres de atributo (la memo por cadena fue medida y
   descartada: techo de 2,10 ms). Requiere rediseñar la API de
   `Attribute`/`ElementData` (~318 sitios de construcción): pool `Arc` en el
   elemento o métodos que reciban el documento. Primer incremento: pool
   inmutable compartido + `Attribute.local_name: NameId` en un crate piloto
   con las comparaciones por id, validado con dos muestras pareadas en IANA
   y corpus 0/100. Esperable unos pocos ms de `styles` (la R105 de elementos
   dio −2/−3 ms), lejos de 100× por sí solo.

Ninguno de los dos se puede completar en una ronda; requieren decisión de
prioridad del dueño del proyecto.

## Límites

- Las cifras live dependen de red/CDN; las de snapshots son deterministas.
- Sigue lejos del objetivo 100×: IANA usa ~0,77–0,79 s en `styles` (matching
  44 ms, **sharing 292 ms**) y ~1,0 s de layout final frío; el corpus queda en
  ~1,6–1,8×. Tokio ya baja a ~3,2–3,4 s. Las siguientes palancas son el layout
  frío de IANA, el intérprete JS (script load/probe en tokio) y `decode_parse`.
  La comparación con Chrome/Firefox es de pared y no controla perfiles ni caché.
- `cargo test -p cruor-render --lib` pasa completo (incluido
  `huge_console_messages_are_bounded_in_entries_and_warnings`), verificado
  junto al gate §6.
