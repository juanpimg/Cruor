# Security Policy

Cruor is a from-scratch web engine: it parses and renders untrusted input by
design, so memory safety and denial-of-service resistance are treated as
correctness requirements, not features.

## Supported versions

The project is pre-1.0 and only the `main` branch is supported. Fixes are
landed directly on `main`; there are no maintained release branches yet.

## Reporting a vulnerability

Please report suspected vulnerabilities **privately**:

1. Open a private security advisory on GitHub
   (`Security` → `Advisories` → `New draft security advisory`) for
   `juanpimg/Cruor`, or
2. Email the maintainer listed in the repository profile.

Do not open a public issue for a security report. Include:

- affected commit / version and platform,
- minimal input that triggers the issue (HTML/CSS/patch),
- observed behavior (crash, abort, hang, excessive CPU/memory) and expected
  behavior,
- whether the input is attacker-controlled in a realistic setting.

We aim to acknowledge reports within 7 days and to coordinate disclosure
after a fix is available.

## Security model and guarantees

- **Memory safety**: the whole engine is written in **Blood**, which is
  memory-safe by construction (no `unsafe`, no raw pointer arithmetic, no
  manual free). Every package builds with ownership checking on
  (`tools/blood1 check`), and the DAG in `AGENTS.md` §3 keeps capability
  boundaries explicit: parsers cannot reach the network or the filesystem.
- **Capabilities**: side effects are service capabilities (`std.sys.Fs`,
  `std.sys.Net`, `std.sys.Clock`, `ui.WindowHost`, `http.Client`). Modules
  follow the DAG in `AGENTS.md` §3 so parsers stay pure by review; the
  compiler-enforced `caps: []` package split is still pending (P0.6), so the
  boundary is a design invariant, not yet a compiler proof.
- **Network security**: transport lives in `pkg/http` over `pkg/tls`
  (TLS 1.3). **The TLS and cryptography in `pkg/http` are early pre-alpha and
  unaudited** — the package says so itself; do not treat them as production
  hardening yet. Responses are capped (16 MiB body for the main document,
  2 MiB per stylesheet, 8 MiB per image), redirects are limited to 10 and never
  downgrade `https` to `http`, and cross-origin redirects strip credentials.
- **Hostile input bounds**: `charset` decoding rejects malformed sequences into
  U+FFFD rather than trapping; the HTML tree builder is depth-capped; image
  decoders cap pixels (16 MiB) and dimensions before allocating; the JS engine
  runs every script under instruction, time and stack budgets.
- **Links and navigation**: `page_links` only collects `href` values from the
  laid-out tree; schemes other than `http`/`https` are not fetched by the
  browser shell, and `#fragment`-only links are ignored.

## Known gaps (by name)

These are open, tracked limitations — not fixed behavior:

- **TLS/cripto sin auditar** (`pkg/http`, `pkg/tls`): pre-alpha.
- **Shell `--ui` aislado por defecto**: un hijo por documento con Landlock
  deny-all + seccomp + rlimits renderiza el contenido; el padre conserva
  ventana/red/cookies/disco y valida la IPC. `--no-isolation` vuelve al proceso
  único sin sandbox con aviso explícito.
- **Límites del shell aislado**: `--no-isolation` sigue sin aislamiento; el
  fetch del padre expone un único punto de adaptación para credentials/CSP/SRI.
- **Sin fuzzing continuo**: the previous fuzz targets were retired with the
  engine rewrite; new Blood targets are pending.
- **Fuentes web**: no WOFF2 support yet, so no font-decoder attack surface, but
  also no protection guarantees for future implementations.
- **AVIF/JPEG-XL**: not implemented (no attack surface, no support).
