# sandbox-port: Rust `cruor-sandbox` -> Blood

Namespace: **`cruor_sandbox`** (the oracle crate is `cruor-sandbox`; the lane
package is `cruor_sandbox_port`). Files live at the lane root, like the other
`lanes/*` packages.

## What was ported

The whole portable surface of `crates/sandbox`: the shared `SandboxPolicy`
(roles, capability bits, path grants, network grant), its environment
encoding/decoding, `LaunchPreparation` / `PlatformLaunch`, `SandboxMode` /
`SandboxError`, the macOS Seatbelt SBPL profile builder, the Windows
Low-Integrity + Job Object descriptor builder, and the pure Landlock
decision helpers (`enforcement_mode`, `ruleset_or_error`).

| Blood file | Ports |
|---|---|
| `mode.blood` | `lib.rs` (`SandboxMode`, `SandboxError`, Display) |
| `capabilities.blood` | `policy.rs` (`SandboxRole`, `SandboxCapabilities`) |
| `policy.blood` | `policy.rs` (`SandboxPolicy`, builders, accessors, env round-trip) |
| `launch.blood` | `lib.rs` (`LaunchPreparation`, `PlatformLaunch`, `prepare_launch`, `apply_*`, matrix, unix probe) |
| `macos_sbpl.blood` | `macos.rs` (SBPL builder + path sanitizing) |
| `windows_policy.blood` | `windows.rs` (policy descriptor + path sanitizing) |
| `linux_decision.blood` | `linux.rs` (pure decision helpers only) |
| `policy_tests.blood` | `tests/policy_tests.rs` |
| `launch_tests.blood` | `lib.rs` unit tests + `tests/enforcement_tests.rs` (substitute) |
| `linux_decision_tests.blood` | `linux.rs` unit tests (expressible ones) |
| `macos_sbpl_tests.blood` | macOS test in `tests/policy_tests.rs` |
| `windows_policy_tests.blood` | Windows test in `tests/policy_tests.rs` |

**Tests: 15 Blood `test` blocks** for 18 Rust `#[test]` functions: 13 have a
one-to-one counterpart, the 2 blocked enforcement tests are replaced by one
substitute, and one extra test covers the Unix-socket probe. The 5 blocked
oracle tests are named below.

## Blocked: Landlock and FFI

The Landlock backend is **not ported**. `crates/sandbox/src/linux.rs` uses the
`landlock` crate (`Ruleset`, `ABI`, `AccessFs`, `AccessNet`, `PathFd`,
`restrict_self`) plus `rustix` (`set_no_new_privs`, `set_dumpable_behavior`).
Both are syscall wrappers: Blood reaches the outside world only through
declared services, and `std` has no Landlock, seccomp, pledge or
`no_new_privs` service (`std.sig` has no such symbol). FFI in Blood would be a
package-level `extern` declaration, which this lane does not get to add.

Consequences, all explicit in the code:

- `apply_sandbox` returns `SandboxMode.Unsupported`. It never claims
  `Enforced` or `BestEffort`, because no restriction is installed.
- `unix_socket_connect_restriction_supported` returns `false` (the ABI V9
  probe cannot be asked).
- `render_security_matrix` reports every platform unsupported. The oracle's
  `"linux: enforced"` is its measured Rust backend, not this build; the Cruor
  rules forbid publishing planned numbers as achieved.
- `apply_renderer_sandbox(_with_reads)` still builds the exact policy and
  calls `apply_sandbox`, so the day a backend exists only the stub changes.
- `prepare_launch` still renders the platform descriptor (`HelperApplied` on
  Linux, the SBPL profile on macOS, the Windows descriptor on Windows): that
  describes what the launcher contributes across `execve`, not what the helper
  can enforce. The enforcement itself is the stubbed `apply_sandbox`.
- `macos::apply` (`sandbox-exec` spawn) and `windows::apply` (integrity token,
  Job Object) are blocked for the same reason; only their pure builders are
  ported.

## Ownership-model and API changes (forced by Blood)

1. **`OsString`/`OsStr`/`Path`/`PathBuf` become `str`.** Blood `str` is UTF-8
   text. `launch_env` returns `Vec<(str, str)>`, paths are `str`, and the
   non-UTF-8 round-trip test cannot be expressed. `Path::components` checks
   become textual separator splits.
2. **`usize` becomes `u64`** (counts and indices).
3. **Borrowed accessors return owned values**: `read_paths`/`write_paths`
   return `Vec<str>` and `LaunchPreparation.platform` returns a cloned
   `PlatformLaunch`, following the core-port rule that borrowed returns
   become owned.
4. **`SandboxError.message()` becomes the public `message` field plus
   `describe()`**; `fmt::Display` becomes an `impl std.Show` for both
   `SandboxMode` and `SandboxError`, and `std::error::Error` has no Blood
   counterpart and is omitted.
5. **`Default::default()` becomes inherent `.default()`** on `SandboxPolicy`
   and `SandboxRole`.
6. **No `eprintln!` in the policy decoder.** The oracle warns on stderr for an
   unrecognized `CRUOR_SANDBOX_ALLOW_NETWORK` value; Blood's `eprintln` needs
   the `Stdio` service, and the decode stays pure. Network is still denied.
7. **`from_process_env` needs `{ std.sys.Env }` and reads `Env.vars()`**: the
   oracle reads `std::env::vars_os()` for free. Blood's environment access is
   a declared service, so the port keeps the same data with an explicit
   capability.
8. **`#[cfg(target_os = ...)]` becomes `match std.os.target()`**: Blood exposes
   the target as a typed `std.os.Os` value instead of conditional compilation.
   Unsupported non-tier targets keep the oracle's `Unsupported` backend.
9. **`self`-consuming builders return a new policy.** `read_only`,
   `read_write`, `allow_network` and `with_capability` take the policy by read
   borrow and rebuild it. Blood has no by-value `self`, and a `mut` parameter
   is an exclusive borrow that must be full at function exit, so the borrowed
   policy cannot be returned. Callers chain or reassign
   (`policy = policy.read_only(p)`).

## Test deviations (exact reasons)

1. `launch_env_preserves_non_utf8_paths`: impossible, `str` is UTF-8.
2. `abi_probe_is_ordered_and_rights_are_non_empty`: needs the landlock crate's
   `ABI`/`AccessFs`/`AccessNet` types (FFI, blocked).
3. `unix_connect_probe_uses_resolve_unix_right`: same landlock types.
4. `policy_with_a_path_allows_reading_it_and_denies_another` and
   `policy_probe` (enforcement tests): need a spawned probe process, the
   filesystem and real kernel enforcement. Replaced by
   `apply sandbox reports unsupported without an enforcement backend`.
