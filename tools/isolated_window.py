#!/usr/bin/env python3
"""Run a window test with a throwaway profile on a private X server.

The window must never open on the user's screen or read the user's profile, so
there is no fallback: without Xvfb the run fails.

Usage:
    python3 tools/isolated_window.py [--screenshot out.png [--after SECONDS]] -- command...
"""
from __future__ import annotations

import argparse
import contextlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterator
from pathlib import Path

# Everything else (WAYLAND_DISPLAY, D-Bus, XAUTHORITY, agents) is dropped.
KEPT = ("PATH", "LANG", "LC_ALL")


class IsolationError(RuntimeError):
    """The private display could not be set up."""


def isolated_env(tmp: Path, display: str) -> dict[str, str]:
    env = {key: os.environ[key] for key in KEPT if key in os.environ}
    dirs = {
        "HOME": "home", "XDG_CONFIG_HOME": "config", "XDG_CACHE_HOME": "cache",
        "XDG_DATA_HOME": "data", "XDG_STATE_HOME": "state", "XDG_RUNTIME_DIR": "run",
    }
    env.update({key: str(tmp / name) for key, name in dirs.items()})
    env["DISPLAY"] = display
    return env


@contextlib.contextmanager
def isolated_session() -> Iterator[dict[str, str]]:
    """Yield the environment for every process of one window test."""
    xvfb = shutil.which("Xvfb")
    if xvfb is None:
        raise IsolationError("Xvfb is required; window tests never use the real display")
    with tempfile.TemporaryDirectory(prefix="cruor-window-") as raw:
        tmp = Path(raw)
        for name in ("home", "config", "cache", "data", "state", "run"):
            (tmp / name).mkdir(mode=0o700)
        read_fd, write_fd = os.pipe()
        server = subprocess.Popen(
            [xvfb, "-displayfd", str(write_fd), "-screen", "0", "1280x800x24", "-nolisten", "tcp"],
            pass_fds=(write_fd,), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(write_fd)
        try:
            with os.fdopen(read_fd) as pipe:
                number = pipe.readline().strip()
            if not number.isdigit():
                raise IsolationError("Xvfb did not report a display")
            yield isolated_env(tmp, f":{number}")
        finally:
            server.terminate()
            server.wait(timeout=10)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--screenshot", type=Path, help="capture the private screen to this PNG")
    parser.add_argument("--after", type=float, default=5.0, help="seconds before the capture")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("a command is required")
    try:
        with isolated_session() as env:
            process = subprocess.Popen(command, env=env)
            try:
                if args.screenshot is None:
                    return process.wait()
                time.sleep(args.after)
                if process.poll() is not None:
                    print(f"isolated_window: command exited early rc={process.returncode}", file=sys.stderr)
                    return 1
                from PIL import ImageGrab

                ImageGrab.grab(xdisplay=env["DISPLAY"]).save(args.screenshot)
                return 0
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
    except IsolationError as error:
        print(f"isolated_window: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
