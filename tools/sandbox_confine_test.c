/* Real-process checks for the renderer sandbox backend. Build and run:
 *   clang -I blood/third_party/ui/linux tools/sandbox_confine_test.c -o /tmp/sct && /tmp/sct
 */
#include "../blood/third_party/ui/linux/sandbox_linux.c"
#include <stdio.h>
#include <stdlib.h>

static int failures = 0;
#define CHECK(cond, name) do { \
    int ok_ = (cond); \
    printf("%s %s\n", ok_ ? "ok  " : "FAIL", name); \
    if (!ok_) failures++; \
} while (0)

/* Runs `fn(victim)` in a forked child; returns its wait status. */
static int in_child(int (*fn)(pid_t), pid_t victim) {
    fflush(stdout);
    pid_t p = fork();
    if (p == 0) _exit(fn(victim));
    int st = 0;
    waitpid(p, &st, 0);
    return st;
}

static int sandbox(void) {
    return blood_cruor_landlock_apply(0, (const uint8_t *)"", 0, 0) == 1;
}

static int denied(long rc) { return rc == -1 && errno == EPERM; }

static int signals_others(pid_t victim) {
    if (!sandbox()) return 100;
    int bits = 0;
    struct rlimit lim;
    if (!denied(syscall(SYS_kill, victim, 0))) bits |= 1;
    if (!denied(syscall(SYS_tgkill, victim, victim, 0))) bits |= 2;
    if (!denied(syscall(SYS_prlimit64, victim, RLIMIT_NOFILE, NULL, &lim))) bits |= 4;
    if (!denied(syscall(SYS_fcntl, 2, F_SETOWN, victim))) bits |= 8;
    return bits;
}

static int self_use(pid_t victim) {
    (void)victim;
    if (!sandbox()) return 100;
    struct rlimit lim;
    if (syscall(SYS_kill, getpid(), 0) != 0) return 1;
    if (syscall(SYS_tgkill, getpid(), syscall(SYS_gettid), 0) != 0) return 2;
    if (syscall(SYS_prlimit64, 0, RLIMIT_NOFILE, NULL, &lim) != 0) return 3;
    if (fcntl(2, F_GETFD) < 0) return 4;
    return 0;
}

/* getsid(2) is not allowlisted: a TCGETS third argument must not admit it. */
static int ioctl_fallthrough(pid_t victim) {
    (void)victim;
    if (!sandbox()) return 100;
    syscall(SYS_getsid, 0, 0, TCGETS);
    return 1;
}

/* Landlock domain alone (no seccomp): the signal scope must hold by itself. */
static int landlock_scope_only(pid_t victim) {
    uint64_t abi = blood_cruor_landlock_version();
    if (abi < 6) return 0;
    int ruleset = create_ruleset(LANDLOCK_ACCESS_FS_EXECUTE, 1, abi);
    if (ruleset < 0 || prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
        || syscall(SYS_landlock_restrict_self, ruleset, 0) != 0) return 100;
    return denied(syscall(SYS_kill, victim, 0)) ? 0 : 1;
}

static void inherited_fds(void) {
    int leak = open("/etc/hostname", O_RDONLY);
    int high = dup2(leak, 57);
    char *const argv[] = { "sh", "-c", "ls /proc/$$/fd >&3; true", NULL };
    char *const envp[] = { NULL };
    int fd = -1;
    int64_t pid = 0;
    int64_t rc = blood_cruor_spawn_worker("/bin/sh", argv, envp, &fd, &pid);
    char out[512] = {0};
    size_t n = 0;
    while (rc == 0 && n + 1 < sizeof out) {
        int64_t got = blood_cruor_worker_recv(fd, (uint8_t *)out + n, (int64_t)(sizeof out - 1 - n), 3000);
        if (got <= 0) break;
        n += (size_t)got;
    }
    printf("     child fds: %s\n", out);
    CHECK(rc == 0 && strcmp(out, "0\n1\n2\n3\n") == 0, "child inherits only stdio and the IPC socket");
    blood_cruor_worker_close(fd);
    blood_cruor_worker_wait((int)pid, 1000);
    close(leak);
    close(high);
}

/* A peer that never reads must not block the sender forever. */
static void send_does_not_block(void) {
    fflush(stdout);
    pid_t p = fork();
    if (p == 0) {
        int sv[2];
        if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv) != 0) _exit(2);
        static uint8_t chunk[CRUOR_WORKER_MAX_MSG];
        alarm(20);
        for (int i = 0; i < 256; i++) {
            if (blood_cruor_worker_send(sv[0], chunk, sizeof chunk) != (int64_t)sizeof chunk) _exit(0);
        }
        _exit(1);
    }
    int st = 0;
    waitpid(p, &st, 0);
    CHECK(WIFEXITED(st) && WEXITSTATUS(st) == 0, "send to a stalled peer times out");
}

int main(void) {
    pid_t victim = fork();
    if (victim == 0) { pause(); _exit(0); }

    int st = in_child(signals_others, victim);
    printf("     signals_others exit=%d sig=%d\n", WIFEXITED(st) ? WEXITSTATUS(st) : -1,
           WIFSIGNALED(st) ? WTERMSIG(st) : 0);
    CHECK(WIFEXITED(st) && WEXITSTATUS(st) == 0, "kill/tgkill/prlimit64/F_SETOWN on another process are EPERM");
    st = in_child(self_use, victim);
    CHECK(WIFEXITED(st) && WEXITSTATUS(st) == 0, "the same calls on the sandboxed process still work");
    st = in_child(ioctl_fallthrough, victim);
    CHECK(WIFSIGNALED(st) && WTERMSIG(st) == SIGSYS, "non-allowlisted syscall with TCGETS in args[2] is killed");
    st = in_child(landlock_scope_only, victim);
    CHECK(WIFEXITED(st) && WEXITSTATUS(st) == 0, "Landlock signal scope blocks signals without seccomp");
    inherited_fds();
    send_does_not_block();

    kill(victim, SIGKILL);
    waitpid(victim, NULL, 0);
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
