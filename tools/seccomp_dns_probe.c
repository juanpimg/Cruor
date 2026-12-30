/* Real-process probe of the seccomp filter in sandbox_linux.c: which profile
 * may run the resolver's sendmmsg and ioctl(FIONREAD). Run by
 * tools/test_seccomp_dns.py. */
#define _GNU_SOURCE
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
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

int main(void) {
    for (uint64_t net = 0; net < 2; net++)
        for (unsigned i = 0; i < sizeof calls / sizeof calls[0]; i++)
            probe(calls[i].name, net, calls[i].nr);
    for (uint64_t net = 0; net < 2; net++) {
        probe("thread", net, -1);
        probe("process", net, -2);
    }
    return 0;
}
