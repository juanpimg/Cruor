/* Real-process probe for the renderer seccomp profile in sandbox_linux.c and
 * sandbox_seccomp.c: fchmod(0600) is needed to overwrite an existing output
 * file atomically; every other mode and every escape syscall stays blocked,
 * and a sandbox kill logs only the syscall number (no page data).
 * Run by tools/test_seccomp_sigsys.py. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <termios.h>
#include <unistd.h>

int64_t blood_cruor_sandbox_harden_process(uint64_t, uint64_t, uint64_t);

enum probe_kind {
    PROBE_FCHMOD,
    PROBE_SOCKET,
    PROBE_KILL_PARENT,
    PROBE_CLONE_PROCESS,
    PROBE_SMUGGLED_IOCTL,
    PROBE_TCGETS
};

struct probe_case {
    const char *name;
    uint64_t net;
    enum probe_kind kind;
    unsigned long arg;
};

static void read_all(int fd, char *out, size_t cap) {
    size_t got = 0;
    while (got + 1 < cap) {
        ssize_t n = read(fd, out + got, cap - 1 - got);
        if (n > 0) { got += (size_t)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        break;
    }
    out[got] = '\0';
    while (got > 0 && (out[got - 1] == '\n' || out[got - 1] == '\r')) out[--got] = '\0';
}

static void run_case(const struct probe_case *c, const char *path) {
    int pipe_fds[2];
    if (pipe(pipe_fds) != 0) { perror("pipe"); _exit(2); }
    pid_t child = fork();
    if (child < 0) { perror("fork"); _exit(2); }
    if (child == 0) {
        close(pipe_fds[0]);
        if (dup2(pipe_fds[1], 2) < 0) _exit(2);
        close(pipe_fds[1]);
        int fd = open(path, O_CREAT | O_RDWR | O_CLOEXEC, 0600);
        pid_t parent = getppid();
        if (fd < 0 || blood_cruor_sandbox_harden_process(0, 0, c->net) != 0) _exit(3);
        errno = 0;
        int rc = 0;
        struct termios terminal;
        switch (c->kind) {
        case PROBE_FCHMOD: rc = fchmod(fd, (mode_t)c->arg); break;
        case PROBE_SOCKET: rc = (int)socket(AF_INET, SOCK_STREAM, 0); break;
        case PROBE_KILL_PARENT: rc = kill(parent, 0); break;
        case PROBE_CLONE_PROCESS: rc = (int)syscall(SYS_clone, SIGCHLD, 0, 0, 0, 0); break;
        case PROBE_SMUGGLED_IOCTL: rc = ioctl(fd, FIOCLEX, (long)TCGETS); break;
        case PROBE_TCGETS: rc = ioctl(fd, TCGETS, &terminal); break;
        }
        _exit(rc < 0 && errno == EPERM ? 7 : (rc < 0 && errno == EACCES ? 8 : 0));
    }
    close(pipe_fds[1]);
    char log[512];
    read_all(pipe_fds[0], log, sizeof log);
    close(pipe_fds[0]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); _exit(2); }
    if (WIFSIGNALED(status)) {
        printf("%s net=%llu signal=%d log=%s\n", c->name,
               (unsigned long long)c->net, WTERMSIG(status), log);
    } else {
        printf("%s net=%llu exit=%d log=%s\n", c->name,
               (unsigned long long)c->net, WEXITSTATUS(status), log);
    }
    fflush(stdout);
}

int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: %s <temp-file>\n", argv[0]); return 2; }
    static const struct probe_case cases[] = {
        {"fchmod-600", 0, PROBE_FCHMOD, 0600},
        {"fchmod-644", 0, PROBE_FCHMOD, 0644},
        {"fchmod-600-net", 1, PROBE_FCHMOD, 0600},
        {"socket", 0, PROBE_SOCKET, 0},
        {"clone-process", 0, PROBE_CLONE_PROCESS, 0},
        {"kill-parent", 0, PROBE_KILL_PARENT, 0},
        {"smuggled-ioctl", 0, PROBE_SMUGGLED_IOCTL, 0},
        {"tcgets", 0, PROBE_TCGETS, 0},
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) run_case(&cases[i], argv[1]);
    return 0;
}
