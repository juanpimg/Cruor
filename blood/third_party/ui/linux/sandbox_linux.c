/* Landlock FFI backend for Cruor's renderer sandbox (#33, WP P0.1).
 *
 * `blood_cruor_landlock_version` reports the kernel Landlock ABI version (0 if
 * unavailable). `blood_cruor_landlock_apply` installs a deny-by-default
 * Landlock domain on the calling thread/process using only the explicitly
 * granted paths; everything else becomes unreadable/unwritable.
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
 * connect(2) are denied by default. When `allow_network != 0`,
 * `handled_access_net` stays 0 and network is unrestricted. When network denial
 * is requested on ABI < 4, the kernel cannot confine TCP, so the backend
 * returns -2 and refuses to install a partial domain (fail closed).
 *
 * Return codes:
 *   1  filesystem + network enforced (deny network, ABI >= 4)
 *   2  filesystem enforced only (network unrestricted by policy)
 *   0  Landlock unavailable
 *  -1  ruleset/policy error
 *  -2  network denial requested but kernel ABI < 4 (fail closed)
 */
#define _GNU_SOURCE
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/prctl.h>
#include <linux/landlock.h>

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

/* Returns 1 (fs+net enforced), 2 (fs only), 0 (unavailable),
 * -1 (error) or -2 (ABI < 4 cannot deny network). */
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
    return rc == 0 ? (deny_net ? 1 : 2) : -1;
}
