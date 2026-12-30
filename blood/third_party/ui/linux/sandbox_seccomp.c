/* Deny-by-default seccomp-BPF filter and SIGSYS logger for Cruor's Linux
 * renderer (#33, WP P0.5). Split from sandbox_linux.c so each C translation
 * unit stays auditable and below 500 lines.
 *
 * Argument filters: kill/tgkill/prlimit64/fcntl stay on the calling process,
 * mmap/mprotect reject PROT_EXEC, ioctl accepts only read-only terminal/
 * winsize requests (FIONREAD only with network), socket accepts only
 * AF_UNIX/AF_INET/AF_INET6 SOCK_STREAM/SOCK_DGRAM with network, clone accepts
 * only CLONE_THREAD with network, and fchmod accepts only mode 0600 in the
 * headless renderer profile (needed by std.os.replace_file when overwriting an
 * existing PNG). Net profile extras are never present in headless.
 *
 * Every syscall outside the profile's allowlist (and every argument-filtered
 * syscall used against another process) traps with SIGSYS. The SIGSYS handler
 * writes only "sandbox: seccomp denied syscall=<nr>\n" to stderr - never any
 * page data - and re-raises SIGSYS with its default disposition so the process
 * still dies by signal 31 and the kernel audit record keeps the syscall number.
 * Linux seccomp(2), SECCOMP_SET_MODE_FILTER / SECCOMP_RET_TRAP; POSIX sigaction(2).
 */
#define _GNU_SOURCE
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <unistd.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include "sandbox_linux.h"

#if defined(__linux__) && (defined(__x86_64__) || defined(__aarch64__))
#include <netinet/in.h>
#include <sys/socket.h>
#include <linux/seccomp.h>
#include <linux/filter.h>
#include <linux/audit.h>
#include <linux/sched.h>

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
#ifndef SECCOMP_RET_TRAP
#define SECCOMP_RET_TRAP 0x00030000U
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
#ifndef PROT_EXEC
#define PROT_EXEC 0x4U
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
/* std.os.replace_file stages overwrites at 0600 and preserves an existing
 * regular target's mode via fchmod(2). Only owner rw is permitted here: a
 * sandboxed page can never widen a file to group/world access. */
#define CRUOR_FCHMOD_MODE 0600U

struct cruor_nr_pair { uint32_t x86; uint32_t arm; };

static uint32_t cruor_nr(struct cruor_nr_pair p) {
    return CRUOR_NR(p.x86, p.arm);
}

/* Syscall numbers from <asm/unistd_64.h> (x86_64) and
 * <asm-generic/unistd.h> (aarch64). Only what the headless renderer needs:
 * file I/O, memory, signals, clocks, entropy and process bookkeeping.
 * fork/vfork/clone/clone3/ptrace/unshare/execve/mount/kexec are absent.
 * kill/tgkill/prlimit64/fcntl/mmap/mprotect/socket/fchmod are filtered by
 * argument below, not listed here.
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
 * and epoll_pwait2 (async runtime), mkdir, mkdirat and unlink (HTTP cache;
 * aarch64 has only unlinkat). Without network they are not listed at all, so
 * the renderer is still killed. fchmod is deliberately NOT here: it belongs
 * only to the headless renderer profile (mode 0600).
 * The fetch thread pool also needs threads: clone(2) only with CLONE_THREAD
 * (a new process is killed); clone3 returns ENOSYS because its flags live in
 * memory the filter cannot read, and glibc then falls back to clone. */
static const struct cruor_nr_pair cruor_net_profile_nrs[] = {
    {307, 269}, {47, 212}, {290, 19}, {441, 441}, {87, 35}, {258, 34}, {83, 34},
};

