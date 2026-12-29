#!/usr/bin/env python3
"""Measure real-site compatibility of the headless Cruor binary (stdlib only).

Runs one public page load per site with a 30 s limit, records wall time, max RSS
(RUSAGE_CHILDREN via a wrapper), load status, first JS error/missing API,
failed resources (when exposed), and an optional Chrome reference screenshot
outside the repo. Writes docs/blood-port/SITE-COMPAT.md with date and commit.
"""
from __future__ import annotations
import argparse, datetime, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "tools/site_compat_list.txt"
OUT = ROOT / "docs/blood-port/SITE-COMPAT.md"
SHOTS = Path("/tmp/opencode/site-compat-shots")

WRAPPER = r'''
import json, resource, subprocess, sys, time
timeout = float(sys.argv[1]); cmd = sys.argv[2:]
t0 = time.time()
try:
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    print(json.dumps({"rc": p.returncode, "stdout": p.stdout, "stderr": p.stderr,
                      "maxrss_kb": r.ru_maxrss, "ms": int((time.time()-t0)*1000), "timeout": False}))
except subprocess.TimeoutExpired as e:
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    out = (e.stdout or b""); err = (e.stderr or b"")
    if isinstance(out, bytes): out = out.decode(errors="replace")
    if isinstance(err, bytes): err = err.decode(errors="replace")
    print(json.dumps({"rc": 124, "stdout": out, "stderr": err,
                      "maxrss_kb": r.ru_maxrss, "ms": int((time.time()-t0)*1000), "timeout": True}))
'''

def load_sites():
    sites = []
    for line in LIST.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("|")
        if len(parts) == 3:
            sites.append((parts[0], parts[1], parts[2]))
    return sites

def run_cruor(binary: str, url: str, limit: float = 30.0):
    cmd = [sys.executable, "-c", WRAPPER, str(limit), binary, "open", "--json", url]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=limit + 8)
        return json.loads(p.stdout.strip().splitlines()[-1])
    except Exception as e:
        return {"rc": 125, "stdout": "", "stderr": str(e), "maxrss_kb": 0, "ms": 0, "timeout": False}

def parse_step(stdout: str):
    for line in reversed(stdout.splitlines()):
        line = line.strip()
        if line.startswith("{"):
            try:
                return json.loads(line)
            except Exception:
                pass
    return {}

def classify(step, run, url):
    raw_err = run.get("stderr") or ""
    text = ((step.get("result") or "") + " " + (step.get("error") or "") + " " + raw_err).lower()
    if "blood trap" in raw_err or "blood failure" in raw_err or (run.get("rc") not in (0, 1, 124)):
        line = ""
        for ln in raw_err.splitlines():
            if "blood trap" in ln or "blood failure" in ln:
                line = ln.strip()
                break
        return "roto", "crash: " + (line or f"rc={run.get('rc')}")[:160]
    if run.get("timeout") or run.get("rc") == 124:
        return "roto", "timeout 30s"
    blocked_words = ["http 403", "http 429", "http 503", "access denied", "just a moment",
                     "attention required", "captcha", "robot check", "unusual traffic",
                     "enable javascript and cookies", "blocked by egress", "forbidden",
                     "undecodable body"]
    for w in blocked_words:
        if w in text:
            return "bloqueado por el sitio", w
    if not step.get("ok"):
        return "roto", (step.get("error") or "open failed")[:120]
    result = step.get("result") or ""
    if not result.startswith("loaded "):
        return "roto", result[:120] or "no result"
    # Count visible text characters from snapshot lines.
    chars = 0
    for line in (step.get("snapshot") or "").splitlines():
        if line.startswith(("text ", "heading ", "link ", "button ", "row ")):
            chars += max(0, len(line) - 40)
    js_err = ""
    if "scripts: " in result:
        js_err = result.split("scripts: ", 1)[1].strip()
    if chars < 40:
        if js_err:
            return "roto", "blank + JS: " + js_err[:150]
        return "roto", "blank/near-blank (text<40)"
    if js_err:
        return "legible con defectos", "JS: " + js_err[:160]
    return "usable", ""

