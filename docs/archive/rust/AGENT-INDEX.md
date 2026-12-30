# Índice operativo para agentes de IA

> **Aviso de estado (2026-12).** Cruor es **100 % Blood**: el código vive en
> `blood/src` (+ ports en `blood/lanes/*-port`) y el árbol Rust está archivado en
> `crates/_retired/`. **Todo este índice y los documentos que cita son el registro
> histórico de la etapa Rust**; no uses sus cifras ni comandos `cargo` como estado
> vigente. Fuente de verdad actual:
> [`docs/blood-port/AUDIT-2026-12-24.md`](../../blood-port/AUDIT-2026-12-24.md),
> [`REMEDIATION-PLAN.md`](../../blood-port/REMEDIATION-PLAN.md),
> [`BROWSER-ROADMAP.md`](../../blood-port/BROWSER-ROADMAP.md),
> [`H5-PARITY.md`](../../blood-port/H5-PARITY.md) (93.57 fixtures, 83.32 sitios; H5
> cerrado con re-escopo ≥ 93 / ≥ 83, H6 cerrado),
> [`H6-CACHE-COOKIES-FRAMES.md`](../../blood-port/H6-CACHE-COOKIES-FRAMES.md) y
> [`README.md`](../../../README.md) (**Landlock enforced en el renderer headless**,
> `--ui` sin sandbox, #33).
> Gates vigentes: `cd blood && tools/blood1 check|test|build` y
> `tools/check_sizes.sh ../blood/src`.

> **Empieza aquí.** Punto único de entrada para cualquier agente que trabaje en Cruor. Si este índice y un documento histórico difieren, manda este índice y el roadmap aprobado (PR #2290).

## Orden de lectura (obligatorio)

1. `AGENTS.md` — reglas técnicas y estratégicas (única fuente de reglas).
2. `docs/superpowers/specs/2026-11-24-cruor-ambition-design.md` — estrategia, barra de producción §2, hitos M0–M12.
3. `docs/superpowers/plans/2026-11-24-cruor-ambition-master-plan.md` — índice de planes, dependencias y barras de cierre.
4. El plan del hito que toques (tabla abajo).
5. El WP asignado en `docs/work-packages/BOARD.md` y su esquema en `docs/work-packages/SCHEMA.md`.
6. Si tocas la UI del shell (chrome, rail, window): `docs/UI-TARGET.md` y su imagen
   `docs/images/ui-target.jpg` son la referencia visual obligatoria (UI oscura
   inspirada en Zen Browser).

## Estado real verificado (2026-12-01) — HISTÓRICO (etapa Rust)

> No es estado vigente ni una meta: son cifras del motor Rust retirado. Para el
> estado medido de Blood, lee [`H5-PARITY.md`](../../blood-port/H5-PARITY.md) y
> [`H6-CACHE-COOKIES-FRAMES.md`](../../blood-port/H6-CACHE-COOKIES-FRAMES.md).

- **13/13** hitos cerrados · **64/64** criterios verificados (**100 %**) · **4.889** tests · **20** crates (`PROGRESS.md:7`). Shell por defecto: `cruor-rune` (dependencia externa temporal; ver excepción en `AGENTS.md` §2 y §3).
- Gate html5lib PASS (7.050 + 3.904 + 230) y CSS 30/30; **WPT 596/596 en 18 fixtures/6 dirs** (106 archivos vendored omitidos, 88 en directorios de deuda; no es conformidad WPT completa) — `docs/status/wpt.md`.
- **Test262: 13/13 casos del subset local**, no el árbol tc39 — `docs/status/test262.json`.
- Sitios reales: **100/100 snapshots PASS** (corpus ampliado) — `docs/status/real-sites.json`.
- Cobertura 76/76 **autorreferencial** — `docs/status/coverage.json`.
- Paridad visual vs Chrome: baseline de **100 sitios** en `tests/fixtures/visual-parity/baseline.json` — `docs/VISUAL-PARITY.md`.
- 35 targets de fuzz y 205 semillas; sandbox `enforced` en Linux/macOS/Windows (M5 cerrado).
- 58 gates Python en verde (`python3 tools/check_no_compile_gates.py`; CI ejecuta
  el mismo conjunto con `--ci`, sin duplicar tests y con el ledger no estricto): la lista de
  tests se deriva de todos los módulos `test_*.py` de `tools/` (salvo el propio
  runner y el CLI `test_inspector`) y cubre todos los chequeos `check_*.py`
  salvo el propio runner; `update_coverage` depende de un sello de conformidad
  fresco.

**Auditoría línea por línea cerrada**: los informes históricos se retiraron; el ledger operativo sigue en `docs/audit/coverage.tsv` y las filas se verifican con `python3 tools/audit_coverage.py --check --strict`.

## Hitos M0–M12 — HISTÓRICOS (etapa Rust)

| Hito | Nombre | Plan(es) | Cierre |
|---|---|---|---|
| M0 | Verdad y cimiento | wpt-harness, security-isolation, release-product | WPT `P/T` publicado; 0 fugas T1/T2; release verify+firma |
| M1 | Interactividad | engine-depth, release-product | 10 fixtures E2E; sitios sin console_errors |
| M2 | Profundidad declarativa | wpt-harness, engine-depth | allowlist reducida; fixtures md5 estables |
| M3 | Frontera de seguridad | security-isolation | 0 fugas cross-site; 31+ targets fuzz; sandbox |
| M4 | Componentes y persistencia | engine-depth, web-platform-extension | 100+ subtests shadow-dom; offline demo |
| M5 | Plataforma nativa | security-isolation, native-integration, release-product | sandbox 3 SO; a11y auditada |
| M6 | Gráficos y media | graphics-media | Canvas 2D, WebGL, media E2E |
| M7 | Herramientas de desarrollador | devtools-platform | suites DevTools/WebDriver |
| M8 | Motor ofensivo | js-evolution, web-platform-extension | JIT/motor por datos; HTTP/3 |
| M9 | Producción | production-readiness | barra §2; 100/100 sitios; auditoría |
| M10 | Plataforma extendida | extended-platform | WebGPU/WebXR/WebRTC, extensiones, sync, mobile |
| M11 | Integración nativa | native-integration | matriz `enforced` por SO |
| M12 | Media/legal | media-licensing | DRM decidido con ADR público |

## Planes históricos (etapa Rust)

Todos en `docs/superpowers/plans/`; el plan activo de Blood es
[`docs/blood-port/REMEDIATION-PLAN.md`](../../blood-port/REMEDIATION-PLAN.md):

- `2026-11-24-cruor-ambition-master-plan.md` — índice histórico de los hitos M0–M12 (cerrados)
- `2026-12-01-ui-framework-plan.md` — framework de UI propio `cruor-ui` (reutiliza layout/paint)
- `2026-12-02-rune-ui-polish-plan.md` — pulido del shell Rune
- `2026-12-02-youtube-playback-plan.md` — reproducción YouTube (MSE, DASH, audio, DRM)
- `2026-12-03-performance-audit-plan.md` — auditoría de rendimiento y latencia de navegación
- `2026-12-22-practical-production-browser.md` — plan práctico hacia el navegador 100 % funcional (sitios reales, JS de webs, suites archivadas, interactividad, estabilidad, rendimiento, distribución)
- [`WPT-FAILURE-CLASSIFICATION.md`](WPT-FAILURE-CLASSIFICATION.md) — plantilla Servo-style para fallos WPT estables vs flacos y política de allowlist = 0

Los planes de subsistema de 2026-11-24 se completaron y se retiraron tras cerrar M0–M12; su contenido sigue en el historial de git.

## Informes de rendimiento

- `docs/PERF-AUDIT-2026-12-02.md` — baseline de sitios reales y presupuestos.
- `docs/PERF-AUDIT-2026-12-03.md` — viewport-first, timeline, RSS, bandas de
  scroll y los seis defectos de maquetación de Vector 2022.

## Motor de work packages

**Esquema**: `docs/work-packages/SCHEMA.md` (validador `tools/wp_schema.py`). Campos obligatorios: `id` (`WP-<FUENTE>-<clave>`), `source`, `file`, `expected`, `actual`, `spec`, `acceptance`, `verify_cmd`, `metric`, `milestone`. Prioridad = `impact × frequency`.

**Siete generadores** (`tools/wp_generate.py`): `wpt`, `js262`, `site`, `fuzz`, `audit`, `depth`, `user`. Producen WPs solo cuando hay artefactos (nunca inventan trabajo).

```bash
# Ver la cola y el tablero
find docs/work-packages/queue -maxdepth 1 -name '*.toml' | sort
cat docs/work-packages/BOARD.md

# Ver qué generaría cada fuente, sin escribir nada
python3 tools/wp_generate.py --all --dry-run

# Generar WPs de una fuente concreta
python3 tools/wp_generate.py wpt          # o: js262 | site | fuzz | audit | depth | user

# Seleccionar trabajo (máx. 10 en curso) y regenerar el tablero
python3 tools/wp_plan.py --board
```

**Regla**: máximo 10 WPs `in_progress`; el humano revisa y fusiona, los agentes nunca. Cada WP cerrado mueve una métrica; si no la mueve, se rechaza.

## Documentos que NO son fuente de estado

| No mirar para decidir | Mirar en su lugar |
|---|---|
| `PROGRESS.md`, `docs/status/*` (generados) | fuentes: `docs/status/progress.toml`, `coverage.toml` |
| Informes de auditoría históricos (retirados) | `docs/audit/coverage.tsv` + `docs/audit/README.md` |

Si encuentras una cifra o fecha vieja en un doc histórico, **no la corrijas a ciegas**: verifica el código y abre un `WP-AUDIT`.

## Verificación antes de reportar éxito (vigente: Blood)

```bash
cd blood
tools/blood1 check
tools/blood1 test
tools/blood1 build -o out
tools/check_sizes.sh ../blood/src
python3 ../tools/check_docs_links.py
```

> **Histórico (etapa Rust, retirada):** los antiguos comandos
> `cargo fmt`, `cargo clippy`, `cargo check`, `cargo test`,
> `cargo run -p cruor-test-harness -- --summary`, `tools/check_arch.py`,
> `tools/update_progress.py --check`, `tools/update_coverage.py --check`,
> `tools/audit_coverage.py --check --strict` y los unittests `tools.test_wp_*`
> pertenecían al árbol Rust y **ya no son gates del motor Blood** (#30).
