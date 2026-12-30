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
#include <sys/stat.h>
#include <linux/sched.h>
#include <sys/types.h>
#include "sandbox_linux.h"
#ifdef __linux__
#include <limits.h>
#include <poll.h>
#include <spawn.h>
#include <time.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/wait.h>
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
/* // shortcut: 5 s per 64 KiB chunk, raise for slow CI hosts. */
#define CRUOR_WORKER_SEND_TIMEOUT_MS 5000LL

#ifndef LANDLOCK_ACCESS_NET_BIND_TCP
/* Older <linux/landlock.h> predates ABI v4; use the kernel's ABI v4 values. */
#define LANDLOCK_ACCESS_NET_BIND_TCP (1ULL << 0)
#define LANDLOCK_ACCESS_NET_CONNECT_TCP (1ULL << 1)
#endif

#define CRUOR_LANDLOCK_SCOPE_ABI 6
#ifndef LANDLOCK_SCOPE_SIGNAL
#define LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET (1ULL << 0)
#define LANDLOCK_SCOPE_SIGNAL (1ULL << 1)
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

/* Local copy of struct landlock_ruleset_attr so that older headers still build;
 * the size passed to the kernel matches the ABI that introduced each field. */
struct cruor_landlock_ruleset_attr {
    uint64_t handled_access_fs;
    uint64_t handled_access_net; /* ABI v4 */
    uint64_t scoped;             /* ABI v6 */
};

/* deny_net: handled_access_net is set and no LANDLOCK_RULE_NET_PORT rule is
 * ever added. ABI v6+ also scopes signals and abstract AF_UNIX sockets to the
 * sandbox domain (Landlock "IPC scoping"). */
