# Release process

> **Estado (2026-12-24): pre-alpha Blood, sin release reproducible ni canal
> verificado.** El motor es 100 % Blood (el árbol Rust está retirado). La sección «Histórico (etapa Rust)» al final conserva el
> proceso anterior **solo como referencia**: no ejecutes sus comandos `cargo`
> ni publiques sus cifras como estado vigente. Antes de publicar, consulta
> [`README.md`](../README.md) (**Landlock enforced en el renderer headless**,
> `--ui` sin sandbox, #33),
> [`docs/blood-port/H5-PARITY.md`](blood-port/H5-PARITY.md) y
> [`docs/blood-port/H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md).

## Versioning

- Cruor sigue **Semantic Versioning** en el rango `0.x.y` pre-1.0:
  - `0.x.0`: cambios incompatibles o hitos mayores.
  - `0.x.y` (`y > 0`): correcciones y mejoras compatibles.
- La versión canónica vive en `version` dentro de `blood/package.blood`.

## Release checklist (Blood)

1. **Preparar el árbol**
   - Verificar los gates vigentes en serie (una compilación a la vez):

     ```bash
     cd blood
     tools/blood1 check
     tools/blood1 test
     tools/blood1 build -o out
     tools/check_sizes.sh ../blood/src
     python3 ../tools/check_docs_links.py
     ```

   - Comprobar que las cifras publicadas en `README.md`, `docs/blood-port/H5-PARITY.md`
     y `docs/blood-port/H6-CACHE-COOKIES-FRAMES.md` corresponden a mediciones reales
     (**93.57 fixtures / 83.32 sitios reales**; H5 **CERRADO CON RE-ESCOPO** ≥ 93 / ≥ 83,
     H6 **CERRADO**; no anuncies la barra original ≥ 97 / ≥ 85 como alcanzada).
   - Actualizar [`CHANGELOG.md`](../CHANGELOG.md) con la sección `## [x.y.z] - YYYY-MM-DD`.
2. **Bump de versión**
   - Actualizar `version` en `blood/package.blood` y commitear con mensaje
     convencional, p. ej. `chore(release): prepare v0.x.y`.
3. **Etiquetar y publicar**
   - `git tag -a v0.x.y -m "Cruor v0.x.y"` y `git push origin main && git push origin v0.x.y`.
   - `.github/workflows/release.yml` construye `cd blood && tools/blood1 build -o out`
     y publica `cruor-<tag>-x86_64-unknown-linux-gnu.tar.gz` junto con su
     `.sha256`, consumidos por `aur.yml` y `flatpak.yml` (hallazgo #4c cerrado).
     Ambos solo se ejecutan desde `release.yml`, tras `check`, `test` y `build`;
     para reintentar, relanza el job fallido de esa ejecución.
4. **Post-release**
   - Verificar el artefacto y su `*.sha256` antes de anunciar el tag.

## Limitaciones conocidas que deben declararse en toda publicación

- **Sandbox**: Landlock está **enforced** en el renderer headless (#33), pero el
  shell `--ui` de un solo proceso y macOS/Windows siguen sin sandbox.
- **Caché HTTP y cookies**: persisten en disco en `.cruor-data` y están conectadas
  a `--ui` ([`H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md)).
- `<script>` inline, timers y `DOMContentLoaded` se ejecutan en la navegación;
  la brecha tipográfica residual frente a Chrome está medida en
  [`H5-PARITY.md`](blood-port/H5-PARITY.md) y [`AUDIT-2026-12-24.md`](blood-port/AUDIT-2026-12-24.md).

## Histórico (etapa Rust, retirada)

Antes del cutover a Blood, `docs/RELEASE.md` describía un proceso basado en
`[workspace.package].version`, `cargo check --workspace --locked`,
`cargo test --workspace --locked`, artefactos `x86_64-unknown-linux-gnu` /
`aarch64-apple-darwin` / `x86_64-pc-windows-msvc` y SBOM `cargo-cyclonedx`.
Aquel árbol Rust (y sus workflows de release, verificación y firma `cosign`) está
retirado del repositorio; esos comandos y artefactos **no son vigentes**.

## Notas

- Las APIs y los formatos en disco pre-1.0 pueden cambiar entre versiones minor;
  consulta [`CHANGELOG.md`](../CHANGELOG.md).
- Las correcciones de seguridad siguen el proceso de
  [`SECURITY.md`](../SECURITY.md) (aviso privado, no issue público).
