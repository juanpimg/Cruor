#!/usr/bin/env python3
"""Real processes under both seccomp profiles of sandbox_linux.c."""
import os
import platform
import shutil
import signal
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SANDBOX = ROOT / "blood/third_party/ui/linux"


@unittest.skipUnless(platform.system() == "Linux" and shutil.which("cc"),
                     "needs Linux and a C compiler")
class SeccompDns(unittest.TestCase):
    def test_profiles_and_argument_filters(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = os.path.join(tmp, "probe")
            subprocess.run(["cc", "-O1", "-pthread", f"-I{SANDBOX}", str(ROOT / "tools/seccomp_dns_probe.c"),
                            str(SANDBOX / "sandbox_linux.c"), str(SANDBOX / "sandbox_seccomp.c"),
                            "-o", binary], check=True)
            out = subprocess.run([binary], capture_output=True, text=True, check=True).stdout
        killed = f"signal={int(signal.SIGSYS)}"
        calls = ["sendmmsg", "recvmsg", "eventfd2", "epoll_pwait2", "fchmod", "unlink", "mkdirat", "fionread"]
        self.assertEqual(out.splitlines(),
                         # fchmod: headless-only (mode 0600), mode 0 -> EPERM, not SIGSYS
                         [f"{c} net=0 {killed if c != 'fchmod' else 'exit=0'}" for c in calls]
                         + [f"{c} net=1 {killed if c == 'fchmod' else 'exit=0'}" for c in calls]
                         + [f"thread net=0 {killed}", f"process net=0 {killed}",
                            "thread net=1 exit=0", f"process net=1 {killed}"]
                         + [f"{name} net={net} {verdict}" for net in (0, 1) for name, verdict in (
                             ("smuggled-ioctl", killed), ("tcgets", "exit=0"),
                             ("kill-other", "exit=7"), ("kill-self", "exit=0"),
                             ("tgkill-other", "exit=7"), ("tgkill-self", "exit=0"),
                             ("prlimit-other", "exit=7"), ("prlimit-self", "exit=0"),
                             ("setown", "exit=7"), ("getfd", "exit=0"),
                             ("mmap-rw", "exit=0"), ("mmap-rwx", "exit=7"),
                             ("mprotect-rw", "exit=0"), ("mprotect-rx", "exit=7"),
                             ("socket-inet", "exit=6" if net == 0 else "exit=0"),
                             ("socket-packet", "exit=6" if net == 0 else "exit=7"),
                             ("socket-raw", "exit=6" if net == 0 else "exit=7"))])


if __name__ == "__main__":
    unittest.main()