static int create_ruleset(uint64_t handled_access_fs, int deny_net, uint64_t abi) {
    struct cruor_landlock_ruleset_attr attr;
    memset(&attr, 0, sizeof attr);
    attr.handled_access_fs = handled_access_fs;
    size_t size = sizeof attr.handled_access_fs;
    if (deny_net) {
        attr.handled_access_net = LANDLOCK_ACCESS_NET_BIND_TCP | LANDLOCK_ACCESS_NET_CONNECT_TCP;
        size = offsetof(struct cruor_landlock_ruleset_attr, scoped);
    }
    if (abi >= CRUOR_LANDLOCK_SCOPE_ABI) {
        attr.scoped = LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET | LANDLOCK_SCOPE_SIGNAL;
        size = sizeof attr;
    }
    return (int)syscall(SYS_landlock_create_ruleset, &attr, size, 0);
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
#define CRUOR_BPF_MAX 160U

struct cruor_nr_pair { uint32_t x86; uint32_t arm; };

static uint32_t cruor_nr(struct cruor_nr_pair p) {
    return CRUOR_NR(p.x86, p.arm);
}

/* Syscall numbers from <asm/unistd_64.h> (x86_64) and
 * <asm-generic/unistd.h> (aarch64). Only what the headless renderer needs:
 * file I/O, memory, signals, clocks, entropy and process bookkeeping.
 * fork/vfork/clone/clone3/ptrace/unshare/execve/mount/kexec are absent.
 * kill/tgkill/prlimit64/fcntl/mmap/mprotect/socket are filtered by argument
 * below, not listed here.
 * // shortcut: allowlist headless-only, subir con P0.7 proceso por documento.
 */
static const struct cruor_nr_pair cruor_base_nrs[] = {
    {0, 63}, {1, 64}, {3, 57}, {7, CRUOR_NR_NONE}, {5, 80}, {8, 62},
    {11, 215}, {12, 214}, {13, 134}, {14, 135}, {15, 139}, {17, 67},
    {18, 68}, {19, 65}, {20, 66}, {24, 124}, {25, 216}, {28, 233},
    {32, 23}, {33, 24}, {35, 101}, {39, 172}, {44, 206}, {45, 207},
    {60, 93}, {63, 160}, {74, 82}, {75, 83}, {79, 17},
    {89, 78}, {95, 166},
    {96, 169}, {98, 165}, {99, 179}, {102, 174}, {104, 176}, {107, 175},
    {108, 177}, {110, 173}, {131, 132}, {137, 43}, {138, 44}, {157, 167},
    {158, CRUOR_NR_NONE}, {186, 178}, {202, 98}, {204, 123}, {217, 61},
    {218, 96}, {228, 113}, {229, 114}, {230, 115}, {231, 94}, {232, 22},
    {233, 21}, {257, 56}, {262, 79}, {264, 38}, {267, 78},
    {269, 48}, {270, 72}, {271, 73}, {273, 99}, {281, 22}, {291, 20},
    {292, 24}, {293, 59}, {316, 276}, {318, 278}, {332, 291},
    {334, 293}, {437, 437}, {439, 439},
};

/* Network syscalls: allowed as-is with allow_network != 0, rejected with
 * EACCES when the policy denies network (defense in depth over Landlock).
 * sendto/recvfrom stay in the base allowlist because glibc implements
 * send(2)/recv(2) with them for the inherited AF_UNIX worker socket; socket
 * creation is filtered by domain/type below, and connect, bind, listen, accept
 * and socketpair remain denied, so no new network channel can be opened. */
static const struct cruor_nr_pair cruor_net_nrs[] = {
    {42, 203}, {48, 210}, {49, 200},
    {50, 201}, {51, 204}, {52, 205}, {53, 199}, {54, 208}, {55, 209},
    {288, 242},
};

/* Only the network profile (allow_network != 0), as seen on real page loads:
 * sendmmsg and recvmsg (resolver and transport, with ioctl(FIONREAD)), eventfd2
 * and epoll_pwait2 (async runtime), fchmod, mkdir, mkdirat and unlink (HTTP cache;
 * aarch64 has only unlinkat). Without network they are not listed at all, so the renderer
 * is still killed.
 * The fetch thread pool also needs threads: clone(2) only with CLONE_THREAD
 * (a new process is killed); clone3 returns ENOSYS because its flags live in
 * memory the filter cannot read, and glibc then falls back to clone. */
static const struct cruor_nr_pair cruor_net_profile_nrs[] = {
    {307, 269}, {47, 212}, {290, 19}, {441, 441}, {91, 52}, {87, 35}, {258, 34}, {83, 34},
};

/* Installs a deny-by-default classic BPF filter (seccomp(2),
 * SECCOMP_SET_MODE_FILTER). Non-matching AUDIT_ARCH_* or any syscall outside
 * the allowlist is killed with SECCOMP_RET_KILL_PROCESS (SIGSYS, uncatchable).
 * kill/tgkill/prlimit64 only reach the sandboxed process itself and fcntl may
 * not hand signal ownership to another process; both fail with EPERM.
 * mmap/mprotect reject PROT_EXEC (the renderer is ahead-of-time compiled and
 * has no JIT); socket with network allows only AF_UNIX/AF_INET/AF_INET6
 * SOCK_STREAM/SOCK_DGRAM, while socket without network is already denied with
 * EACCES. Argument denials fail with EPERM.
 * // shortcut: ioctl(2) solo TCGETS/TIOCGWINSZ (petición en args[1]); subir si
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
    uint32_t extra_n = allow_network != 0u ? (uint32_t)CRUOR_NR_LEN(cruor_net_profile_nrs) : 0u;
    uint32_t fionread_n = allow_network != 0u ? 1u : 0u;
    uint32_t allow_checks = base_n + (allow_network != 0u ? net_n + extra_n : 0u);
    uint32_t net_checks = allow_network == 0u ? net_n + 1u : 0u; /* + socket */
    uint32_t check0 = 4u;
    uint32_t arg_check = check0 + allow_checks + net_checks;
    uint32_t prot_block = arg_check + 2u + (allow_network != 0u ? 1u : 0u);
    uint32_t socket_block = prot_block + 2u;
    /* kill, tgkill, prlimit64, fcntl, ioctl */
    uint32_t arg_chain = socket_block + (allow_network != 0u ? 8u : 0u);
    uint32_t thread_n = allow_network != 0u ? 2u : 0u; /* clone3, clone */
    uint32_t ioctl_block = arg_chain + 5u + thread_n;
    uint32_t pid_block = ioctl_block + 5u + fionread_n; /* 2: load pid, == self */
    uint32_t rlimit_block = pid_block + 2u;   /* 3: load pid, == 0 or self */
    uint32_t fcntl_block = rlimit_block + 3u; /* 3: load cmd, != F_SETOWN[_EX] */
    uint32_t clone_block = fcntl_block + 3u;  /* 2: load flags, CLONE_THREAD */
    uint32_t deny_idx = clone_block + thread_n;
    uint32_t eperm_idx = deny_idx + 1u;
    /* One more verdict: EACCES without network, ENOSYS (clone3) with it. */
    uint32_t errno_idx = eperm_idx + 1u;
    uint32_t allow_idx = errno_idx + 1u;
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
    uint32_t args0 = (uint32_t)offsetof(struct seccomp_data, args);
    uint32_t args1 = args0 + sizeof(uint64_t);

    for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_base_nrs); i++) {
        uint32_t nr = cruor_nr(cruor_base_nrs[i]);
        if (nr == CRUOR_NR_NONE) continue;
        CRUOR_EQ_TO(nr, allow_idx, 0u);
    }
    if (allow_network != 0u) {
        for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), allow_idx, 0u);
        }
        for (uint32_t i = 0; i < extra_n; i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_profile_nrs[i]), allow_idx, 0u);
        }
    } else {
        for (uint32_t i = 0; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), errno_idx, 0u);
        }
        /* With network denied, no socket of any domain/type can be created. */
        CRUOR_EQ_TO(CRUOR_NR(41, 198), errno_idx, 0u);
    }
    /* mmap(addr, len, prot, ...) and mprotect(addr, len, prot): args[2] holds
     * prot (PROT_EXEC = 0x4, asm-generic/mman-common.h). The Blood renderer is
     * ahead-of-time compiled and has no JIT, so executable mappings are denied. */
    CRUOR_EQ_TO(CRUOR_NR(9, 222), prot_block, 0u);
    CRUOR_EQ_TO(CRUOR_NR(10, 226), prot_block, allow_network != 0u ? 0u : arg_chain);
    if (allow_network != 0u) CRUOR_EQ_TO(CRUOR_NR(41, 198), socket_block, arg_chain);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS,
        args0 + 2u * sizeof(uint64_t));
    {
        uint32_t at = n++;
        prog[at] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, (uint32_t)PROT_EXEC,
            (uint8_t)(eperm_idx - (at + 1u)), (uint8_t)(allow_idx - (at + 1u)));
    }
    if (allow_network != 0u) {
        /* socket(domain, type, protocol): args[0] domain, args[1] type with
         * SOCK_NONBLOCK/SOCK_CLOEXEC flag bits. Only TCP/UDP/IPC sockets. */
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args0);
        CRUOR_EQ_TO(AF_UNIX, socket_block + 4u, 0u);
        CRUOR_EQ_TO(AF_INET, socket_block + 4u, 0u);
        CRUOR_EQ_TO(AF_INET6, socket_block + 4u, eperm_idx);
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1);
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_ALU | BPF_AND | BPF_K, 0x7FFU);
        CRUOR_EQ_TO(SOCK_STREAM, allow_idx, 0u);
        CRUOR_EQ_TO(SOCK_DGRAM, allow_idx, eperm_idx);
    }
    /* ioctl(fd, request, arg): only the request, args[1], with a zero high
     * half: read-only terminal/winsize (TCGETS/TIOCGWINSZ,
     * asm-generic/ioctls.h), plus FIONREAD with network. */
    uint32_t self = (uint32_t)getpid();
    CRUOR_EQ_TO(CRUOR_NR(62, 129), pid_block, 0u);
    CRUOR_EQ_TO(CRUOR_NR(234, 131), pid_block, 0u);
    CRUOR_EQ_TO(CRUOR_NR(302, 261), rlimit_block, 0u);
    CRUOR_EQ_TO(CRUOR_NR(72, 25), fcntl_block, 0u);
    if (thread_n != 0u) {
        CRUOR_EQ_TO(CRUOR_NR(435, 435), errno_idx, 0u);
        CRUOR_EQ_TO(CRUOR_NR(56, 220), clone_block, 0u);
    }
    /* Anything that is not ioctl(2) here is outside the allowlist. */
    CRUOR_EQ_TO(CRUOR_NR(16, 29), ioctl_block, deny_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1 + 4u);
    CRUOR_EQ_TO(0u, 0u, deny_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1);
    CRUOR_EQ_TO((uint32_t)TCGETS, allow_idx, 0u);
    if (fionread_n != 0u) {
        CRUOR_EQ_TO((uint32_t)FIONREAD, allow_idx, 0u);
    }
    CRUOR_EQ_TO((uint32_t)TIOCGWINSZ, allow_idx, deny_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args0);
    CRUOR_EQ_TO(self, allow_idx, eperm_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args0);
    CRUOR_EQ_TO(0u, allow_idx, 0u);
    CRUOR_EQ_TO(self, allow_idx, eperm_idx);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1);
    CRUOR_EQ_TO((uint32_t)F_SETOWN, eperm_idx, 0u);
    CRUOR_EQ_TO((uint32_t)F_SETOWN_EX, eperm_idx, allow_idx);
    if (thread_n != 0u) {
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args0);
        uint32_t at = n++;
        prog[at] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, (uint32_t)CLONE_THREAD,
            (uint8_t)(allow_idx - (at + 1u)), (uint8_t)(deny_idx - (at + 1u)));
    }
