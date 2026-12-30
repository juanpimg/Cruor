#!/usr/bin/env python3
"""One headless Chrome page load over the DevTools pipe (stdlib only).

Gives the reference for tools/site_compat.py: viewport screenshot, visible
text, document HTTP status and browser version, from a single load with a fresh
profile.
"""
from __future__ import annotations

import base64
import json
import os
import select
import shutil
import subprocess
import tempfile
import time

WIDTH, HEIGHT = 1024, 768


class CdpPipe:
    """NUL-delimited CDP messages on the fds of --remote-debugging-pipe."""

    def __init__(self, read_fd: int, write_fd: int):
        self.read_fd, self.write_fd = read_fd, write_fd
        self.buf = b""
        self.next_id = 0
        self.events: list[dict] = []

    def _read(self, deadline: float) -> dict:
        while b"\0" not in self.buf:
            left = deadline - time.monotonic()
            if left <= 0 or not select.select([self.read_fd], [], [], left)[0]:
                raise TimeoutError("chrome did not answer")
            chunk = os.read(self.read_fd, 1 << 16)
            if not chunk:
                raise ConnectionError("chrome closed the pipe")
            self.buf += chunk
        raw, self.buf = self.buf.split(b"\0", 1)
        return json.loads(raw)

    def call(self, method: str, params: dict | None = None,
             session: str | None = None, timeout: float = 20.0) -> dict:
        self.next_id += 1
        msg = {"id": self.next_id, "method": method, "params": params or {}}
        if session:
            msg["sessionId"] = session
        os.write(self.write_fd, json.dumps(msg).encode() + b"\0")
        deadline = time.monotonic() + timeout
        while True:
            got = self._read(deadline)
            if got.get("id") == msg["id"]:
                if "error" in got:
                    raise RuntimeError(f"{method}: {got['error'].get('message')}")
                return got.get("result", {})
            self.events.append(got)

    def pump(self, seconds: float, until: str = "") -> bool:
        """Collects events for `seconds`, or until the `until` event."""
        deadline = time.monotonic() + seconds
        seen = 0
        while True:
            while seen < len(self.events):
                if until and self.events[seen].get("method") == until:
                    return True
                seen += 1
            try:
                self.events.append(self._read(deadline))
            except TimeoutError:
                return False


def find_chrome() -> str:
    for name in ("google-chrome-stable", "google-chrome", "chromium"):
        path = shutil.which(name)
        if path:
            return path
    return ""


def document_status(events: list[dict], frame_id: str) -> int:
    status = 0
    for ev in events:
        if ev.get("method") != "Network.responseReceived":
            continue
        params = ev.get("params", {})
        if params.get("type") == "Document" and params.get("frameId") == frame_id:
            status = int(params.get("response", {}).get("status", 0))
    return status


def chrome_load(chrome: str, url: str, png_path: str,
                load_limit: float = 20.0, settle: float = 5.0) -> dict:
    """Loads `url` once; never raises, failures land in the `error` key."""
    out = {"ok": False, "status": 0, "text": "", "version": "", "error": "", "png": ""}
    profile = tempfile.mkdtemp(prefix="cruor-chrome-")
    child_in, parent_out = os.pipe()
    parent_in, child_out = os.pipe()

    def wire_fds() -> None:
        # Duplicate high first so fd 3/4 are never clobbered mid-move.
        a, b = os.dup(child_in), os.dup(child_out)
        while a < 5:
            a = os.dup(a)
        while b < 5:
            b = os.dup(b)
        os.dup2(a, 3)
        os.dup2(b, 4)

    proc = None
    try:
        proc = subprocess.Popen(
            [chrome, "--headless=new", "--disable-gpu", "--hide-scrollbars",
             "--lang=en-US", "--accept-lang=en-US", "--remote-debugging-pipe", f"--user-data-dir={profile}",
             f"--window-size={WIDTH},{HEIGHT}", "about:blank"],
            preexec_fn=wire_fds, close_fds=False,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            start_new_session=True)
        os.close(child_in)
        os.close(child_out)
        cdp = CdpPipe(parent_in, parent_out)
        out["version"] = cdp.call("Browser.getVersion").get("product", "")
        target = cdp.call("Target.createTarget", {"url": "about:blank"})["targetId"]
        session = cdp.call("Target.attachToTarget",
                           {"targetId": target, "flatten": True})["sessionId"]
        cdp.call("Page.enable", session=session)
        cdp.call("Network.enable", session=session)
        cdp.call("Emulation.setDeviceMetricsOverride",
                 {"width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 1,
                  "mobile": False}, session=session)
        # Headless Chrome inherits the desktop theme; Cruor renders light.
        cdp.call("Emulation.setEmulatedMedia",
                 {"features": [{"name": "prefers-color-scheme", "value": "light"}]},
                 session=session)
        nav = cdp.call("Page.navigate", {"url": url}, session=session,
                       timeout=load_limit)
        if nav.get("errorText"):
            out["error"] = nav["errorText"]
            return out
        cdp.pump(load_limit, until="Page.loadEventFired")
        cdp.pump(settle)
        out["status"] = document_status(cdp.events, nav.get("frameId", ""))
        value = cdp.call("Runtime.evaluate", {
            "expression": "document.body ? document.body.innerText : ''",
            "returnByValue": True}, session=session)
        out["text"] = value.get("result", {}).get("value", "") or ""
        shot = cdp.call("Page.captureScreenshot", {"format": "png"}, session=session)
        with open(png_path, "wb") as fh:
            fh.write(base64.b64decode(shot["data"]))
        out["png"], out["ok"] = png_path, True
    except Exception as exc:  # reference failures are data, not crashes
        out["error"] = f"{type(exc).__name__}: {exc}"
    finally:
        if proc:
            try:
                os.killpg(proc.pid, 9)
            except ProcessLookupError:
                pass
            proc.wait()
        for fd in (parent_in, parent_out):
            os.close(fd)
        shutil.rmtree(profile, ignore_errors=True)
    return out
