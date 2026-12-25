/* Landlock + process-hardening FFI backend for Cruor's renderer sandbox
 * (#33, WP P0.1 + WP P0.5). Clean-room implementation from the Linux kernel
 * UAPI: landlock(2), seccomp(2), prctl(2), setrlimit(2), sigaction(2).
 *
 * `blood_cruor_landlock_version` reports the kernel Landlock ABI version (0 if
 * unavailable). `blood_cruor_landlock_apply` installs a deny-by-default
 * Landlock domain on the calling process using only the explicitly granted
 * paths, then calls `blood_cruor_sandbox_harden_process` (prctl, rlimits and
 * seccomp-BPF). Everything outside the policy and syscall allowlist is denied.
 *
 * Buffer format: a sequence of records [flags:u8][path:NUL], flags bit 0 =
 * writable, bit 1 = executable, otherwise read-only. The caller passes paths
 * from SandboxPolicy (exact read-only document files + the writable scratch
 * directory).
 *
 * Network confinement: Linux Landlock gained TCP bind/connect rights in ABI v4
 * (`handled_access_net`, `LANDLOCK_ACCESS_NET_BIND_TCP`,
 * `LANDLOCK_ACCESS_NET_CONNECT_TCP`; cf. Landlock userspace API, "TCP bind and
 * connect (ABI < 4)"). When `allow_network == 0` and ABI >= 4, the ruleset
 * handles both rights with NO `LANDLOCK_RULE_NET_PORT` rule, so TCP bind(2) and
 * connect(2) are denied by default; seccomp additionally returns EACCES for
 * socket-family syscalls. When `allow_network != 0`, `handled_access_net`
 * stays 0 and network is unrestricted (both in Landlock and seccomp). When
 * network denial is requested on ABI < 4, the kernel cannot confine TCP, so
 * the backend returns -2 and refuses to install a partial domain (fail closed).
 *
 * Return codes of blood_cruor_landlock_apply:
 *   1  filesystem + network enforced (deny network, ABI >= 4) + hardened
 *   2  filesystem enforced only (network unrestricted) + hardened
 *   0  Landlock unavailable
 *  -1  ruleset/policy error
 *  -2  network denial requested but kernel ABI < 4 (fail closed)
 *  -3 .. -7: process hardening failed (see CRUOR_LANDLOCK_HARDEN_BASE);
 *            code = CRUOR_HARDEN_ERR_* + CRUOR_LANDLOCK_HARDEN_BASE
 */
#define _GNU_SOURCE
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include "sandbox_linux.h"
#ifdef __linux__
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/ioctl.h>
#include <signal.h>
#include <linux/landlock.h>
#include <linux/seccomp.h>
#include <linux/filter.h>
#include <linux/audit.h>
#endif

#ifndef SYS_landlock_create_ruleset
#define SYS_landlock_create_ruleset 444
#endif
#ifndef SYS_landlock_add_rule
#define SYS_landlock_add_rule 445
#endif
#ifndef SYS_landlock_restrict_self
#define SYS_landlock_restrict_self 446
#endif
#ifndef LANDLOCK_RESTRICT_SELF_CLOEXEC
#define LANDLOCK_RESTRICT_SELF_CLOEXEC 0
#endif

/* Landlock ABI v4 introduced handled_access_net and TCP bind/connect rights. */
#define CRUOR_LANDLOCK_NET_ABI 4

#ifndef LANDLOCK_ACCESS_NET_BIND_TCP
/* Older <linux/landlock.h> predates ABI v4; use the kernel's ABI v4 values. */
#define LANDLOCK_ACCESS_NET_BIND_TCP (1ULL << 0)
#define LANDLOCK_ACCESS_NET_CONNECT_TCP (1ULL << 1)
#define CRUOR_LANDLOCK_LEGACY_NET_HEADER 1
struct cruor_landlock_ruleset_attr_v4 {
    uint64_t handled_access_fs;
    uint64_t handled_access_net;
};
#endif

