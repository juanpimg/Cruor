#!/usr/bin/env python3
"""tools/ci_test.sh against a throwaway repository and a fake `gh`."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "ci_test.sh"

FAKE_GH = """#!/bin/sh
case "$1 $2" in
    "run list") echo 42 ;;
    "run watch") exit "$FAKE_STATUS" ;;
    "run download")
        while [ "$1" != --dir ]; do shift; done
        echo "ok picked=3 executed=3 passed=2 failed=1 skipped=0" > "$2/test.log"
        echo "FAIL paint: golden" >> "$2/test.log" ;;
esac
"""


class CiTestScriptTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.remote, self.work = root / "remote.git", root / "work"
        (root / "bin").mkdir()
        (root / "bin/gh").write_text(FAKE_GH)
        (root / "bin/gh").chmod(0o755)
        self.env = dict(os.environ, PATH=f"{root / 'bin'}:{os.environ['PATH']}", TMPDIR=str(root),
                        GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_SYSTEM=os.devnull)
        self.git(root, "init", "-q", "--bare", str(self.remote))
        self.git(root, "init", "-q", "-b", "main", str(self.work))
        self.git(self.work, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                 "commit", "-q", "--allow-empty", "-m", "t")
        self.git(self.work, "remote", "add", "origin", str(self.remote))

    def git(self, cwd: Path, *args: str) -> str:
        return subprocess.run(["git", *args], cwd=cwd, env=self.env, check=True,
                              capture_output=True, text=True).stdout

    def run_script(self, branch: str, status: int = 0) -> subprocess.CompletedProcess[str]:
        self.git(self.work, "checkout", "-q", "-B", branch)
        env = dict(self.env, FAKE_STATUS=str(status))
        return subprocess.run([str(SCRIPT)], cwd=self.work, env=env, capture_output=True, text=True)

    def test_main_next_and_other_branches_are_never_pushed(self) -> None:
        for branch in ("main", "next", "feat/x"):
            self.assertEqual(self.run_script(branch).returncode, 2, branch)
        self.assertEqual(self.git(self.remote, "for-each-ref"), "")

    def test_success_pushes_only_the_branch_and_counts_tests(self) -> None:
        result = self.run_script("phase4/x")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("picked=3", result.stdout)
        refs = self.git(self.remote, "for-each-ref", "--format=%(refname)")
        self.assertEqual(refs.split(), ["refs/heads/phase4/x"])

    def test_failed_run_keeps_its_exit_code_and_shows_failures(self) -> None:
        result = self.run_script("phase3/x", status=1)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("FAIL paint: golden", result.stdout)

    def test_the_script_never_forces(self) -> None:
        self.assertNotRegex(SCRIPT.read_text(), r"--force|push +-f|:\+|\+refs")


if __name__ == "__main__":
    unittest.main()
