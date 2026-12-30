#!/usr/bin/env python3
"""Real-process tests for the renderer seccomp profile and its SIGSYS log."""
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
LOCAL_TMP = Path("/home/jp/.cache/cruor-audit/tmp/sigsys")


@unittest.skipUnless(platform.system() == "Linux" and shutil.which("cc"),
                     "needs Linux and a C compiler")
class SeccompSigsys(unittest.TestCase):
    def test_fchmod_filter_sigsys_log_and_no_escapes(self):
        if LOCAL_TMP.is_dir():
            LOCAL_TMP.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=str(LOCAL_TMP) if LOCAL_TMP.is_dir() else None) as tmp:
            binary = os.path.join(tmp, "probe")
            sources = [str(ROOT / "tools/seccomp_sigsys_probe.c"),
                       str(SANDBOX / "sandbox_linux.c")]
            seccomp = SANDBOX / "sandbox_seccomp.c"
            if seccomp.is_file():
                sources.append(str(seccomp))
            subprocess.run(["cc", "-O1", "-std=c23", f"-I{SANDBOX}"] + sources
                           + ["-o", binary], check=True)
            out = subprocess.run([binary, os.path.join(tmp, "out.bin")],
                                 capture_output=True, text=True, check=True).stdout
        killed = f"signal={int(signal.SIGSYS)}"
        nr = {"x86_64": 91, "aarch64": 52}.get(platform.machine(), 91)
        self.assertEqual(out.splitlines(), [
            "fchmod-600 net=0 exit=0 log=",               # atomic overwrite of an existing PNG
            "fchmod-644 net=0 exit=7 log=",               # only mode 0600 is allowed
            f"fchmod-600-net net=1 {killed} log=sandbox: seccomp denied syscall={nr}",
            "socket net=0 exit=8 log=",                   # EACCES by net list
            f"clone-process net=0 {killed} log=sandbox: seccomp denied syscall=56",
            "kill-parent net=0 exit=7 log=",
            f"smuggled-ioctl net=0 {killed} log=sandbox: seccomp denied syscall=16",
            "tcgets net=0 exit=0 log=",
        ])


if __name__ == "__main__":
    unittest.main()