#undef CRUOR_EQ_TO

    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_KILL_PROCESS);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (uint32_t)EPERM);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K,
        SECCOMP_RET_ERRNO | (uint32_t)(thread_n != 0u ? ENOSYS : EACCES));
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
    int ruleset = create_ruleset(handled, deny_net, abi);
    if (ruleset < 0) return -1;

    int64_t pos = 0;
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
        /* A rule on a single file may only carry file rights (else EINVAL). */
        struct stat info;
        if (fstat(fd, &info) == 0 && !S_ISDIR(info.st_mode)) {
            uint64_t file_rights = LANDLOCK_ACCESS_FS_EXECUTE | LANDLOCK_ACCESS_FS_WRITE_FILE |
                                   LANDLOCK_ACCESS_FS_READ_FILE;
            if (abi >= 3) file_rights |= LANDLOCK_ACCESS_FS_TRUNCATE;
            pb.allowed_access &= file_rights;
        }
        long rc = syscall(SYS_landlock_add_rule, ruleset, LANDLOCK_RULE_PATH_BENEATH, &pb, 0);
        close(fd);
        if (rc < 0) { close(ruleset); return -1; }
    }
    /* `len == 0` installs a valid zero-rule domain: the Blood caller only
     * sends an empty buffer for an explicit deny-all-filesystem policy. */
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

