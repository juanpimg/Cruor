#!/usr/bin/env python3
"""Window tests must never see the real profile or screen."""
from __future__ import annotations

import os
import shutil
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import isolated_window  # noqa: E402

REAL = {
    "HOME": "/home/real", "DISPLAY": ":0", "WAYLAND_DISPLAY": "wayland-1",
    "XDG_CONFIG_HOME": "/home/real/.config", "XDG_RUNTIME_DIR": "/run/user/1000",
    "XDG_DATA_DIRS": "/usr/share", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/run/user/1000/bus",
    "XAUTHORITY": "/home/real/.Xauthority", "SSH_AUTH_SOCK": "/run/ssh", "PATH": "/usr/bin:/bin",
}


class IsolatedEnv(unittest.TestCase):
    def test_nothing_of_the_real_session_survives(self) -> None:
        with mock.patch.dict(os.environ, REAL, clear=True):
            env = isolated_window.isolated_env(Path("/tmp/x"), ":77")
        self.assertEqual(env["DISPLAY"], ":77")
        for key in ("HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"):
            self.assertTrue(env[key].startswith("/tmp/x/"), key)
        for key in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XAUTHORITY", "SSH_AUTH_SOCK", "XDG_DATA_DIRS"):
            self.assertNotIn(key, env)

    def test_no_virtual_display_means_no_run(self) -> None:
        with mock.patch.object(shutil, "which", return_value=None):
            with self.assertRaises(isolated_window.IsolationError):
                with isolated_window.isolated_session():
                    self.fail("must not fall back to the real display")

    @unittest.skipUnless(shutil.which("Xvfb"), "Xvfb not installed")
    def test_session_has_its_own_display_and_removes_the_profile(self) -> None:
        with isolated_window.isolated_session() as env:
            home = Path(env["HOME"])
            self.assertTrue(home.is_dir())
            self.assertNotEqual(env["DISPLAY"], os.environ.get("DISPLAY"))
        self.assertFalse(home.exists())


if __name__ == "__main__":
    unittest.main()