def chrome_shot(site_id: str, url: str):
    chrome = shutil.which("google-chrome-stable") or shutil.which("google-chrome") or shutil.which("chromium")
    if not chrome:
        return ""
    SHOTS.mkdir(parents=True, exist_ok=True)
    shot = SHOTS / f"{site_id}.png"
    if shot.exists() and shot.stat().st_size > 0:
        return str(shot)
    prof = tempfile.mkdtemp(prefix=f"cruor-chrome-{site_id}-")
    try:
        subprocess.run([chrome, "--headless=new", "--no-sandbox", "--disable-gpu",
                        "--hide-scrollbars", "--window-size=1024,768",
                        "--virtual-time-budget=8000", f"--user-data-dir={prof}",
                        f"--screenshot={shot}", url],
                       capture_output=True, timeout=25, check=False)
    except Exception:
        pass
    finally:
        shutil.rmtree(prof, ignore_errors=True)
    return str(shot) if shot.exists() and shot.stat().st_size > 0 else ""

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default="/home/jp/.cache/cruor-audit/net-security")
    ap.add_argument("--limit", type=float, default=30.0)
    ap.add_argument("--no-chrome", action="store_true")
    ap.add_argument("--out", default=str(OUT))
    args = ap.parse_args()
    sites = load_sites()
    if len(sites) != 30:
        sys.exit(f"expected 30 sites, got {len(sites)}")
    rows = []
    counts = {}
    for sid, cat, url in sites:
        run = run_cruor(args.binary, url, args.limit)
        step = parse_step(run.get("stdout", ""))
        cls, cause = classify(step, run, url)
        counts[cls] = counts.get(cls, 0) + 1
        shot = "" if args.no_chrome else chrome_shot(sid, url)
        js = ""
        result = step.get("result") or ""
        if "scripts: " in result:
            js = result.split("scripts: ", 1)[1].strip()
        rows.append({
            "id": sid, "cat": cat, "url": url, "class": cls, "cause": cause,
            "rc": run.get("rc"), "ms": run.get("ms", 0),
            "rss_mb": round((run.get("maxrss_kb") or 0) / 1024.0, 1),
            "ok": step.get("ok"), "result": result, "error": step.get("error", ""),
            "js": js, "failed": "n/d", "chrome": "sí" if shot else "no",
        })
        print(f"{sid:14s} {cls:22s} {run.get('ms',0):6d}ms {rows[-1]['rss_mb']:5.1f}MB {js[:70]}", flush=True)
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"],
                            capture_output=True, text=True).stdout.strip()
    date = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d")
    lines = [
        "# Compatibilidad con webs reales (30 sitios)",
        "",
        f"Fecha: {date}. Commit: `{commit}`. Binario: `{args.binary}` (headless, límite {int(args.limit)} s, una carga por sitio, sin login/formularios).",
        "Lista fija versionada: `tools/site_compat_list.txt`; script: `tools/site_compat.py`.",
        "Capturas Chrome de referencia (fuera del repo): `/tmp/opencode/site-compat-shots/` (solo referencia; el CLI headless de Cruor no expone PNG de URL).",
        "",
        "## Recuento",
        "",
    ]
    for k in ("usable", "legible con defectos", "roto", "bloqueado por el sitio"):
        lines.append(f"- **{k}**: {counts.get(k, 0)}")
    lines += ["", "## Resultados", "",
              "| Sitio | Categoría | Clase | Causa | Carga | ms | RSS MB | Error JS / API ausente | Recursos fallidos | Chrome |",
              "|---|---|---|---|---|---:|---:|---|---|---|"]
    for r in rows:
        res = (r["result"] or r["error"] or "").replace("|", "\\|")
        js = (r["js"] or "").replace("|", "\\|")
        cause = (r["cause"] or "").replace("|", "\\|")
        lines.append(f"| {r['id']} | {r['cat']} | {r['class']} | {cause[:120]} | {res[:110]} | {r['ms']} | {r['rss_mb']} | {js[:160]} | {r['failed']} | {r['chrome']} |")
    lines += ["", "## Notas de método", "",
              "- Tiempo y RSS: pared del proceso hijo (`open --json`) y `ru_maxrss` por hijo.",
              "- Recursos fallidos: `n/d` porque el CLI headless no expone el contador de subrecursos fallidos.",
              "- Clasificación: bloqueado por HTTP 403/429/503 o reto/captcha; roto si falla, timeout o texto < 40; legible con defectos si carga con error JS; usable si carga limpia.",
              "- Sin eludir captchas/bloqueos; sin login ni envío de formularios; User-Agent fijo del binario (sin datos personales)."]
    Path(args.out).write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("WROTE", args.out, "COUNTS", counts)

if __name__ == "__main__":
    main()