/* --- WP P0.7d: per-document worker spawn + bounded IPC --------------------
 * Clean-room from POSIX.1-2017 and the Linux man-pages: posix_spawn(3),
 * posix_spawn_file_actions_add{dup2,close}(3), socketpair(2), fcntl(2),
 * send(2), recv(2), poll(2), clock_gettime(2), nanosleep(2), waitpid(2),
 * kill(2). No third-party source is used.
 *
 * The child receives a single AF_UNIX stream socket at CRUOR_WORKER_CHILD_FD
 * (3). Parent end has FD_CLOEXEC; child end is moved to fd 3 by dup2, which
 * clears FD_CLOEXEC there, and both original socketpair fds are closed in the
 * child. The parent never closes its end until worker_close. A failed spawn
 * closes both ends and destroys the file-actions object before returning.
 * send gives up after CRUOR_WORKER_SEND_TIMEOUT_MS so a peer that stops
 * reading cannot block the caller.
 * // shortcut: posix_spawn no instala PR_SET_PDEATHSIG (no hay pre-exec hook
 * POSIX); el proceso hijo debe llamar blood_cruor_sandbox_harden_process al
 * arrancar, subir con P0.7c cuando el arranque del worker lo invoque.
 */

static int64_t cruor_worker_now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return -1;
    return (int64_t)ts.tv_sec * 1000000000LL + (int64_t)ts.tv_nsec;
}

