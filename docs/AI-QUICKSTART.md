# Arranque rápido para agentes de IA

Este documento contiene un prompt autocontenido para pegar en Claude Code, Codex,
OpenCode o cualquier harness de agentes. No asume conocimiento previo del repo y
evita los errores más comunes: editar artefactos generados, citar cifras de la
etapa Rust o inventar números de issue.

**Reglas de arquitectura obligatorias:** lee también [`AGENTS.md`](../AGENTS.md)
(DAG de módulos, tamaño máximo de archivos, vetos y gates). Si este prompt y
`AGENTS.md` difieren, prevalece `AGENTS.md`.

**Uso:** copia el bloque `text` de abajo, sustituye `<issue>` (o déjalo vacío para
que el agente elija trabajo abierto) y pégalo como primer mensaje.

---

```text
You are working on Cruor, a from-scratch browser engine written 100% in Blood (no active Rust; the Rust tree is archived in crates/_retired/). Follow this workflow exactly.

0) ORIENTATION — read before changing anything
- Read AGENTS.md FIRST: it is the only source of architecture rules (module DAG, size limits, vetoes and gates). Note: NO sandbox del renderer (#33) — do not claim Landlock/sandbox enforcement.
- Then read README.md, docs/blood-port/AUDIT-2026-12-24.md (findings with file:line), docs/blood-port/REMEDIATION-PLAN.md (active work streams), docs/blood-port/BROWSER-ROADMAP.md (H1-H6, H5 and H6 OPEN), docs/blood-port/H5-PARITY.md (85.76 fixtures, 79.48 real sites) and docs/blood-port/H6-CACHE-COOKIES-FRAMES.md (memory-only cache/cookies, FrameBudget).
- docs/AGENT-INDEX.md, docs/superpowers/*, PROGRESS.md's generated body, docs/status/* and docs/work-packages/BOARD.md are HISTORICAL Rust-era artifacts. Never quote their cargo/crates numbers as current Blood state.
- Run: git status --short && git log --oneline -3. Re-check status before every commit: the tree may be moving in parallel.
- Work from latest main, preferably in an isolated git worktree. Never overwrite someone else's uncommitted changes.
- Zero unsafe, zero Rc/RefCell/Weak (they do not exist in Blood), no mutable global state. Use Vec<Node> arena with generational NodeId and mut/move parameters. Every .blood file must be <= 500 lines (target 400); from `cd blood`, check with `tools/check_sizes.sh ../blood/src`.
- Do NOT hand-edit generated Rust-era artifacts (docs/status/*, docs/audit/FINDINGS.md).
- Never add a dependency that implements core HTML/CSS parsing, layout or painting. Ask first if a new dependency seems necessary. Only one compilation at a time: the orchestrator runs `tools/blood1` (BLOOD_JOBS=1, 5 GB cgroup); subagents do NOT compile unless told otherwise.

1) PICK WORK — the active work stream, not a random issue
- Open docs/blood-port/REMEDIATION-PLAN.md and take an unchecked task from W1-W6 in your assigned file set. Restate its acceptance criteria before coding.
- If given <issue>: verify it with `gh issue view <issue>` and restate its acceptance criteria, then continue with the TDD flow.
- One owner per file; never touch files owned by another work stream.

2) TDD — IRON LAW: no production code before a failing test
- Write ONE minimal `test` block in the owning `.blood` file that asserts the desired observable behavior (not a mock).
- Run `cd blood && tools/blood1 test` and confirm it FAILS for the expected reason. If it passes, the test does not prove the bug; rewrite it.
- Implement the smallest fix that makes it pass; rerun; refactor only while green.
- Cite the normative reference in code comments when relevant, e.g. `# WHATWG HTML §13.2.6.4.7` or `# RFC 9111 §4.2.1`.

3) VERIFY — every command must pass before you report success
  cd blood
  tools/blood1 check
  tools/blood1 test
  tools/blood1 build -o out
  tools/check_sizes.sh ../blood/src
  python3 ../tools/check_docs_links.py
- Report failures by name with their exit codes. Never claim a green suite without pasting the command output.
- For visual/parity changes, re-measure against Chrome following docs/blood-port/H5-PARITY.md; for cache/cookies/frames use `./cruor --cache-probe` and `./cruor --frame-probe` as in docs/blood-port/H6-CACHE-COOKIES-FRAMES.md.
- Do NOT use historical Rust gates (cargo fmt/clippy/test/check, tools/check_arch.py, tools/update_progress.py --check, tools/update_coverage.py --check, tools/audit_coverage.py --check --strict): 17 gates in tools/check_no_compile_gates.py are already broken by the removed Cargo.toml/crates/* (#30).

4) IF YOUR CHANGE AFFECTS MEASURED NUMBERS
- Update the relevant doc in docs/blood-port/ with the newly measured result (never with a planned or Rust-era number). Keep the ledger of known gaps honest.

5) ENVIRONMENT GOTCHAS
- /tmp is a small tmpfs. Keep caches and build outputs under ~/.cache (e.g. ~/.cache/blood).
- Desktop UI build requires the clang wrapper: `BLOOD_CC=/home/jp/.cache/cruor-deps/clang-wrap tools/blood1 build`.
- Browser checks: headless render `cd blood && ./cruor fixtures/01-simple-article.html /tmp/opencode/out.png 800`; UI window `./cruor --ui` (status bar shows `scripts not executed`; cache/cookies not wired to `--ui`).

6) SECURITY
- Never open a public issue for an exploitable vulnerability. Follow SECURITY.md and use a private GitHub Security Advisory.
- Preserve resource confinement (#5), SSRF/private-IP defaults (#6), SHA-256 cache paths (#7) and allocation caps (#26). The renderer has NO sandbox (#33): treat this as a documented, unfixed limitation.

7) DELIVERY
- Atomic commits, Conventional Commits in English, DCO-signed: `git commit -s -m "fix(css): wire float layout (#1)"`.
- Final report: (a) what changed and why, (b) exact commands run with exit codes, (c) gate output, (d) any known failure or limitation by name. Do not stop to ask what to do next unless you need a credential or a decision only a human can make.
```

---

## Notas para quien integre el prompt

- El prompt deliberadamente **no incluye números de issue ni métricas fijas para el trabajo nuevo**:
  las consulta en el plan activo y las mide en vivo. Las cifras citadas (85.76 fixtures,
  79.48 sitios) son las medidas en `docs/blood-port/H5-PARITY.md` y deben actualizarse
  cuando se re-mida.
- Si el harness tiene un modelo de subagentes con política de modelos propia, respétala;
  este prompt no la prescribe.
- Si el objetivo es sólo auditoría (no cambio de código), la fase 2 se sustituye por:
  leer cada archivo asignado línea por línea, registrar `leído — sin hallazgo` y
  adjuntar comando + salida a cada hallazgo.
- Los chequeos de la fase 3 son los gates vigentes de Blood; los `cargo`/`crates/*`
  de la etapa Rust quedan documentados como históricos en `docs/AGENT-INDEX.md`.