/* Async-signal-safe: only the syscall number, no memory from the page. */
static void cruor_sigsys_handler(int sig, siginfo_t *info, void *uctx) {
    (void)sig;
    (void)uctx;
    static const char prefix[] = "sandbox: seccomp denied syscall=";
    char buf[sizeof(prefix) + 24u];
    size_t pos = 0u;
    for (size_t i = 0u; i < sizeof(prefix) - 1u; i++) buf[pos++] = prefix[i];
    unsigned long nr = info != NULL ? (unsigned long)info->si_syscall : 0UL;
    char digits[24];
    size_t nd = 0u;
    if (nr == 0UL) digits[nd++] = '0';
    while (nr > 0UL) {
        digits[nd++] = (char)('0' + (unsigned)(nr % 10UL));
        nr /= 10UL;
    }
    while (nd > 0u) buf[pos++] = digits[--nd];
    buf[pos++] = '\n';
    ssize_t ignored = write(2, buf, pos);
    (void)ignored;
    struct sigaction dfl;
    memset(&dfl, 0, sizeof dfl);
    dfl.sa_handler = SIG_DFL;
    sigemptyset(&dfl.sa_mask);
    sigaction(SIGSYS, &dfl, NULL);
    kill(getpid(), SIGSYS);
    _exit(128 + SIGSYS);
}

/* Installs a deny-by-default classic BPF filter (seccomp(2),
 * SECCOMP_SET_MODE_FILTER). Non-matching AUDIT_ARCH_* or any syscall outside
 * the allowlist traps with SIGSYS and is logged by cruor_sigsys_handler.
 * mmap/mprotect reject PROT_EXEC (the renderer is ahead-of-time compiled and
 * has no JIT); socket with network allows only AF_UNIX/AF_INET/AF_INET6
 * SOCK_STREAM/SOCK_DGRAM; argument denials fail with EPERM.
 * // shortcut: ioctl(2) solo TCGETS/TIOCGWINSZ (petición en args[1]), más
 * FIONREAD con red; subir si el headless necesita más ioctls.
 * // shortcut: fchmod(2) solo modo 0600 en el perfil headless; archivos
 * preexistentes con otros permisos se rechazan con EPERM, subir si se permite
 * preservar modos ajenos.
 * // shortcut: x32 ABI queda fuera por comparación exacta de nr; subir si se
 * compila un binario x32.
 */