int64_t blood_cruor_spawn_worker(
    const char *exe,
    char *const argv[],
    char *const envp[],
    int *out_child_fd,
    int64_t *out_pid
) {
    if (out_child_fd != NULL) *out_child_fd = -1;
    if (out_pid != NULL) *out_pid = 0;
    if (exe == NULL || exe[0] == '\0' || argv == NULL || argv[0] == NULL
        || envp == NULL || out_child_fd == NULL || out_pid == NULL) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    int sv[2] = { -1, -1 };
    if (socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, sv) != 0) {
        return CRUOR_WORKER_ERR_SOCKET;
    }
    int parent_end = sv[0];
    int child_end = sv[1];
    /* dup2(n, n) is a no-op that does NOT clear FD_CLOEXEC, so move child_end
     * off the fixed fd first: dup2(child_end -> 3) then always clears it in
     * the child while our parent end keeps FD_CLOEXEC. */
    if (child_end == CRUOR_WORKER_CHILD_FD) {
        int moved = fcntl(child_end, F_DUPFD_CLOEXEC, CRUOR_WORKER_CHILD_FD + 1);
        close(child_end);
        if (moved < 0) {
            close(parent_end);
            return CRUOR_WORKER_ERR_FCNTL;
        }
        child_end = moved;
    }
    /* Defense in depth for kernels without SOCK_CLOEXEC: never leak the
     * parent end across exec. */
    int fd_flags = fcntl(parent_end, F_GETFD);
    if (fd_flags < 0 || fcntl(parent_end, F_SETFD, fd_flags | FD_CLOEXEC) != 0) {
        close(parent_end);
        close(child_end);
        return CRUOR_WORKER_ERR_FCNTL;
    }
    posix_spawn_file_actions_t fa;
    int rc = posix_spawn_file_actions_init(&fa);
    if (rc != 0) {
        close(parent_end);
        close(child_end);
        return CRUOR_WORKER_ERR_ACTIONS;
    }
    /* dup2 clears FD_CLOEXEC on CRUOR_WORKER_CHILD_FD in the child. If
     * parent_end == 3, dup2(child_end -> 3) replaces it before any close
     * action, so closing parent_end again would kill the child's IPC fd. */
    rc = posix_spawn_file_actions_adddup2(&fa, child_end, CRUOR_WORKER_CHILD_FD);
    if (rc == 0 && child_end != CRUOR_WORKER_CHILD_FD) {
        rc = posix_spawn_file_actions_addclose(&fa, child_end);
    }
    if (rc == 0 && parent_end != CRUOR_WORKER_CHILD_FD) {
        rc = posix_spawn_file_actions_addclose(&fa, parent_end);
    }
    /* Everything above the IPC socket (GPU, Wayland, files, sockets opened by
     * the parent without FD_CLOEXEC) is closed before exec (glibc 2.34+). */
    if (rc == 0) {
        rc = posix_spawn_file_actions_addclosefrom_np(&fa, CRUOR_WORKER_CHILD_FD + 1);
    }
    pid_t spawned = 0;
    int actions_done = 0;
    if (rc == 0) {
        actions_done = 1;
        rc = posix_spawn(&spawned, exe, &fa, NULL, argv, envp);
    }
    posix_spawn_file_actions_destroy(&fa);
    close(child_end);
    if (rc != 0) {
        close(parent_end);
        return actions_done ? CRUOR_WORKER_ERR_SPAWN : CRUOR_WORKER_ERR_ACTIONS;
    }
    *out_child_fd = parent_end;
    *out_pid = (int64_t)spawned;
    return CRUOR_WORKER_OK;
}

