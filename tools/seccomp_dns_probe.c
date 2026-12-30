/* Real-process probe of the seccomp filter in sandbox_linux.c: which profile
 * may run the resolver's sendmmsg and ioctl(FIONREAD). Run by
 * tools/test_seccomp_dns.py. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <sys/resource.h>
#include <termios.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

int64_t blood_cruor_sandbox_harden_process(uint64_t, uint64_t, uint64_t);

static const struct { const char *name; long nr; } calls[] = {
    {"sendmmsg", SYS_sendmmsg}, {"recvmsg", SYS_recvmsg}, {"eventfd2", SYS_eventfd2},
    {"epoll_pwait2", SYS_epoll_pwait2}, {"fchmod", SYS_fchmod},
#ifdef SYS_unlink
    {"unlink", SYS_unlink},
#else
    {"unlink", SYS_unlinkat},
#endif
    {"mkdirat", SYS_mkdirat}, {"fionread", 0},
};

static void *idle(void *arg) { return arg; }

/* Forks, hardens and issues the call with invalid arguments: an allowed syscall
 * fails and the child exits 0; a filtered one dies with SIGSYS. */
static void probe(const char *name, uint64_t net, long nr) {
    pid_t child = fork();
    if (child == 0) {
        if (blood_cruor_sandbox_harden_process(0, 0, net) != 0) _exit(3);
        int n = 0;
        pthread_t thread;
        if (nr == -1) {
            if (pthread_create(&thread, 0, idle, 0) != 0 || pthread_join(thread, 0) != 0) _exit(4);
        } else if (nr == -2) (void)syscall(SYS_clone, SIGCHLD, 0, 0, 0, 0); /* a process */
        else if (nr == 0) (void)ioctl(-1, FIONREAD, &n);
        else (void)syscall(nr, -1, (void *)0, 0, 0, (void *)0, 0);
        _exit(0);
    }
    int status = 0;
    waitpid(child, &status, 0);
    if (WIFSIGNALED(status)) printf("%s net=%u signal=%d\n", name, (unsigned)net, WTERMSIG(status));
    else printf("%s net=%u exit=%d\n", name, (unsigned)net, WEXITSTATUS(status));
    fflush(stdout);
}

/* Calls that are filtered by argument. Exit 0: reached the kernel; 7: refused
 * by the filter with EPERM; 6: refused by the filter with EACCES. */
static void probe_argument(const char *name, uint64_t net, int which) {
    pid_t child = fork();
    if (child == 0) {
        int fd = open("/dev/null", O_RDONLY);
        pid_t self = getpid(), parent = getppid();
        if (blood_cruor_sandbox_harden_process(0, 0, net) != 0) _exit(3);
        struct termios terminal;
        struct rlimit limit;
        long rc = 0;
        errno = 0;
        void *mem = MAP_FAILED;
        switch (which) {
        /* FIOCLEX ignores its argument: an allowed value there must not count. */
        case 0: rc = syscall(SYS_ioctl, fd, FIOCLEX, (long)TCGETS); break;
        case 1: rc = syscall(SYS_ioctl, fd, TCGETS, &terminal); break;
        case 2: rc = syscall(SYS_kill, parent, 0); break;
        case 3: rc = syscall(SYS_kill, self, 0); break;
        case 4: rc = syscall(SYS_tgkill, parent, parent, 0); break;
        case 5: rc = syscall(SYS_tgkill, self, self, 0); break;
        case 6: rc = syscall(SYS_prlimit64, parent, RLIMIT_NOFILE, (void *)0, &limit); break;
        case 7: rc = syscall(SYS_prlimit64, self, RLIMIT_NOFILE, (void *)0, &limit); break;
        case 8: rc = syscall(SYS_fcntl, fd, F_SETOWN, parent); break;
        case 9: rc = syscall(SYS_fcntl, fd, F_GETFD, F_SETOWN); break;
        /* Executable memory: mmap/mprotect prot (args[2]) must reject PROT_EXEC. */
        case 10: mem = mmap(0, 4096, PROT_READ | PROT_WRITE,
                            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                 if (mem == MAP_FAILED) rc = -1; break;
        case 11: mem = mmap(0, 4096, PROT_READ | PROT_WRITE | PROT_EXEC,
                            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                 if (mem == MAP_FAILED) rc = -1;
                 else munmap(mem, 4096);
                 break;
        case 12: mem = mmap(0, 4096, PROT_READ | PROT_WRITE,
                            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                 if (mem == MAP_FAILED) rc = -1;
                 else { rc = mprotect(mem, 4096, PROT_READ | PROT_WRITE); munmap(mem, 4096); }
                 break;
        case 13: mem = mmap(0, 4096, PROT_READ | PROT_WRITE,
                            MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                 if (mem == MAP_FAILED) rc = -1;
                 else { rc = mprotect(mem, 4096, PROT_READ | PROT_EXEC); munmap(mem, 4096); }
                 break;
        /* socket(domain, type, protocol): only IP/UNIX stream/dgram in net=1. */
        case 14: rc = socket(AF_INET, SOCK_STREAM, 0);
                 if (rc >= 0) { close((int)rc); rc = 0; } break;
        case 15: rc = socket(AF_PACKET, SOCK_RAW, 0);
                 if (rc >= 0) { close((int)rc); rc = 0; } break;
        case 16: rc = socket(AF_INET, SOCK_RAW, IPPROTO_RAW);
                 if (rc >= 0) { close((int)rc); rc = 0; } break;
        }
        _exit(rc < 0 && errno == EPERM ? 7 : (rc < 0 && errno == EACCES ? 6 : 0));
    }
    int status = 0;
    waitpid(child, &status, 0);
    if (WIFSIGNALED(status)) printf("%s net=%u signal=%d\n", name, (unsigned)net, WTERMSIG(status));
    else printf("%s net=%u exit=%d\n", name, (unsigned)net, WEXITSTATUS(status));
    fflush(stdout);
}

int main(void) {
    for (uint64_t net = 0; net < 2; net++)
        for (unsigned i = 0; i < sizeof calls / sizeof calls[0]; i++)
            probe(calls[i].name, net, calls[i].nr);
    for (uint64_t net = 0; net < 2; net++) {
        probe("thread", net, -1);
        probe("process", net, -2);
    }
    static const char *const names[] = {"smuggled-ioctl", "tcgets", "kill-other", "kill-self",
        "tgkill-other", "tgkill-self", "prlimit-other", "prlimit-self", "setown", "getfd",
        "mmap-rw", "mmap-rwx", "mprotect-rw", "mprotect-rx", "socket-inet", "socket-packet",
        "socket-raw"};
    for (uint64_t net = 0; net < 2; net++)
        for (int i = 0; i < 17; i++) probe_argument(names[i], net, i);
    return 0;
}
