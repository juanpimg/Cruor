# Plan: `blood/src` en carpetas por capa

Estado: **diseñado, sin ejecutar**. `blood/src` es plano (747 archivos en `phase4/structure`).

## Decisión: carpetas, no paquetes

Ensayo con Blood 0.0.23 en un proyecto mínimo (`src/main.blood`,
`src/core/one.blood`, `src/css/deep/two.blood` y su test, todos `namespace app`):

| Prueba | Resultado |
|---|---|
| `blood check` / `blood test` con subcarpetas anidadas | verde, mismo namespace |
| Llamar a una función no `pub` de otro directorio | verde |
| Dos archivos con el mismo nombre en carpetas distintas | verde |
| `unloaded: ["src/css/*.blood"]` | también excluye `src/css/deep/` |

Por tanto no hacen falta paquetes ni cambios de código. Los paquetes (frontera de
capacidades del plan W12) son otro trabajo: exigen romper dependencias cruzadas y
marcar `pub`, y se pueden hacer después, carpeta a carpeta.

El ensayo es mínimo: el árbol real movido **no se ha compilado**.

## Mapa

[`structure-map.tsv`](structure-map.tsv) lista archivo → carpeta. Se genera desde
`[files]` de [`architecture-deps.toml`](architecture-deps.toml):

```bash
python3 tools/migrate_src_layout.py > docs/structure-map.tsv
```

- Carpetas: `core html css fonts layout paint raster net js isolation browser ui agent`,
  más `image` y `svg`, que son capas propias del DAG.
- `display` y `render` van a `paint`; `sandbox` y `worker` a `isolation`;
  `webview` a `browser`.
- Por nombre: `agent_*`, `capture*`, `extract*`, `driver_bidi*` a `agent`; `ui*`,
  `shell_*`, `omnibox*` a `ui`; `font_loader` a `fonts`.
- `x_tests.blood` acompaña a `x.blood`; el resto de tests, por prefijo.
- Las carpetas **no** son el DAG: las capas siguen declaradas en el manifiesto.
- Los nombres de archivo siguen siendo únicos: el manifiesto se indexa por nombre.

## Ejecución, un único paso

1. Unir todas las ramas que editan `blood/src`. No mover con ramas abiertas.
2. Clasificar en `[files]` los archivos nuevos y correr `python3 tools/check_arch.py`.
3. Árbol limpio y `python3 tools/migrate_src_layout.py --apply`. Si hay archivos sin
   carpeta, aborta antes de mover. Solo hace `git mv` y reescribe rutas
   `blood/src/<archivo>` en los `.md` vigentes y en `architecture-baseline.toml`.
4. Gates, `tools/blood1 check` y `test`, y comparar el número de tests con el de antes.
5. Un commit solo con el movimiento; regenerar después el mapa no es necesario.
6. Las ramas que queden fuera se rebasan: git sigue los renombrados.

`tools/check_arch.py` y `blood/tools/check_sizes.sh` ya recorren subcarpetas.