int64_t blood_cruor_worker_send(int send_fd, const uint8_t *buf, int64_t len) {
    if (send_fd < 0 || len < 0 || len > CRUOR_WORKER_MAX_MSG
        || (len > 0 && buf == NULL)) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    int64_t sent = 0;
    int64_t start_ns = cruor_worker_now_ns();
    if (start_ns < 0) return CRUOR_WORKER_ERR_IO;
    int64_t end_ns = start_ns + CRUOR_WORKER_SEND_TIMEOUT_MS * 1000000LL;
    while (sent < len) {
        int64_t now_ns = cruor_worker_now_ns();
        if (now_ns < 0) return CRUOR_WORKER_ERR_IO;
        if (now_ns >= end_ns) return CRUOR_WORKER_ERR_TIMEOUT;
        struct pollfd pfd = { .fd = send_fd, .events = POLLOUT };
        int pr = poll(&pfd, 1, (int)((end_ns - now_ns) / 1000000LL) + 1);
        if (pr < 0 && errno != EINTR) return CRUOR_WORKER_ERR_IO;
        if (pr <= 0) continue;
        ssize_t n = send(send_fd, buf + sent, (size_t)(len - sent), MSG_NOSIGNAL | MSG_DONTWAIT);
        if (n > 0) { sent += (int64_t)n; continue; }
        if (n == 0) return CRUOR_WORKER_ERR_CLOSED;
        if (errno == EINTR || errno == EAGAIN || errno == EWOULDBLOCK) continue;
        if (errno == EPIPE || errno == ECONNRESET) return CRUOR_WORKER_ERR_CLOSED;
        return CRUOR_WORKER_ERR_IO;
    }
    return sent;
}

int64_t blood_cruor_worker_recv(int recv_fd, uint8_t *out, int64_t cap, int64_t timeout_ms) {
    if (recv_fd < 0 || cap < 0 || cap > CRUOR_WORKER_MAX_MSG || timeout_ms < 0
        || (cap > 0 && out == NULL)) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    if (cap == 0) return 0;
    int64_t start_ns = cruor_worker_now_ns();
    if (start_ns < 0 || timeout_ms > (INT64_MAX - start_ns) / 1000000LL) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    int64_t end_ns = start_ns + timeout_ms * 1000000LL;
    for (;;) {
        int64_t now_ns = cruor_worker_now_ns();
        if (now_ns < 0) return CRUOR_WORKER_ERR_IO;
        int64_t rem_ns = end_ns - now_ns;
        if (rem_ns <= 0 && timeout_ms > 0) return CRUOR_WORKER_ERR_TIMEOUT;
        int ms = 0;
        if (timeout_ms > 0) {
            ms = (int)((rem_ns + 999999LL) / 1000000LL);
            if (ms < 1) ms = 1;
            if (ms > 1000) ms = 1000;
        }
        struct pollfd pfd;
        memset(&pfd, 0, sizeof pfd);
        pfd.fd = recv_fd;
        pfd.events = POLLIN;
        int pr = poll(&pfd, 1, ms);
        if (pr < 0) {
            if (errno == EINTR) continue;
            return CRUOR_WORKER_ERR_IO;
        }
        if (pr == 0) {
            /* A poll slice expiring before the real deadline must keep
             * waiting; only timeout_ms == 0 returns immediately. */
            if (timeout_ms == 0) return CRUOR_WORKER_ERR_TIMEOUT;
            continue;
        }
        if ((pfd.revents & POLLIN) == 0) {
            if ((pfd.revents & POLLNVAL) != 0) return CRUOR_WORKER_ERR_INVALID;
            return CRUOR_WORKER_ERR_CLOSED;
        }
        ssize_t n = recv(recv_fd, out, (size_t)cap, MSG_NOSIGNAL);
        if (n > 0) return (int64_t)n;
        if (n == 0) return CRUOR_WORKER_ERR_CLOSED;
        if (errno == EINTR) continue;
        if (errno == EAGAIN || errno == EWOULDBLOCK) {
            if (timeout_ms == 0) return CRUOR_WORKER_ERR_TIMEOUT;
            continue;
        }
        return CRUOR_WORKER_ERR_IO;
    }
}

int64_t blood_cruor_worker_close(int close_fd) {
    if (close_fd < 0) return CRUOR_WORKER_ERR_INVALID;
    return close(close_fd) == 0 ? CRUOR_WORKER_OK : CRUOR_WORKER_ERR_IO;
}