#ifdef __linux__
#ifndef PR_SET_DUMPABLE
#define PR_SET_DUMPABLE 4
#endif
#ifndef PR_SET_PDEATHSIG
#define PR_SET_PDEATHSIG 1
#endif
#ifndef PR_SET_NO_NEW_PRIVS
#define PR_SET_NO_NEW_PRIVS 38
#endif
#ifndef SYS_seccomp
# if defined(__x86_64__)
#  define SYS_seccomp 317
# elif defined(__aarch64__)
#  define SYS_seccomp 277
# endif
#endif
#ifndef SECCOMP_SET_MODE_FILTER
#define SECCOMP_SET_MODE_FILTER 1
#endif
#ifndef SECCOMP_FILTER_FLAG_TSYNC
#define SECCOMP_FILTER_FLAG_TSYNC 1
#endif
#ifndef SECCOMP_RET_KILL_PROCESS
# ifdef SECCOMP_RET_KILL_THREAD
#  define SECCOMP_RET_KILL_PROCESS SECCOMP_RET_KILL_THREAD
# else
#  define SECCOMP_RET_KILL_PROCESS 0x00000000U /* SECCOMP_RET_KILL */
# endif
#endif
#ifndef SECCOMP_RET_ERRNO
#define SECCOMP_RET_ERRNO 0x00050000U
#endif
#ifndef AUDIT_ARCH_X86_64
#define AUDIT_ARCH_X86_64 0xC000003EU
#endif
#ifndef AUDIT_ARCH_AARCH64
#define AUDIT_ARCH_AARCH64 0xC00000B7U
#endif
#ifndef TCGETS
#define TCGETS 0x5401U
#endif
#ifndef TIOCGWINSZ
#define TIOCGWINSZ 0x5413U
#endif

uint64_t blood_cruor_landlock_version(void) {
    long v = syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION);
    return v > 0 ? (uint64_t)v : 0u;
}

static uint64_t access_for(uint8_t flags, uint64_t abi) {
    uint64_t r = 0;
    if (flags & 1u) {
        r |= LANDLOCK_ACCESS_FS_WRITE_FILE;
        if (abi >= 2) r |= LANDLOCK_ACCESS_FS_REMOVE_DIR | LANDLOCK_ACCESS_FS_REMOVE_FILE;
        if (abi >= 3) r |= LANDLOCK_ACCESS_FS_MAKE_CHAR | LANDLOCK_ACCESS_FS_MAKE_DIR |
                           LANDLOCK_ACCESS_FS_MAKE_REG | LANDLOCK_ACCESS_FS_MAKE_SOCK |
                           LANDLOCK_ACCESS_FS_MAKE_FIFO | LANDLOCK_ACCESS_FS_MAKE_BLOCK |
                           LANDLOCK_ACCESS_FS_MAKE_SYM;
        if (abi >= 5) r |= LANDLOCK_ACCESS_FS_TRUNCATE;
    }
    if (flags & 2u) r |= LANDLOCK_ACCESS_FS_EXECUTE;
    r |= LANDLOCK_ACCESS_FS_READ_FILE | LANDLOCK_ACCESS_FS_READ_DIR;
    return r;
}

/* Ruleset that denies TCP bind/connect by default: handled_access_net is set
 * and no LANDLOCK_RULE_NET_PORT rule is ever added. */
static int create_deny_net_ruleset(uint64_t handled_access_fs) {
#ifdef CRUOR_LANDLOCK_LEGACY_NET_HEADER
    struct cruor_landlock_ruleset_attr_v4 attr;
#else
    struct landlock_ruleset_attr attr;
#endif
    memset(&attr, 0, sizeof attr);
    attr.handled_access_fs = handled_access_fs;
    attr.handled_access_net = LANDLOCK_ACCESS_NET_BIND_TCP | LANDLOCK_ACCESS_NET_CONNECT_TCP;
    return (int)syscall(SYS_landlock_create_ruleset, &attr, sizeof attr, 0);
}

/* Filesystem-only ruleset: handled_access_net remains 0 (network untouched). */
static int create_fs_ruleset(uint64_t handled_access_fs) {
    struct landlock_ruleset_attr attr;
    memset(&attr, 0, sizeof attr);
    attr.handled_access_fs = handled_access_fs;
    return (int)syscall(SYS_landlock_create_ruleset, &attr, sizeof attr, 0);
}

/* --- WP P0.5: process hardening (prctl(2), setrlimit(2), seccomp(2)) ------ */

#if defined(__x86_64__) || defined(__aarch64__)
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ != __ORDER_LITTLE_ENDIAN__
#error "Cruor seccomp-BPF filter assumes little-endian AUDIT_ARCH_*"
#endif

#ifdef __x86_64__
#define CRUOR_SECCOMP_ARCH AUDIT_ARCH_X86_64
#define CRUOR_NR(x86, arm) (x86)
#else
#define CRUOR_SECCOMP_ARCH AUDIT_ARCH_AARCH64
#define CRUOR_NR(x86, arm) (arm)
#endif

#define CRUOR_NR_NONE 0xFFFFFFFFU
#define CRUOR_NR_LEN(a) (sizeof(a) / sizeof((a)[0]))
#define CRUOR_BPF_MAX 112U

