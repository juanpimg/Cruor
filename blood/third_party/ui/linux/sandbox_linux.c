/* Landlock FFI backend for Cruor's renderer sandbox (#33).
 *
 * `blood_cruor_landlock_version` reports the kernel Landlock ABI version (0 if
 * unavailable). `blood_cruor_landlock_apply` installs a deny-by-default
 * filesystem Landlock domain on the calling thread/process using only the
 * explicitly granted paths; everything else becomes unreadable/unwritable.
 *
 * Buffer format: a sequence of records [flags:u8][path:NUL], flags bit 0 =
 * writable, bit 1 = executable, otherwise read-only. The caller passes paths
 * from SandboxPolicy (exact read-only document files + the writable scratch
 * directory). Network is denied at the Blood capability layer (Landlock has no
 * network rules), so `allow_network` is kept for ABI symmetry and ignored.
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

/* Returns 1 on enforcement, 0 when Landlock is unavailable, -1 on error. */
int64_t blood_cruor_landlock_apply(uint64_t abi, const uint8_t *buf, uint64_t len, uint64_t allow_network) {
    (void)allow_network;
    long version = syscall(SYS_landlock_create_ruleset, NULL, 0, LANDLOCK_CREATE_RULESET_VERSION);
    if (version <= 0) return 0;
    if (abi == 0 || abi > (uint64_t)version) abi = (uint64_t)version;

    uint64_t handled = access_for(1u, abi) | access_for(2u, abi);
    struct landlock_ruleset_attr attr;
    memset(&attr, 0, sizeof attr);
    attr.handled_access_fs = handled;
    int ruleset = (int)syscall(SYS_landlock_create_ruleset, &attr, sizeof attr, 0);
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
    return rc == 0 ? 1 : -1;
}