int64_t blood_cruor_worker_wait(int wait_pid, int64_t timeout_ms) {
    if (wait_pid <= 0 || timeout_ms < 0) { errno = EINVAL; return -1; }
    int64_t start_ns = cruor_worker_now_ns();
    if (start_ns < 0 || timeout_ms > (INT64_MAX - start_ns) / 1000000LL) {
        errno = EINVAL;
        return -1;
    }
    int64_t end_ns = start_ns + timeout_ms * 1000000LL;
    for (;;) {
        int status = 0;
        pid_t r = waitpid((pid_t)wait_pid, &status, WNOHANG);
        if (r == (pid_t)wait_pid) {
            if (WIFEXITED(status)) return (int64_t)WEXITSTATUS(status) + 1;
            if (WIFSIGNALED(status)) {
                return CRUOR_WORKER_WAIT_SIGNAL_BASE + (int64_t)WTERMSIG(status);
            }
            errno = ECHILD;
            return -1;
        }
        if (r < 0) {
            if (errno == EINTR) continue;
            return -1;
        }
        if (timeout_ms == 0) return CRUOR_WORKER_OK; /* alive */
        int64_t now_ns = cruor_worker_now_ns();
        if (now_ns < 0) { errno = EIO; return -1; }
        int64_t rem_ns = end_ns - now_ns;
        if (rem_ns <= 0) return CRUOR_WORKER_OK; /* alive */
        int64_t step_ns = rem_ns < 2000000LL ? rem_ns : 2000000LL;
        struct timespec req;
        memset(&req, 0, sizeof req);
        req.tv_sec = (time_t)(step_ns / 1000000000LL);
        req.tv_nsec = (long)(step_ns % 1000000000LL);
        nanosleep(&req, NULL);
    }
}

int64_t blood_cruor_worker_kill(int kill_pid, int sig) {
    if (kill_pid <= 0 || sig < 0) return CRUOR_WORKER_ERR_INVALID;
    return kill((pid_t)kill_pid, sig) == 0 ? CRUOR_WORKER_OK : CRUOR_WORKER_ERR_IO;
}

/* Splits a packed [NUL][NUL]-terminated vector of C strings without heap
 * allocation. The returned pointers alias `buf`, which stays alive for the
 * duration of the outer FFI call. */
static int cruor_split_cstrs(
    const uint8_t *buf,
    size_t len,
    char **out,
    uint32_t cap,
    uint32_t *count,
    int allow_empty
) {
    if (buf == NULL) {
        if (len == 0u && allow_empty) { *count = 0U; return 1; }
        return 0;
    }
    size_t pos = 0u;
    uint32_t n = 0U;
    while (pos < len) {
        size_t end = pos;
        while (end < len && buf[end] != 0) end++;
        if (end >= len) return 0; /* unterminated string */
        if (end == pos) {
            /* Empty string is the vector terminator: must be the final byte. */
            if (pos + 1u != len) return 0;
            break;
        }
        if (n >= cap) return 0;
        out[n++] = (char *)(buf + pos);
        pos = end + 1u;
    }
    if (n == 0U && !allow_empty) return 0;
    *count = n;
    return 1;
}

int64_t blood_cruor_worker_spawn_ffi(
    const uint8_t *exe_ptr, size_t exe_len,
    const uint8_t *argv_ptr, size_t argv_len,
    const uint8_t *env_ptr, size_t env_len,
    int32_t *out_fd_ptr, size_t out_fd_len,
    int64_t *out_pid_ptr, size_t out_pid_len
) {
    if (out_fd_ptr != NULL && out_fd_len >= 1u) out_fd_ptr[0] = -1;
    if (out_pid_ptr != NULL && out_pid_len >= 1u) out_pid_ptr[0] = 0;
    if (exe_ptr == NULL || exe_len == 0u || exe_len > (size_t)CRUOR_WORKER_EXE_MAX
        || out_fd_ptr == NULL || out_fd_len < 1u
        || out_pid_ptr == NULL || out_pid_len < 1u) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    char exe[CRUOR_WORKER_EXE_MAX + 1u];
    for (size_t i = 0u; i < exe_len; i++) {
        if (exe_ptr[i] == 0) return CRUOR_WORKER_ERR_INVALID;
        exe[i] = (char)exe_ptr[i];
    }
    exe[exe_len] = '\0';
    char *argv[CRUOR_WORKER_MAX_ARGS + 1u];
    char *envp[CRUOR_WORKER_MAX_ENV + 1u];
    uint32_t argc = 0U;
    uint32_t envc = 0U;
    if (!cruor_split_cstrs(argv_ptr, argv_len, argv, CRUOR_WORKER_MAX_ARGS, &argc, 0)
        || !cruor_split_cstrs(env_ptr, env_len, envp, CRUOR_WORKER_MAX_ENV, &envc, 1)) {
        return CRUOR_WORKER_ERR_INVALID;
    }
    argv[argc] = NULL;
    envp[envc] = NULL;
    int fd = -1;
    int64_t pid = 0;
    int64_t rc = blood_cruor_spawn_worker(exe, argv, envp, &fd, &pid);
    out_fd_ptr[0] = (int32_t)fd;
    out_pid_ptr[0] = pid;
    return rc;
}

