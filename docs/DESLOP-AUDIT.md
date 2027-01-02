# Auditoría arquitectónica (histórico `deslop-please`)

> **Retirado en el árbol 100 % Blood.** `deslop-please` analiza índices SCIP de
> `rust-analyzer` y no soporta Blood (sale con `no Rust, TypeScript, Go, Python,
> Swift, Java, Kotlin or C++ workspace found`). Por ello `.deslop-please.allow` y
> `docs/architecture-baseline.json` se retiraron junto con el árbol Rust.
>
> **Gobernanza activa en Blood:** `tools/check_arch.py` (usando
> [`architecture-deps.toml`](architecture-deps.toml) y
> [`architecture-baseline.toml`](architecture-baseline.toml)),
> `blood/tools/check_sizes.sh` (tope de 500 líneas por archivo `.blood`) y
> `tools/check_no_compile_gates.py`. Los principios de abajo (módulos profundos,
> interfaces estrechas, cero ciclos nuevos) siguen vigentes.

## Cómo ejecutarlo

```bash
# Instalación sin compilar: binario precompilado
cargo binstall deslop-please
# (cargo install deslop-please compila; evítalo si el disco está justo)

# Requiere el componente rust-analyzer del toolchain pinnado:
rustup component add rust-analyzer --toolchain "$(cat rust-toolchain.toml | ...)"

# Auditoría: la primera pasada indexa el workspace (puede tardar minutos).
deslop-please --allow .deslop-please.allow
```

La salida es `0` si no hay hallazgos nuevos y `1` si los hay. Otras
configuraciones (`--target`, `--all-features`, `--no-default-features`) tienen
índices separados: audita cada configuración que importe. En entornos con poca
memoria usa `CARGO_BUILD_JOBS=1 RAYON_NUM_THREADS=1` para evitar que
`rust-analyzer scip` sea abortado por OOM.

## Baseline de deuda (2026-11-25)

El primer escaneo completo sobre `origin/main` produjo **219 hallazgos**:

| Regla | Hallazgos |
|---|---:|
| `field-leak` | 119 |
| `module-cycle` | 53 |
| `tangle` | 17 |
| `shallow-module` | 15 |
| `wide-directory` | 15 |
| `long-file` | 0 |

`.deslop-please.allow` congela esa deuda. **No significa que esté resuelta**:
cada entrada es trabajo pendiente. Un hallazgo nuevo no incluido en el archivo
falla el gate; una entrada que deja de aparecer se reporta como *now fixed*.

## Política de corrección

- `field-leak`: un campo que otro módulo escribe, presta o indexa debe pasar a
  ser responsabilidad del tipo. Añadir un getter no arregla el problema.
- `shallow-module`: contraer la interfaz pública del módulo; esconder
  funciones detrás de forwarders uno a uno tampoco.
- `module-cycle` / `tangle`: decidir la capa de abstracción correcta y mover
  la responsabilidad, no romper el ciclo con un `use` distinto.
- `wide-directory`: se reparte en
  submódulos sólo cuando no violen el límite de 500 líneas por archivo.

Ninguna corrección debe alterar goldens PNG sin decisión explícita con md5
antiguo y nuevo, ni tocar `docs/archive/`.
Los cambios que crucen capas requieren PR de arquitectura y actualización
del DAG (`AGENTS.md` §3).
