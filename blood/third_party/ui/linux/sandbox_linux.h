/* C prototypes for the Cruor Linux sandbox FFI backend
 * (linux/sandbox_linux.c, linux/sandbox_seccomp.c, #33, WP P0.1 + WP P0.5 + WP P0.7d).
 *
 * `blood_cruor_landlock_version` returns the kernel Landlock ABI version, or 0
 * when Landlock is unavailable.
 *
 * `blood_cruor_landlock_apply` installs a deny-by-default Landlock domain over
 * the paths passed in `buf` (a sequence of [flags:uint8_t][path:NUL] records,
 * bit 0 = writable, bit 1 = executable, otherwise read-only) and then applies
 * process hardening (PR_SET_DUMPABLE=0, PR_SET_PDEATHSIG=SIGKILL, rlimits and
 * a deny-by-default seccomp-BPF filter). An empty buffer (`len == 0`) installs
 * a zero-rule domain that denies all handled filesystem access; callers must
 * only pass it for an explicit deny-all-filesystem policy. When
 * `allow_network == 0` and ABI >= 4,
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
#include <stddef.h>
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

/* Installs the SIGSYS logger and the deny-by-default seccomp-BPF allowlist in
 * sandbox_seccomp.c. Denied syscalls trap with SIGSYS and log only their number
 * to stderr. Returns CRUOR_HARDEN_OK or a negative CRUOR_HARDEN_ERR_* code. */
int64_t blood_cruor_install_sandbox_seccomp(uint64_t allow_network);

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

/* --- WP P0.7d: per-document worker spawn + bounded IPC (POSIX clean-room) -- */

/* Fixed IPC descriptor installed in the spawned child (stdin/stdout/stderr
 * occupy 0..2). The parent keeps the other end of the AF_UNIX SOCK_STREAM
 * socketpair; the child reads/writes CRUOR_WORKER_CHILD_FD. */
#define CRUOR_WORKER_CHILD_FD          3
#define CRUOR_WORKER_EXE_MAX           4095
#define CRUOR_WORKER_MAX_MSG           65536
#define CRUOR_WORKER_MAX_ARGS          256
#define CRUOR_WORKER_MAX_ENV           512
#define CRUOR_WORKER_WAIT_SIGNAL_BASE  257

/* Status codes (>= 0 success / progress, < 0 error).
 * blood_cruor_spawn_worker returns CRUOR_WORKER_OK and fills *out_child_fd
 * (parent socket end, FD_CLOEXEC set) and *out_pid, or returns one of
 * CRUOR_WORKER_ERR_INVALID / SOCKET / FCNTL / ACTIONS / SPAWN without leaking
 * descriptors. Distinct codes identify exactly which POSIX step failed.
 *
 * blood_cruor_worker_send returns len on full delivery; recv returns the
 * number of bytes read (0..cap) or a negative error; close returns OK;
 * kill returns OK. blood_cruor_worker_wait returns 0 while still alive,
 * 1 + WEXITSTATUS (1..256) on normal exit, CRUOR_WORKER_WAIT_SIGNAL_BASE +
 * WTERMSIG on signal death, and -1 on error (errno preserved).
 * No function crosses the 64 KiB message bound.
 */
#define CRUOR_WORKER_OK           0
#define CRUOR_WORKER_ERR_INVALID  (-1)
#define CRUOR_WORKER_ERR_SOCKET   (-2)
#define CRUOR_WORKER_ERR_FCNTL    (-3)
#define CRUOR_WORKER_ERR_ACTIONS  (-4)
#define CRUOR_WORKER_ERR_SPAWN    (-5)
#define CRUOR_WORKER_ERR_IO       (-6)
#define CRUOR_WORKER_ERR_AGAIN    (-7)
#define CRUOR_WORKER_ERR_CLOSED   (-8)
#define CRUOR_WORKER_ERR_TIMEOUT  (-9)
#define CRUOR_WORKER_ERR_UNSUPPORTED (-10)

/* POSIX.1-2017 posix_spawn(3) + socketpair(2). `argv` must have argv[0] !=
 * NULL and be NULL-terminated; `envp` must be NULL-terminated (an empty
 * environment is `{ NULL }`). On failure *out_child_fd == -1 and
 * *out_pid == 0. The spawned child inherits CRUOR_WORKER_CHILD_FD only; both
 * socketpair originals are closed in the child by posix_spawn file actions.
 * Parent-death signalling (PR_SET_PDEATHSIG=SIGKILL) is installed by the child
 * via blood_cruor_sandbox_harden_process; posix_spawn has no pre-exec hook. */
int64_t blood_cruor_spawn_worker(
    const char *exe,
    char *const argv[],
    char *const envp[],
    int *out_child_fd,
    int64_t *out_pid
);

/* Bounded IPC over the parent socket end: send(2) with MSG_NOSIGNAL,
 * recv(2) with poll(2) deadline (timeout_ms >= 0, 0 = immediate), close(2),
 * waitpid(2) WNOHANG polling (0 = alive, >0 = terminated, -1 = error),
 * kill(2) (does not reap; call wait afterwards). */
int64_t blood_cruor_worker_send(int fd, const uint8_t *buf, int64_t len);
int64_t blood_cruor_worker_recv(int fd, uint8_t *out, int64_t cap, int64_t timeout_ms);
int64_t blood_cruor_worker_close(int fd);
int64_t blood_cruor_worker_wait(int pid, int64_t timeout_ms);
int64_t blood_cruor_worker_kill(int pid, int sig);

/* Slice-based bridges for Blood `extern service` ops. `exe` is raw path bytes
 * (no NUL, <= CRUOR_WORKER_EXE_MAX); `argv` / `env` are packed NUL-terminated
 * C strings ending with an empty string terminator (double NUL at the end;
 * env_len == 0 or a single 0u8 means an empty environment). argv requires at
 * least one string; env accepts zero. Bounded stack arrays avoid heap leaks. */
int64_t blood_cruor_worker_spawn_ffi(
    const uint8_t *exe_ptr, size_t exe_len,
    const uint8_t *argv_ptr, size_t argv_len,
    const uint8_t *env_ptr, size_t env_len,
    int32_t *out_fd_ptr, size_t out_fd_len,
    int64_t *out_pid_ptr, size_t out_pid_len
);
int64_t blood_cruor_worker_send_ffi(int32_t fd, const uint8_t *buf, size_t len);
int64_t blood_cruor_worker_recv_ffi(int32_t fd, uint8_t *out, size_t cap, int64_t timeout_ms);
int64_t blood_cruor_worker_close_ffi(int32_t fd);
int64_t blood_cruor_worker_wait_ffi(int64_t pid, int64_t timeout_ms);
int64_t blood_cruor_worker_kill_ffi(int64_t pid, int32_t sig);

#ifdef __cplusplus
}
#endif