struct cruor_nr_pair { uint32_t x86; uint32_t arm; };

static uint32_t cruor_nr(struct cruor_nr_pair p) {
    return CRUOR_NR(p.x86, p.arm);
}

/* Syscall numbers from <asm/unistd_64.h> (x86_64) and
 * <asm-generic/unistd.h> (aarch64). Only what the headless renderer needs:
 * file I/O, memory, signals, clocks, entropy and process bookkeeping.
 * fork/vfork/clone/clone3/ptrace/unshare/execve/mount/kexec are absent.
 * // shortcut: allowlist headless-only, subir con P0.7 proceso por documento.
 */
static const struct cruor_nr_pair cruor_base_nrs[] = {
    {0, 63}, {1, 64}, {3, 57}, {5, 80}, {8, 62}, {9, 222}, {10, 226},
    {11, 215}, {12, 214}, {13, 134}, {14, 135}, {15, 139}, {17, 67},
    {18, 68}, {19, 65}, {20, 66}, {24, 124}, {25, 216}, {28, 233},
    {32, 23}, {33, 24}, {35, 101}, {39, 172}, {60, 93}, {62, 129},
    {63, 160}, {72, 25}, {95, 166}, {96, 169}, {98, 165}, {99, 179},
    {102, 174}, {104, 176}, {107, 175}, {108, 177}, {110, 173},
    {131, 132}, {137, 43}, {138, 44}, {157, 167}, {158, CRUOR_NR_NONE},
    {186, 178}, {202, 98}, {204, 123}, {217, 61}, {218, 96},
    {228, 113}, {229, 114}, {230, 115}, {231, 94}, {232, 22},
    {233, 21}, {234, 131}, {257, 56}, {262, 79}, {267, 78}, {269, 48},
    {270, 72}, {271, 73}, {273, 99}, {281, 22}, {291, 20}, {292, 24},
    {293, 59}, {302, 261}, {318, 278}, {332, 291}, {334, 293},
    {437, 437}, {439, 439},
};

/* Network syscalls: allowed as-is with allow_network != 0, rejected with
 * EACCES when the policy denies network (defense in depth over Landlock). */
static const struct cruor_nr_pair cruor_net_nrs[] = {
    {41, 198}, {42, 203}, {44, 206}, {45, 207}, {48, 210}, {49, 200},
    {50, 201}, {51, 204}, {52, 205}, {53, 199}, {54, 208}, {55, 209},
    {288, 242},
};

/* Installs a deny-by-default classic BPF filter (seccomp(2),
 * SECCOMP_SET_MODE_FILTER). Non-matching AUDIT_ARCH_* or any syscall outside
 * the allowlist is killed with SECCOMP_RET_KILL_PROCESS (SIGSYS, uncatchable).
 * // shortcut: ioctl(2) solo TCGETS/TIOCGWINSZ con argumento alto 0; subir si
 * el headless necesita más ioctls.
 * // shortcut: x32 ABI queda fuera por comparación exacta de nr; subir si se
 * compila un binario x32.
 */
static int64_t cruor_install_seccomp(uint64_t allow_network) {
    uint32_t base_n = 0, net_n = 0;
    for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_base_nrs); i++) {
        if (cruor_nr(cruor_base_nrs[i]) != CRUOR_NR_NONE) base_n++;
    }
    for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
        net_n++;
    }
    uint32_t allow_checks = base_n + (allow_network != 0u ? net_n : 0u);
    uint32_t net_checks = allow_network == 0u ? net_n : 0u;
    uint32_t check0 = 4u;
    uint32_t ioctl_check = check0 + allow_checks + net_checks;
    uint32_t ioctl_block = ioctl_check + 1u;
    uint32_t deny_idx = ioctl_block + 5u;
    uint32_t net_errno_idx = deny_idx + 1u;
    uint32_t allow_idx = net_errno_idx + (net_checks > 0u ? 1u : 0u);
    uint32_t total = allow_idx + 1u;
    if (total > CRUOR_BPF_MAX || allow_idx > 255u) return CRUOR_HARDEN_ERR_SECCOMP;

    struct sock_filter prog[CRUOR_BPF_MAX];
    uint32_t n = 0;
    /* Target-based JEQ emitter: avoids unspecified evaluation order between
     * `prog[n++]` and a jump offset computed from `n`. Target 0 = fall through. */
