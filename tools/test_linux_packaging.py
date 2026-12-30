#!/usr/bin/env python3
"""Linux install/uninstall scripts and package metadata (temporary HOME only)."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LINUX = ROOT / "packaging" / "linux"
APP_ID = "com.github.juanpimg.Cruor"


class InstallTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.home = self.tmp / "home with space"
        self.home.mkdir()
        self.prefix = self.home / ".local"
        # A stand-in binary that records its arguments and directory.
        self.binary = self.tmp / "cruor"
        self.binary.write_text('#!/bin/sh\nprintf "%s\\n" "$PWD" "$@"\n')
        self.binary.chmod(0o755)
        self.lib = self.tmp / "libwgpu_native.so"
        self.lib.write_bytes(b"fake")

    def run_cmd(self, *cmd: str | Path, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
        env = {"HOME": str(self.home), "PATH": os.environ["PATH"]}
        return subprocess.run(
            [str(part) for part in cmd], env=env, cwd=cwd or self.tmp,
            capture_output=True, text=True, check=False,
        )

    def install(self) -> subprocess.CompletedProcess[str]:
        return self.run_cmd(ROOT / "tools/install.sh", "--lib", self.lib, self.binary)

    def installed(self) -> set[str]:
        # update-desktop-database leaves shared *.cache files; they are not ours.
        return {str(p.relative_to(self.home)) for p in self.home.rglob("*")
                if not p.is_dir() and p.suffix != ".cache"}

    def test_install_is_idempotent(self) -> None:
        first = self.install()
        self.assertEqual(first.returncode, 0, first.stderr)
        files = self.installed()
        second = self.install()
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(self.installed(), files)
        self.assertIn(".local/lib/cruor/libwgpu_native.so", files)
        self.assertIn(f".local/share/applications/{APP_ID}.desktop", files)
        self.assertIn(f".local/share/icons/hicolor/512x512/apps/{APP_ID}.png", files)
        self.assertIn(f".local/share/metainfo/{APP_ID}.metainfo.xml", files)
        self.assertIn(".local/share/licenses/cruor/LICENSE-MIT", files)
        # Registering as a handler must not change the default browser.
        self.assertFalse(any("mimeapps.list" in f for f in files))
        desktop = (self.prefix / f"share/applications/{APP_ID}.desktop").read_text()
        self.assertIn(f'Exec="{self.prefix}/bin/cruor-gui" %u', desktop)

    def test_uninstall_keeps_profiles_and_foreign_files(self) -> None:
        self.assertEqual(self.install().returncode, 0)
        keep = [
            self.home / ".cruor-data/session.tsv",
            self.home / ".local/state/cruor/x",
            self.home / ".local/bin/other",
        ]
        for path in keep:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("keep")
        for _ in range(2):
            result = self.run_cmd(ROOT / "tools/uninstall.sh")
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.installed(), {str(p.relative_to(self.home)) for p in keep})

    def test_refuses_to_replace_a_foreign_command(self) -> None:
        other = self.prefix / "bin/cruor"
        other.parent.mkdir(parents=True)
        other.write_text("someone else's")
        self.assertNotEqual(self.install().returncode, 0)
        self.assertEqual(other.read_text(), "someone else's")
        self.assertEqual(self.run_cmd(ROOT / "tools/uninstall.sh").returncode, 0)
        self.assertEqual(other.read_text(), "someone else's")

    def launch(self, *args: str) -> list[str]:
        result = self.run_cmd(self.prefix / "bin/cruor-gui", *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.splitlines()

    def test_launcher_targets(self) -> None:
        self.assertEqual(self.install().returncode, 0)
        state = str(self.home / ".local/state/cruor")
        page = self.tmp / "a b.html"
        page.write_text("<p>x</p>")
        self.assertEqual(self.launch("https://example.com/?a=1"),
                         [state, "--ui", "https://example.com/?a=1"])
        self.assertEqual(self.launch("a b.html"), [state, "--ui", str(page)])
        self.assertEqual(self.launch(page.as_uri()), [state, "--ui", str(page)])
        first = self.launch()
        self.assertTrue(first[2].endswith("share/cruor/start.html"), first)
        session = self.home / ".cruor-data/session.tsv"
        session.parent.mkdir()
        session.write_text("")
        self.assertEqual(self.launch(), [state, "--ui"])
        self.assertNotEqual(self.run_cmd(self.prefix / "bin/cruor-gui", "--no-isolation").returncode, 0)


class MetadataTests(unittest.TestCase):
    def test_wgpu_pin_matches_vendored_manifest(self) -> None:
        pin = dict(re.findall(r"^(\w+)=(\S+)$", (LINUX / "wgpu-native.pin").read_text(), re.M))
        manifest = (ROOT / "blood/third_party/ui/lib/libwgpu_native.so.sha256").read_text()
        self.assertEqual(pin["SO_SHA256"], manifest.split()[0])
        self.assertIn(pin["VERSION"], (LINUX / "THIRD-PARTY.md").read_text())

    def test_desktop_entry_declares_web_types(self) -> None:
        text = (LINUX / f"{APP_ID}.desktop").read_text()
        for mime in ("text/html", "x-scheme-handler/http", "x-scheme-handler/https"):
            self.assertIn(f"{mime};", text)

    def test_cc_wrapper_filters_flags_and_sets_rpath(self) -> None:
        env = dict(os.environ, CRUOR_CLANG=shutil.which("echo") or "echo", CRUOR_RPATH="$ORIGIN")
        out = subprocess.run(
            [str(LINUX / "blood-cc-wrap.sh"), "-fno-gnu-inline-asm", "-c", "x.c"],
            env=env, capture_output=True, text=True, check=True,
        ).stdout
        self.assertNotIn("-fno-gnu-inline-asm", out)
        self.assertIn("-fgnu-inline-asm", out)
        self.assertIn("-Wl,-rpath,$ORIGIN", out)

    def test_workflows_and_packages_use_the_installer(self) -> None:
        release = (ROOT / ".github/workflows/release.yml").read_text()
        for needle in ("packaging/linux/blood-cc-wrap.sh", "sha256sum -c libwgpu_native.so.sha256",
                       "CRUOR_RPATH: $ORIGIN", "tools/install.sh"):
            self.assertIn(needle, release)
        for path in ("packaging/aur/PKGBUILD", f"packaging/flatpak/{APP_ID}.yml"):
            text = (ROOT / path).read_text()
            self.assertIn("tools/install.sh", text, path)
            self.assertNotIn("test_harness", text, path)


if __name__ == "__main__":
    unittest.main()
