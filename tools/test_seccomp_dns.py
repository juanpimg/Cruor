#!/usr/bin/env python3
"""The network profile may resolve DNS; the renderer profile must still die."""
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
    def test_resolver_calls_only_with_network(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = os.path.join(tmp, "probe")
            subprocess.run(["cc", "-O1", "-pthread", f"-I{SANDBOX}", str(ROOT / "tools/seccomp_dns_probe.c"),
                            str(SANDBOX / "sandbox_linux.c"), "-o", binary], check=True)
            out = subprocess.run([binary], capture_output=True, text=True, check=True).stdout
        killed = f"signal={int(signal.SIGSYS)}"
        calls = ["sendmmsg", "recvmsg", "eventfd2", "epoll_pwait2", "fchmod", "unlink", "mkdirat", "fionread"]
        self.assertEqual(out.splitlines(),
                         [f"{c} net=0 {killed}" for c in calls] + [f"{c} net=1 exit=0" for c in calls]
                         + [f"thread net=0 {killed}", f"process net=0 {killed}",
                            "thread net=1 exit=0", f"process net=1 {killed}"])


if __name__ == "__main__":
    unittest.main()