int64_t blood_cruor_install_sandbox_seccomp(uint64_t allow_network) {
    uint32_t base_n = 0u, net_n = 0u;
    for (uint32_t i = 0u; i < CRUOR_NR_LEN(cruor_base_nrs); i++) {
        if (cruor_nr(cruor_base_nrs[i]) != CRUOR_NR_NONE) base_n++;
    }
    for (uint32_t i = 0u; i < CRUOR_NR_LEN(cruor_net_nrs); i++) net_n++;
    uint32_t extra_n = allow_network != 0u ? (uint32_t)CRUOR_NR_LEN(cruor_net_profile_nrs) : 0u;
    uint32_t fchmod_n = allow_network == 0u ? 1u : 0u;
    uint32_t fionread_n = allow_network != 0u ? 1u : 0u;
    uint32_t allow_checks = base_n + (allow_network != 0u ? net_n + extra_n : 0u) + fchmod_n;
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
    uint32_t fchmod_block = fcntl_block + 3u; /* 4: high half 0, mode == 0600 */
    uint32_t fchmod_mode = fchmod_block + 2u;
    uint32_t clone_block = fcntl_block + 3u + 4u * fchmod_n;
    uint32_t deny_idx = clone_block + thread_n;
    uint32_t eperm_idx = deny_idx + 1u;
    /* One more verdict: EACCES without network, ENOSYS (clone3) with it. */
    uint32_t errno_idx = eperm_idx + 1u;
    uint32_t allow_idx = errno_idx + 1u;
    uint32_t total = allow_idx + 1u;
    if (total > CRUOR_BPF_MAX || allow_idx > 255u) return CRUOR_HARDEN_ERR_SECCOMP;

    struct sock_filter prog[CRUOR_BPF_MAX];
    uint32_t n = 0u;
    /* Target-based JEQ emitter: avoids unspecified evaluation order between
     * `prog[n++]` and a jump offset computed from `n`. Target 0 = fall through. */
#define CRUOR_EQ_TO(k, on_true, on_false) do { \
    uint32_t at = n++; \
    uint8_t jt = (uint8_t)((on_true) != 0u ? (on_true) - (at + 1u) : 0u); \
    uint8_t jf = (uint8_t)((on_false) != 0u ? (on_false) - (at + 1u) : 0u); \
    prog[at] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (uint32_t)(k), jt, jf); \
} while (0)
    /* seccomp_data.arch / .nr from <linux/seccomp.h>; arch mismatch
     * (also rejects x32 via AUDIT_ARCH_*) traps and is logged. */
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (uint32_t)offsetof(struct seccomp_data, arch));
    CRUOR_EQ_TO(CRUOR_SECCOMP_ARCH, 3u, 2u);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_TRAP);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, (uint32_t)offsetof(struct seccomp_data, nr));
    uint32_t args0 = (uint32_t)offsetof(struct seccomp_data, args);
    uint32_t args1 = args0 + sizeof(uint64_t);

    for (uint32_t i = 0u; i < CRUOR_NR_LEN(cruor_base_nrs); i++) {
        uint32_t nr = cruor_nr(cruor_base_nrs[i]);
        if (nr == CRUOR_NR_NONE) continue;
        CRUOR_EQ_TO(nr, allow_idx, 0u);
    }
    if (allow_network != 0u) {
        for (uint32_t i = 0u; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), allow_idx, 0u);
        }
        for (uint32_t i = 0u; i < extra_n; i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_profile_nrs[i]), allow_idx, 0u);
        }
    } else {
        for (uint32_t i = 0u; i < CRUOR_NR_LEN(cruor_net_nrs); i++) {
            CRUOR_EQ_TO(cruor_nr(cruor_net_nrs[i]), errno_idx, 0u);
        }
        /* With network denied, no socket of any domain/type can be created. */
        CRUOR_EQ_TO(CRUOR_NR(41, 198), errno_idx, 0u);
        /* Headless-only fchmod (mode 0600) for atomic PNG overwrite. */
        CRUOR_EQ_TO(CRUOR_NR(91, 52), fchmod_block, 0u);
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
     * half: read-only terminal/winsize (TCGETS/TIOCGWINSZ, ioctls.h), plus
     * FIONREAD with network. */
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
    if (fchmod_n != 0u) {
        /* fchmod(fd, mode): high half of mode zero and exactly 0600. */
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1 + 4u);
        CRUOR_EQ_TO(0u, fchmod_mode, eperm_idx);
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args1);
        CRUOR_EQ_TO(CRUOR_FCHMOD_MODE, allow_idx, eperm_idx);
    }
    if (thread_n != 0u) {
        prog[n++] = (struct sock_filter)BPF_STMT(BPF_LD | BPF_W | BPF_ABS, args0);
        uint32_t at = n++;
        prog[at] = (struct sock_filter)BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, (uint32_t)CLONE_THREAD,
            (uint8_t)(allow_idx - (at + 1u)), (uint8_t)(deny_idx - (at + 1u)));
    }
#undef CRUOR_EQ_TO

    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_TRAP);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (uint32_t)EPERM);
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K,
        SECCOMP_RET_ERRNO | (uint32_t)(thread_n != 0u ? ENOSYS : EACCES));
    prog[n++] = (struct sock_filter)BPF_STMT(BPF_RET | BPF_K, (uint32_t)SECCOMP_RET_ALLOW);
    if (n != total) return CRUOR_HARDEN_ERR_SECCOMP;

    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = cruor_sigsys_handler;
    sa.sa_flags = SA_SIGINFO | SA_NODEFER;
    sigemptyset(&sa.sa_mask);
    /* Fail closed: no seccomp filter without a working SIGSYS logger. */
    if (sigaction(SIGSYS, &sa, NULL) != 0) return CRUOR_HARDEN_ERR_SECCOMP;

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
#else
int64_t blood_cruor_install_sandbox_seccomp(uint64_t allow_network) {
    (void)allow_network;
    return CRUOR_HARDEN_ERR_ARCH;
}
#endif
