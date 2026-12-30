#!/usr/bin/env python3
"""Effects made before page dialogs must happen exactly once.

Drives a real window (throwaway profile, private X server): a counter,
appendChild, localStorage and a fetch POST, followed by one or three confirms,
both while loading and from a click.

Usage: python3 tools/dialog_effects_e2e.py <cruor binary>
"""
from __future__ import annotations

import ctypes
import http.server
import json
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import isolated_window  # noqa: E402

# Window coordinates of the page button and of the dialog's OK button.
BUTTON = (125, 216)
OK = (31, 203)
EFFECTS = """
  window.count = (window.count || 0) + 1;
  var k = document.createElement('i'); k.className = 'k'; document.body.appendChild(k);
  localStorage.setItem('n', String(Number(localStorage.getItem('n') || 0) + 1));
  fetch('/effect', { method: 'POST', body: 'once' });
"""


def page(dialogs: int, on_click: bool) -> str:
    asks = "".join(f"var a{i} = confirm('question {i}');" for i in range(dialogs))
    answers = " && ".join(f"a{i}" for i in range(dialogs))
    script = EFFECTS + asks + (
        "fetch('/result', { method: 'POST', body: JSON.stringify({ count: window.count,"
        " kids: document.querySelectorAll('.k').length, stored: localStorage.getItem('n'),"
        f" all: {answers} }}) }});")
    head = ('<title>Effects</title><body style="margin:0"><p style="margin:20px;font-size:24px">effects</p>'
            '<p style="margin:20px"><button id="b" style="width:200px;height:30px">Run</button></p>')
    if on_click:
        return f"{head}<script>document.getElementById('b').addEventListener('click', function () {{{script}}});</script>"
    return f"{head}<script>{script}</script>"


class Log:
    def __init__(self) -> None:
        self.posts: list[tuple[str, bytes]] = []


def handler(log: Log, html: str) -> type[http.server.BaseHTTPRequestHandler]:
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args: object) -> None:
            pass

        def reply(self, body: bytes) -> None:
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self) -> None:
            self.reply(html.encode())

        def do_POST(self) -> None:
            log.posts.append((self.path, self.rfile.read(int(self.headers["Content-Length"]))))
            self.reply(b"ok")

    return Handler


class Pointer:
    def __init__(self, display: str) -> None:
        self.x = ctypes.CDLL("libX11.so.6")
        self.t = ctypes.CDLL("libXtst.so.6")
        self.x.XOpenDisplay.restype = ctypes.c_void_p
        self.x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
        self.x.XCloseDisplay.argtypes = [ctypes.c_void_p]
        self.t.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p] + [ctypes.c_int] * 3 + [ctypes.c_ulong]
        self.t.XTestFakeButtonEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
        self.d = self.x.XOpenDisplay(display.encode())

    def click(self, point: tuple[int, int]) -> None:
        self.t.XTestFakeMotionEvent(self.d, -1, point[0], point[1], 0)
        for down in (1, 0):
            self.x.XSync(self.d, 0)
            time.sleep(0.15)
            self.t.XTestFakeButtonEvent(self.d, 1, down, 0)
        self.x.XSync(self.d, 0)

    def close(self) -> None:
        self.x.XCloseDisplay(self.d)


def run(binary: str, dialogs: int, on_click: bool) -> list[str]:
    log = Log()
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler(log, page(dialogs, on_click)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with isolated_window.isolated_session() as env:
            url = f"http://127.0.0.1:{server.server_address[1]}/"
            process = subprocess.Popen(
                [binary, "--allow-private-ips", "--ui", url], env=env, cwd=env["HOME"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            pointer = Pointer(env["DISPLAY"])
            try:
                time.sleep(5)
                if on_click:
                    pointer.click(BUTTON)
                for _ in range(dialogs):
                    time.sleep(3)
                    pointer.click(OK)
                time.sleep(4)
            finally:
                pointer.close()
                process.kill()
                process.wait()
    finally:
        server.shutdown()
        server.server_close()
    effects = sum(1 for path, _ in log.posts if path == "/effect")
    results = [json.loads(body) for path, body in log.posts if path == "/result"]
    wanted = {"count": 1, "kids": 1, "stored": "1", "all": True}
    failures = []
    if effects != 1:
        failures.append(f"fetch POST sent {effects} times")
    if results != [wanted]:
        failures.append(f"state {results}, wanted [{wanted}]")
    return failures


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    binary = str(Path(argv[0]).resolve())
    failed = 0
    for on_click in (False, True):
        for dialogs in (1, 3):
            name = f"{'click' if on_click else 'load'} with {dialogs} dialog(s)"
            failures = run(binary, dialogs, on_click)
            failed += bool(failures)
            print(f"{'FAIL' if failures else 'ok'}: {name}{': ' if failures else ''}{'; '.join(failures)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
