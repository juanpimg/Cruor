/* C prototypes for the Cruor Linux sandbox FFI backend
 * (linux/sandbox_linux.c, #33, WP P0.1 + WP P0.5).
 *
 * `blood_cruor_landlock_version` returns the kernel Landlock ABI version, or 0
 * when Landlock is unavailable.
 *
 * `blood_cruor_landlock_apply` installs a deny-by-default Landlock domain over
 * the paths passed in `buf` (a sequence of [flags:uint8_t][path:NUL] records,
 * bit 0 = writable, bit 1 = executable, otherwise read-only) and then applies
 * process hardening (PR_SET_DUMPABLE=0, PR_SET_PDEATHSIG=SIGKILL, rlimits and
 * a deny-by-default seccomp-BPF filter). When `allow_network == 0` and ABI >= 4,
 * `handled_access_net` handles TCP bind/connect with no allow rules and seccomp
 * additionally rejects network syscalls with EACCES; ABI < 4 fails closed with
 * -2 instead of installing a partial domain. When `allow_network != 0`,
 * `handled_access_net` is 0 and network stays unrestricted.
 *
 * `blood_cruor_sandbox_harden_process` applies the same process hardening
 * standalone (no Landlock): it is available to C verification drivers and to
 * future per-document renderer processes. Both functions fail closed: an
 * unsupported architecture or a rejected prctl/setrlimit/seccomp call aborts
 * enforcement with a distinct negative code instead of continuing unsandboxed.
 *
 * Landlock return codes (unchanged for P0.1):
 *   1  filesystem + network enforced (deny network, ABI >= 4)
 *   2  filesystem enforced only (network unrestricted by policy)
 *   0  Landlock unavailable
 *  -1  ruleset/policy error
 *  -2  network denial requested but kernel ABI < 4 (fail closed)
 *  -3..-7: hardening failure, see CRUOR_LANDLOCK_HARDEN_BASE below
 */
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Clean-room caps from setrlimit(2); 0 selects the default, smaller values are
 * rejected so a caller cannot accidentally kill the renderer with a tiny cap. */
#define CRUOR_SANDBOX_DEFAULT_AS_LIMIT     ((uint64_t)2147483648ULL) /* 2 GiB */
#define CRUOR_SANDBOX_MIN_AS_LIMIT         ((uint64_t)67108864ULL)   /* 64 MiB */
#define CRUOR_SANDBOX_DEFAULT_NOFILE_LIMIT ((uint64_t)256ULL)
#define CRUOR_SANDBOX_MIN_NOFILE_LIMIT     ((uint64_t)64ULL)

/* Return codes of blood_cruor_sandbox_harden_process. */
#define CRUOR_HARDEN_OK                 0
#define CRUOR_HARDEN_ERR_INVALID_LIMIT  (-1)
#define CRUOR_HARDEN_ERR_PRCTL          (-2)
#define CRUOR_HARDEN_ERR_RLIMIT         (-3)
#define CRUOR_HARDEN_ERR_ARCH           (-4)
#define CRUOR_HARDEN_ERR_SECCOMP        (-5)

/* Hardening error h is reported by blood_cruor_landlock_apply as
 * h + CRUOR_LANDLOCK_HARDEN_BASE (-3 .. -7), leaving -1/-2 untouched. */
#define CRUOR_LANDLOCK_HARDEN_BASE      (-2)

uint64_t blood_cruor_landlock_version(void);
int64_t blood_cruor_landlock_apply(
    uint64_t abi,
    const uint8_t *buf,
    uint64_t len,
    uint64_t allow_network
);

/* Installs dumpable=0, pdeathsig=SIGKILL, RLIMIT_CORE=0, RLIMIT_NOFILE,
 * RLIMIT_AS, no_new_privs and a seccomp-BPF allowlist. `as_limit_bytes == 0`
 * and `nofile_limit == 0` select the defaults above. `allow_network == 0`
 * denies network syscalls with EACCES. Returns CRUOR_HARDEN_OK or a negative
 * CRUOR_HARDEN_ERR_* code. */
int64_t blood_cruor_sandbox_harden_process(
    uint64_t as_limit_bytes,
    uint64_t nofile_limit,
    uint64_t allow_network
);

#ifdef __cplusplus
}
#endif
