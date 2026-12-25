# Lanes de desarrollo (`blood/lanes/`)

Cada subdirectorio es un port aislado de un subsistema (`css-port`, `html-port`,
`layout-port`, `paint-port`, `fonts-port`, ...), desarrollado en paralelo y
destinado a integrarse en `blood/src/` cuando esté verde. **No forman parte del
build del motor**: `blood/package.blood` compila `blood/src/*.blood` y solo
excluye explícitamente `incubator/*/*.blood`; las lanes se copian a mano,
archivo a archivo.

> Hallazgo #36 (`docs/blood-port/AUDIT-2026-12-24.md`): copiar una lane entera
> con `cp lanes/<lane>/*.blood src/` produce definiciones duplicadas y
> colisiones de basename. Esta regla documenta la exclusión exacta.

## 1. Los 21 ficheros duplicados de `cruor_core`

`lanes/css-port/` y `lanes/html-port/` vendorizan **los mismos 21 ficheros byte a
byte**, todos con `namespace cruor_core`. Los 21 son además **byte-identicos** a
`sources/core_<name>.blood` ya integrados en `blood/src/`:

| `css-port/` = `html-port/` | Equivalente en `blood/src/` | SHA-256 (prefijo) |
|---|---|---|
| `arena.blood` | `core_arena.blood` | `e3fc7462877f` |
| `attribute.blood` | `core_attribute.blood` | `0f6bae9b1a43` |
| `clone.blood` | `core_clone.blood` | `5cb7292fc360` |
| `document.blood` | `core_document.blood` | `2856238da05c` |
| `dom_error.blood` | `core_dom_error.blood` | `e196fd181c00` |
| `element.blood` | `core_element.blood` | `648d0a53ce82` |
| `geometry.blood` | `core_geometry.blood` | `46f916fb9c92` |
| `iter.blood` | `core_iter.blood` | `91c538d7efe7` |
| `mutation.blood` | `core_mutation.blood` | `ebfd34dc44f5` |
| `namespace.blood` | `core_namespace.blood` | `7539fc22ff81` |
| `node.blood` | `core_node.blood` | `d09c33130f8b` |
| `node_id.blood` | `core_node_id.blood` | `39de2c3631b7` |
| `query_clone.blood` | `core_query_clone.blood` | `312f6f81bc34` |
| `query_lookup.blood` | `core_query_lookup.blood` | `78cc729c2f36` |
| `query_mutation.blood` | `core_query_mutation.blood` | `d90bd7f6a3ce` |
| `query_text.blood` | `core_query_text.blood` | `1f03f251f491` |
| `shadow.blood` | `core_shadow.blood` | `fb7ee153c9e9` |
| `terminal_text.blood` | `core_terminal_text.blood` | `4267bce53858` |
| `text_units.blood` | `core_text_units.blood` | `526b2f74d903` |
| `traversal.blood` | `core_traversal.blood` | `a5475bfe1396` |
| `validation.blood` | `core_validation.blood` | `f7a182fb6e7c` |

Para comprobarlo sin compilar:

```bash
python3 - <<'PY'
import hashlib
from pathlib import Path
names = ["arena", "attribute", "clone", "document", "dom_error", "element",
         "geometry", "iter", "mutation", "namespace", "node", "node_id",
         "query_clone", "query_lookup", "query_mutation", "query_text",
         "shadow", "terminal_text", "text_units", "traversal", "validation"]
h = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
assert all(h(Path(f"blood/lanes/{lane}/{n}.blood"))
           == h(Path(f"blood/src/core_{n}.blood"))
           for lane in ("css-port", "html-port") for n in names)
PY
```

## 2. Colisiones de basename

Los nombres de fichero **no son identificadores únicos** en `blood/src/`: el
compilador toma todos los `*.blood` del directorio y las colisiones de símbolo
(sean del mismo `namespace` o de `namespace` distintos con el mismo nombre de
fichero) rompen el build.

| Basename | Origen en lanes | `blood/src/` | Nota |
|---|---|---|---|
| `media.blood` | `css-port` (`namespace cruor_css`) | `media.blood` (idéntico a `css-port`) | No copiar: ya está integrado. |
| `tokenizer.blood` | `css-port` (`cruor_css`), `html-port` y `js-core7` (`cruor_html`) | `tokenizer.blood` (idéntico a `html-port`) | Tres contenidos distintos con el mismo nombre: el de CSS y el de HTML no son intercambiables. |
| `layout.blood` | `layout-port` (`cruor_layout`), `js-core7` (`cruor`) y ~22 lanes históricas | `layout.blood` (otro contenido) | `blood/src/layout.blood` ya existe; integrar solo módulos nuevos con nombre propio (`layout_flex.blood`, `float_flow.blood`, ...). |
| `transform.blood` | `css-port` (`cruor_css`), `svg-port` (`cruor_svg`) | `transform.blood` (`cruor`, otro contenido) | Tres implementaciones distintas; no sobrescribir. |

En total hay **304 basenames repetidos entre lanes**; los cuatro anteriores son
los que bloquean la integración de W4 (`H5`).

## 3. Regla exacta de exclusión para integrar una lane en `blood/src/`

1. **Nunca** copiar una lane completa (`cp lanes/<lane>/*.blood src/`).
2. **Excluir siempre** los 21 ficheros de la tabla §1 desde `css-port/` y
   `html-port/` (y cualquier otro `namespace cruor_core` duplicado de
   `core_*.blood`). `blood/src/` ya posee la versión canónica.
3. **Excluir cualquier basename que ya exista en `blood/src/`**, salvo que se
   haya verificado byte-identidad (`sha256sum`) con el fichero destino. En caso
   de colisión semántica (`media.blood`, `tokenizer.blood`, `layout.blood`,
   `transform.blood`), integrable **solo** bajo un nombre nuevo y descriptivo
   en `blood/src/` (p. ej. `css_tokenizer.blood`) o fusionado explícitamente en
   el fichero existente; **jamás sobrescribir a ciegas**.
4. Integrar únicamente los módulos nuevos de la lane con su `namespace` y
   fichero de tests correspondientes (p. ej. `layout-port/floats.blood` →
   `src/float_flow.blood` + `src/float_tests.blood`), y verificar con
   `blood/tools/check_sizes.sh blood/src` (tope 500 líneas) antes de compilar.
5. Las cachés `lanes/*/.blood/` son generadas por el compilador y están en
   `.gitignore`: **no** se integran ni se versionan (podadas en #38).