#define CRUOR_EQ_TO(k, on_true, on_false) do { \
    uint32_t at = n++; \
    uint8_t jt = (uint8_t)((on_true) != 0u ? (on_true) - (at + 1u) : 0u); \
    uint8_t jf = (uint8_t)((on_false) != 0u ? (on_false) - (at + 1u) : 0u); \
    prog[at] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (uint32_t)(k), jt, jf); \
} while (0)
    /* seccomp_data.arch / .nr from <linux/seccomp.h>; SECCOMP_RET_KILL_PROCESS
     * on arch mismatch (also rejects x32 via AUDIT_ARCH_* mismatch). */
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (uint32_t)offsetof(struct seccomp_data, arch));
    CRUOR_EQ_TO(CRUOR_SECCOMP_ARCH, 3u, 2u);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_KILL_PROCESS);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (uint32_t)offsetof(struct seccomp_data, nr));

    for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_base_nrs); i++) {
        uint32_t nr = cruor_nr(cruor_base_nrs[i]);
        if (nr == CRUOR_NR_NONE) continue;
        CRUOR_EQ_TO(nr, allow_idx, 0u);
    }
    if (allow_network != 0u) {
        for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), allow_idx, 0u);
        }
    } else {
        for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), net_errno_idx, 0u);
        }
    }
    /* ioctl(2): check the high half of args[2] is zero and the request is
     * read-only terminal/winsize (TCGETS/TIOCGWINSZ, asm-generic/ioctls.h). */
    CRUOR_EQ_TO(CRUOR_NR(16, 29), ioctl_block, 0u);
    uint32_t args2 = (uint32_t)offsetof(struct seccomp_data, args) + 2u * sizeof(uint64_t);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args2 + 4u);
    CRUOR_EQ_TO(0u, 0u, deny_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args2);
    CRUOR_EQ_TO((uint32_t)TCGETS, allow_idx, 0u);
    CRUOR_EQ_TO((uint32_t)TIOCGWINSZ, allow_idx, 0u);
#undef CRUOR_EQ_TO

    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_KILL_PROCESS);
    if (net_checks > 0u) {
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (uint32_t)EACCES);
    }
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_ALLOW);
    if (n != total) return CRUOR_HARDEN_ERR_SECCOMP;

    struct sock_fprog fp;
    memset(&fp, 0, sizeof fp);
    fp.len = (unsigned short)n;
    fp.filter = prog;
    unsigned long flags = 0;
#ifdef SECCOMP_FILTER_FLAG_TSYNC
    /* Sync to any existing threads (headless is single-threaded at apply time);
     * kernels < 3.17 reject TSYNC with EINVAL and fail closed. */
    flags = SECCOMP_FILTER_FLAG_TSYNC;
#endif
    /* no_new_privs is required by seccomp(2) without CAP_SYS_ADMIN. */
    return syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, flags, &fp) == 0
        ? CRUOR_HARDEN_OK : CRUOR_HARDEN_ERR_SECCOMP;
}
#endif /* __x86_64__ || __aarch64__ */

int64_t blood_cruor_sandbox_harden_process(
    uint64_t as_limit_bytes,
    uint64_t nofile_limit,
    uint64_t allow_network
) {
    /* // shortcut: RLIMIT_AS 2 GiB / mínimo 64 MiB, subir con P2.1 fuentes
     * vectoriales y documentos grandes (setrlimit(2) RLIMIT_AS). */
    uint64_t as_cap = as_limit_bytes == 0u ? CRUOR_SANDBOX_DEFAULT_AS_LIMIT : as_limit_bytes;
    uint64_t fd_cap = nofile_limit == 0u ? CRUOR_SANDBOX_DEFAULT_NOFILE_LIMIT : nofile_limit;
    if (as_cap < CRUOR_SANDBOX_MIN_AS_LIMIT || fd_cap < CRUOR_SANDBOX_MIN_NOFILE_LIMIT) {
        return CRUOR_HARDEN_ERR_INVALID_LIMIT;
    }
    /* Close the parent-death race: record ppid before PR_SET_PDEATHSIG and
     * verify afterwards (prctl(2) PR_SET_PDEATHSIG, SIGKILL). */
    pid_t parent = getppid();
    if (prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) != 0) return CRUOR_HARDEN_ERR_PRCTL;
    if (prctl(PR_SET_PDEATHSIG, SIGKILL, 0, 0, 0) != 0) return CRUOR_HARDEN_ERR_PRCTL;
    if (getppid() != parent) {
        kill(getpid(), SIGKILL);
        _exit(127);
    }
    struct rlimit lim;
    memset(&lim, 0, sizeof lim);
    lim.rlim_cur = (rlim_t)as_cap;
    lim.rlim_max = (rlim_t)as_cap;
    if (setrlimit(RLIMIT_AS, &lim) != 0) return CRUOR_HARDEN_ERR_RLIMIT;
    /* // shortcut: RLIMIT_NOFILE 256 / mínimo 64, subir con P0.7 proceso por
     * documento si un render abre más descriptores. */
    lim.rlim_cur = (rlim_t)fd_cap;
    lim.rlim_max = (rlim_t)fd_cap;
    if (setrlimit(RLIMIT_NOFILE, &lim) != 0) return CRUOR_HARDEN_ERR_RLIMIT;
    lim.rlim_cur = 0;
    lim.rlim_max = 0;
    if (setrlimit(RLIMIT_CORE, &lim) != 0) return CRUOR_HARDEN_ERR_RLIMIT;
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) return CRUOR_HARDEN_ERR_PRCTL;
#if defined(__x86_64__) || defined(__aarch64__)
    return cruor_install_seccomp(allow_network);