int64_t blood_cruor_worker_send_ffi(int32_t fd, const uint8_t *buf, size_t len) {
    if (len > (size_t)CRUOR_WORKER_MAX_MSG) return CRUOR_WORKER_ERR_INVALID;
    return blood_cruor_worker_send((int)fd, buf, (int64_t)len);
}

int64_t blood_cruor_worker_recv_ffi(int32_t fd, uint8_t *out, size_t cap, int64_t timeout_ms) {
    if (cap > (size_t)CRUOR_WORKER_MAX_MSG) return CRUOR_WORKER_ERR_INVALID;
    return blood_cruor_worker_recv((int)fd, out, (int64_t)cap, timeout_ms);
}

int64_t blood_cruor_worker_close_ffi(int32_t fd) {
    return blood_cruor_worker_close((int)fd);
}

int64_t blood_cruor_worker_wait_ffi(int64_t pid, int64_t timeout_ms) {
    if (pid <= 0 || pid > (int64_t)INT_MAX) { errno = EINVAL; return -1; }
    return blood_cruor_worker_wait((int)pid, timeout_ms);
}

int64_t blood_cruor_worker_kill_ffi(int64_t pid, int32_t sig) {
    if (pid <= 0 || pid > (int64_t)INT_MAX) return CRUOR_WORKER_ERR_INVALID;
    return blood_cruor_worker_kill((int)pid, (int)sig);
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
int64_t blood_cruor_spawn_worker(const char *exe, char *const argv[], char *const envp[], int *out_child_fd, int64_t *out_pid) {
    (void)exe; (void)argv; (void)envp;
    if (out_child_fd != NULL) *out_child_fd = -1;
    if (out_pid != NULL) *out_pid = 0;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_send(int fd, const uint8_t *buf, int64_t len) {
    (void)fd; (void)buf; (void)len;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_recv(int fd, uint8_t *out, int64_t cap, int64_t timeout_ms) {
    (void)fd; (void)out; (void)cap; (void)timeout_ms;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_close(int fd) {
    (void)fd;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_wait(int pid, int64_t timeout_ms) {
    (void)pid; (void)timeout_ms;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_kill(int pid, int sig) {
    (void)pid; (void)sig;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_spawn_ffi(const uint8_t *exe_ptr, size_t exe_len,
    const uint8_t *argv_ptr, size_t argv_len, const uint8_t *env_ptr, size_t env_len,
    int32_t *out_fd_ptr, size_t out_fd_len, int64_t *out_pid_ptr, size_t out_pid_len) {
    (void)exe_ptr; (void)exe_len; (void)argv_ptr; (void)argv_len; (void)env_ptr; (void)env_len;
    if (out_fd_ptr != NULL && out_fd_len >= 1u) out_fd_ptr[0] = -1;
    if (out_pid_ptr != NULL && out_pid_len >= 1u) out_pid_ptr[0] = 0;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_send_ffi(int32_t fd, const uint8_t *buf, size_t len) {
    (void)fd; (void)buf; (void)len;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_recv_ffi(int32_t fd, uint8_t *out, size_t cap, int64_t timeout_ms) {
    (void)fd; (void)out; (void)cap; (void)timeout_ms;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_close_ffi(int32_t fd) {
    (void)fd;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_wait_ffi(int64_t pid, int64_t timeout_ms) {
    (void)pid; (void)timeout_ms;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
int64_t blood_cruor_worker_kill_ffi(int64_t pid, int32_t sig) {
    (void)pid; (void)sig;
    return CRUOR_WORKER_ERR_UNSUPPORTED;
}
#endif
