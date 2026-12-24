# Release process

> **Estado (2026-12-24): pre-alpha Blood, sin release reproducible ni canal
> verificado.** El motor es 100 % Blood (el árbol Rust está retirado en
> `crates/_retired/`). La sección «Histórico (etapa Rust)» al final conserva el
> proceso anterior **solo como referencia**: no ejecutes sus comandos `cargo`
> ni publiques sus cifras como estado vigente. Antes de publicar, consulta
> [`README.md`](../README.md) (**sin sandbox del renderer**, #33),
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
     (H5 y H6 están **abiertos**; no los anuncies como cerrados).
   - Actualizar [`CHANGELOG.md`](../CHANGELOG.md) con la sección `## [x.y.z] - YYYY-MM-DD`.
2. **Bump de versión**
   - Actualizar `version` en `blood/package.blood` y commitear con mensaje
     convencional, p. ej. `chore(release): prepare v0.x.y`.
3. **Etiquetar y publicar**
   - `git tag -a v0.x.y -m "Cruor v0.x.y"` y `git push origin main && git push origin v0.x.y`.
   - **Pendiente:** el workflow de release que construya el binario Blood y el
     tarball consumido por `aur.yml`, `flatpak.yml` y `packaging/` aún no está
     verificado (hallazgo #4c del plan de remediación).
4. **Post-release**
   - Verificar el artefacto, sus `*.sha256` y la firma antes de anunciar el tag.

## Limitaciones conocidas que deben declararse en toda publicación

- **Sin sandbox del renderer** (#33): `src/sandbox_launch.blood` devuelve `Unsupported`.
- **Caché HTTP y cookies solo en memoria**, no conectadas a `--ui`
  ([`H6-CACHE-COOKIES-FRAMES.md`](blood-port/H6-CACHE-COOKIES-FRAMES.md)).
- **Scripts no ejecutados** en la navegación y paridad incompleta frente a Chrome
  ([`H5-PARITY.md`](blood-port/H5-PARITY.md), [`AUDIT-2026-12-24.md`](blood-port/AUDIT-2026-12-24.md)).

## Histórico (etapa Rust, retirada)

Antes del cutover a Blood, `docs/RELEASE.md` describía un proceso basado en
`[workspace.package].version`, `cargo check --workspace --locked`,
`cargo test --workspace --locked`, artefactos `x86_64-unknown-linux-gnu` /
`aarch64-apple-darwin` / `x86_64-pc-windows-msvc` y SBOM `cargo-cyclonedx`.
Aquel árbol Rust (y sus workflows de release, verificación y firma `cosign`) está
retirado en `crates/_retired/`; esos comandos y artefactos **no son vigentes**.

## Notas

- Las APIs y los formatos en disco pre-1.0 pueden cambiar entre versiones minor;
  consulta [`CHANGELOG.md`](../CHANGELOG.md).
- Las correcciones de seguridad siguen el proceso de
  [`SECURITY.md`](../SECURITY.md) (aviso privado, no issue público).
