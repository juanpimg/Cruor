#!/usr/bin/env python3
"""End-to-end Cruor net-security probe (normal and isolated) against 127.0.0.1.

Runs only with a throwaway HOME/XDG_* on a private X server (isolated_window).

Usage: python3 tools/netsec_e2e.py <cruor binary>
"""
import http.server, socketserver, struct, subprocess, sys, threading, zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import isolated_window  # noqa: E402

BINARY = str(Path(sys.argv[1]).resolve())
requests = []

def png_1x1():
    def chunk(tag, data):
        c = tag + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)
    raw = b"\x00\xff\x00\x00\xff"
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

PNG = png_1x1()

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        requests.append((self.path, dict(self.headers)))
        if self.path == "/page":
            body = b"<html><body><h1>E2E</h1><img src='/pixel.png'></body></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Set-Cookie", "sid=abc; Path=/; SameSite=Lax")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path == "/pixel.png":
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(PNG)))
            self.end_headers()
            self.wfile.write(PNG)
        else:
            self.send_response(404)
            self.end_headers()

class Server(socketserver.TCPServer):
    allow_reuse_address = True

srv = Server(("127.0.0.1", 0), Handler)
port = srv.server_address[1]
threading.Thread(target=srv.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{port}/page"

def run_ui(args):
    try:
        p = subprocess.run([BINARY] + args + [url], capture_output=True, text=True, timeout=6, env=ENV, cwd=ENV["HOME"])
        return p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or b"") + (e.stderr or b"")
        return "TIMEOUT", out.decode(errors="replace")

# Every Cruor process below runs with the throwaway profile and display.
with isolated_window.isolated_session() as ENV:
    # Normal mode: open CLI
    denied = subprocess.run([BINARY, "open", url], capture_output=True, text=True, timeout=30, env=ENV, cwd=ENV["HOME"])
    denied_reqs = list(requests); requests.clear()
    allowed = subprocess.run([BINARY, "--allow-private-ips", "open", url], capture_output=True, text=True, timeout=30, env=ENV, cwd=ENV["HOME"])
    allowed_reqs = list(requests); requests.clear()
    print("NORMAL DENIED_RC", denied.returncode, "REQUESTS", len(denied_reqs))
    print("NORMAL ALLOWED_RC", allowed.returncode, "REQUESTS", [p for p, _ in allowed_reqs])
    pixel = [h for p, h in allowed_reqs if p == "/pixel.png"]
    print("NORMAL PIXEL_COOKIE", pixel[0].get("Cookie") if pixel else None)
    assert denied.returncode != 0 and len(denied_reqs) == 0
    assert allowed.returncode == 0 and any(p == "/page" for p, _ in allowed_reqs)
    assert pixel and pixel[0].get("Cookie") == "sid=abc"

    # Isolated mode: --ui --isolated (window loop killed by timeout after load)
    iso_denied_rc, iso_denied_out = run_ui(["--ui", "--isolated"])
    iso_denied_reqs = list(requests); requests.clear()
    iso_ok_rc, iso_ok_out = run_ui(["--ui", "--isolated", "--allow-private-ips"])
    iso_reqs = list(requests); requests.clear()
    print("ISOLATED DENIED_RC", iso_denied_rc, "REQUESTS", len(iso_denied_reqs))
    print("ISOLATED DENIED_OUT", iso_denied_out.strip()[-200:])
    print("ISOLATED ALLOWED_RC", iso_ok_rc, "REQUESTS", [p for p, _ in iso_reqs])
    print("ISOLATED ALLOWED_OUT", iso_ok_out.strip()[-200:])
    iso_pixel = [h for p, h in iso_reqs if p == "/pixel.png"]
    print("ISOLATED PIXEL_COOKIE", iso_pixel[0].get("Cookie") if iso_pixel else None)
    srv.shutdown()
    assert len(iso_denied_reqs) == 0, "isolated default must deny loopback"
    assert any(p == "/page" for p, _ in iso_reqs), "isolated page must load"
    assert iso_pixel and iso_pixel[0].get("Cookie") == "sid=abc", "isolated cookie header"
    print("E2E_BOTH_OK")