#else
    /* // shortcut: seccomp solo x86_64/aarch64, subir al añadir 32-bit/riscv64. */
    (void)allow_network;
    return CRUOR_HARDEN_ERR_ARCH;
#endif
}

/* Returns 1 (fs+net enforced), 2 (fs only), 0 (unavailable),
 * -1 (error), -2 (ABI < 4 cannot deny network), or -3..-7 (hardening error). */
int64_t blood_cruor_landlock_apply(uint64_t abi, const uint8_t *buf, uint64_t len, uint64_t allow_network) {
    long version = syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION);
    if (version <= 0) return 0;
    if (abi == 0 || abi > (uint64_t)version) abi = (uint64_t)version;

    int deny_net = (allow_network == 0);
    /* Fail closed before touching no_new_privs or installing any domain. */
    if (deny_net && abi < CRUOR_LANDLOCK_NET_ABI) return -2;

    uint64_t handled = access_for(1u, abi) | access_for(2u, abi);
    int ruleset = deny_net ? create_deny_net_ruleset(handled)
                           : create_fs_ruleset(handled);
    if (ruleset < 0) return -1;

    uint64_t pos = 0;
    int count = 0;
    while (pos < len) {
        uint8_t flags = buf[pos++];
        uint64_t start = pos;
        while (pos < len && buf[pos] != 0) pos++;
        if (pos >= len || pos == start) { close(ruleset); return -1; }
        char path[4096];
        uint64_t n = pos - start;
        if (n >= sizeof path) { close(ruleset); return -1; }
        memcpy(path, buf + start, (size_t)n);
        path[n] = '\0';
        pos++; /* NUL */
        /* O_NOFOLLOW: never grant a directory reached through a symlink, and
         * never follow a symlink placed at the path by another process. */
        int fd = open(path, O_PATH | O_NOFOLLOW | O_CLOEXEC);
        if (fd < 0) { close(ruleset); return -1; }
        struct landlock_path_beneath_attr pb;
        memset(&pb, 0, sizeof pb);
        pb.allowed_access = access_for(flags, abi) & handled;
        pb.parent_fd = fd;
        long rc = syscall(SYS_landlock_add_rule, ruleset, LANDLOCK_RULE_PATH_BENEATH, &pb, 0);
        close(fd);
        if (rc < 0) { close(ruleset); return -1; }
        count++;
    }
    if (count == 0) { close(ruleset); return -1; }
    // Landlock requires no_new_privs (or CAP_SYS_ADMIN) to restrict itself;
    // fail closed if the kernel refuses it instead of rendering unsandboxed.
    if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0) { close(ruleset); return -1; }
    long rc = syscall(SYS_landlock_restrict_self, ruleset, LANDLOCK_RESTRICT_SELF_CLOEXEC);
    close(ruleset);
    if (rc != 0) return -1;
    /* Hardening is installed last so seccomp never blocks the Landlock setup
     * syscalls; any failure is fail-closed with a distinct code. */
    int64_t hrc = blood_cruor_sandbox_harden_process(0, 0, allow_network);
    if (hrc != CRUOR_HARDEN_OK) return hrc + CRUOR_LANDLOCK_HARDEN_BASE;
    return deny_net ? 1 : 2;
}
#else
uint64_t blood_cruor_landlock_version(void) { return 0u; }
int64_t blood_cruor_landlock_apply(uint64_t abi, const uint8_t *buf, uint64_t len, uint64_t allow_network) {
    (void)abi; (void)buf; (void)len; (void)allow_network;
    return 0;
}
int64_t blood_cruor_sandbox_harden_process(uint64_t as_limit_bytes, uint64_t nofile_limit, uint64_t allow_network) {
    (void)as_limit_bytes; (void)nofile_limit; (void)allow_network;
    return CRUOR_HARDEN_ERR_ARCH;
}
#endif
