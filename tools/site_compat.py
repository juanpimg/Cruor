#!/usr/bin/env python3
"""Measure real-site compatibility of the headless Cruor binary against Chrome.

One public page load per site and browser (no login, no forms, fresh empty
profile, no bot-evasion). Cruor runs `--capture`, whose scripts, layout and
paint run in the sandboxed renderer child as in `--ui`; Chrome gives the same-size screenshot and visible text. Screenshots stay
outside the repo; docs/blood-port/SITE-COMPAT.{md,json} get the results.
Needs Pillow for the visual metric.
"""
from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import site_compat_classify as rules  # noqa: E402
from site_compat_chrome import chrome_load, find_chrome  # noqa: E402

LIST = ROOT / "tools/site_compat_list.txt"
OUT_MD = ROOT / "docs/blood-port/SITE-COMPAT.md"
OUT_JSON = ROOT / "docs/blood-port/SITE-COMPAT.json"
SHOTS = Path("/tmp/opencode/site-compat-shots")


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


def crash_line(rc: int, stderr: str) -> str:
    for line in stderr.splitlines():
        if "blood trap" in line or "blood failure" in line:
            return line.strip()[:200]
    return "" if rc in (0, 1) else f"rc={rc}"


def run_cruor(binary: str, url: str, png: Path, limit: float) -> dict:
    """One `--capture` in an empty working directory and HOME."""
    with tempfile.TemporaryDirectory(prefix="cruor-compat-") as tmp:
        report_path = Path(tmp) / "out" / "report.json"
        report_path.parent.mkdir()
        env = {k: v for k, v in os.environ.items() if k in ("PATH", "LANG")}
        env["HOME"] = tmp
        png.unlink(missing_ok=True)
        start = time.monotonic()
        out = {"rc": 124, "timeout": False, "crash": "", "report": {}, "stderr": ""}
        try:
            proc = subprocess.run(
                [binary, "--capture", url, str(png), str(report_path)], cwd=tmp,
                env=env, capture_output=True, timeout=limit, check=False)
            out["rc"] = proc.returncode
            out["stderr"] = proc.stderr.decode(errors="replace")
            out["crash"] = crash_line(proc.returncode, out["stderr"])
        except subprocess.TimeoutExpired:
            out["timeout"] = True
        out["ms"] = int((time.monotonic() - start) * 1000)
        if report_path.exists():
            try:
                out["report"] = json.loads(report_path.read_text(errors="replace"))
            except json.JSONDecodeError:
                out["crash"] = out["crash"] or "invalid report JSON"
        elif not out["timeout"] and not out["crash"]:
            out["crash"] = f"no report (rc={out['rc']})"
        return out


def public_url(url: str) -> str:
    """Query strings can carry per-visit tokens: never publish them."""
    return re.split(r"[?#]", url)[0][:160]


def measure(site, run: dict, ref: dict, png: Path) -> dict:
    sid, cat, url = site
    report = run["report"]
    mine_cells = rules.png_cells(str(png)) if png.exists() else []
    ref_cells = rules.png_cells(ref["png"]) if ref.get("ok") else []
    cruor = {"status": report.get("status", 0), "error": report.get("error", ""),
             "text": report.get("text", ""), "js_errors": report.get("js_errors", []),
             "ink": rules.ink_ratio(mine_cells)}
    chrome = dict(ref, ink=rules.ink_ratio(ref_cells))
    similarity = rules.cell_similarity(mine_cells, ref_cells) if mine_cells and ref_cells else None
    recall = rules.text_recall(cruor["text"], ref["text"]) if ref.get("ok") and report else None
    cls, cause = rules.classify({
        "crash": run["crash"], "timeout": run["timeout"], "cruor": cruor,
        "chrome": chrome, "similarity": similarity, "recall": recall})
    requests = report.get("requests", [])
    skipped = report.get("not_requested", [])
    failed = [{"url": public_url(r["url"]), "reason": r["reason"]}
              for r in requests if r["failed"]]
    failed += [{"url": public_url(r["url"]), "reason": r["reason"]} for r in skipped]
    return {
        "id": sid, "category": cat, "url": url, "class": cls, "cause": cause,
        "similarity": None if similarity is None else round(similarity, 3),
        "recall": None if recall is None else round(recall, 3),
        "words": {"cruor": len(rules.words(cruor["text"])),
                  "chrome": len(rules.words(ref.get("text", "")))},
        "status": {"cruor": cruor["status"], "chrome": ref.get("status", 0)},
        "ms": run["ms"], "phases_ms": report.get("phases_ms", {}),
        "peak_rss_mb": round(report.get("peak_rss_kb", 0) / 1024.0, 1),
        "renderer_rss_mb": round(report.get("renderer_rss_kb", 0) / 1024.0, 1),
        "requested": len(requests), "failed_resources": failed,
        "resource_reasons": sorted({f["reason"] for f in failed}),
        "js_errors": [e[:200] for e in cruor["js_errors"]],
        "chrome_error": ref.get("error", ""),
    }


def markdown(meta: dict, rows: list[dict]) -> str:
    def cell(value) -> str:
        return ("—" if value is None else str(value)).replace("|", "\\|").replace("\n", " ")

    lines = [
        "# Compatibilidad con webs reales (30 sitios)", "",
        f"Fecha: {meta['date']}. Commit: `{meta['commit']}`. Chrome: {meta['chrome']}. "
        f"Límite de Cruor: {meta['limit_s']} s. Datos completos: `SITE-COMPAT.json`.", "",
        "Una carga por sitio y navegador, perfil vacío, sin login, formularios ni evasión "
        "de bloqueos. Lista: `tools/site_compat_list.txt`; script: `tools/site_compat.py`. "
        "Capturas (fuera del repo): `/tmp/opencode/site-compat-shots/`.", "",
        "## Umbrales (fijados antes de medir)", "",
        f"- **usable**: texto recuperado >= {rules.USABLE_RECALL}, similitud visual >= "
        f"{rules.USABLE_SIMILARITY} y sin errores JS.",
        f"- **roto**: crash, timeout, carga fallida que Chrome sí hace, viewport en blanco o "
        f"texto recuperado < {rules.BROKEN_RECALL}.",
        "- **legible con defectos**: el resto de cargas comparables.",
        "- **bloqueado por el sitio**: HTTP 401/403/429/451/503 o reto anti-bot en una página corta.",
        "- **sin referencia**: Chrome no sirve de referencia (bloqueado, falló o casi sin texto).",
        "- Similitud: fracción de celdas de 16x16 px con contenido (en cualquiera de las dos "
        "capturas 1024x768) cuyo color medio coincide.",
        "- Texto recuperado: fracción de las palabras de `innerText` de Chrome presentes en el "
        "texto maquetado por Cruor (página completa).", "",
        "## Recuento", "",
    ]
    for cls in rules.CLASSES:
        lines.append(f"- **{cls}**: {sum(1 for r in rows if r['class'] == cls)}")
    lines += ["", "## Resultados", "",
              "| Sitio | Clase | Motivo | Similitud | Texto | Pedidos | Fallidos | Errores JS | ms | RSS MB (padre + hijo) |",
              "|---|---|---|---:|---:|---:|---:|---:|---:|---|"]
    for r in rows:
        lines.append("| " + " | ".join(cell(v) for v in (
            r["id"], r["class"], r["cause"][:120], r["similarity"], r["recall"],
            r["requested"], len(r["failed_resources"]), len(r["js_errors"]),
            r["ms"], f"{r['peak_rss_mb']} + {r['renderer_rss_mb']}")) + " |")
    lines += ["", "## Causas principales (por sitios afectados)", "",
              "| # | Causa | Sitios | Módulo |", "|---:|---|---|---|"]
    for i, (cause, module, ids) in enumerate(rules.top_causes(rows), 1):
        lines.append(f"| {i} | {cell(cause)} | {len(ids)}: {', '.join(ids)} | {cell(module)} |")
    lines += ["", "## Límites", "",
              "- `--capture` usa la ruta de `--ui`: el padre descarga (sin Landlock) y el hijo sin red "
              "ejecuta JS, maqueta y pinta. Las unidades `vh` se calculan con 600 px de alto.",
              "- Errores JS: hasta 32 de la carga; no los de timers ni promesas rechazadas. Texto: hasta 300 kB.",
              "- Cruor concede 5 s de reloj virtual a timers/fetch; Chrome, `load` + 5 s reales.",
              "- Chrome se fija en `en-US` (como el `Accept-Language` de Cruor); la geolocalización por IP es la misma.",
              "- Chrome se fuerza a tema claro. Sus avisos de cookies no se cierran, y bajan la similitud.",
              "- Amazon respondió a Cruor HTTP 202 sin cuerpo (posible reto anti-bot, sin verificar); se cuenta como roto.",
              "- Chrome se identifica como headless y algún sitio puede tratarlo distinto.",
              "- Recursos: no se registran fallos al leer el cuerpo ni recursos de CSS (fuentes, fondos) "
              "que no llegan al cliente HTTP; solo se listan como no pedidos hasta 200 referencias del DOM.",
              "- Una sola carga: las páginas cambian entre visitas."]
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default="/home/jp/.cache/cruor-audit/p3-compat-tool")
    ap.add_argument("--limit", type=float, default=30.0)
    ap.add_argument("--only", default="", help="comma-separated ids; does not publish")
    args = ap.parse_args()
    sites = load_sites()
    if len(sites) != 30:
        sys.exit(f"expected 30 sites, got {len(sites)}")
    chrome = find_chrome()
    if not chrome:
        sys.exit("Chrome not found: there is no comparison without a reference")
    only = [s for s in args.only.split(",") if s]
    binary = str(Path(args.binary).resolve())
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"],
                            capture_output=True, text=True, check=True).stdout.strip()
    SHOTS.mkdir(parents=True, exist_ok=True)
    rows, version = [], ""
    for site in sites:
        if only and site[0] not in only:
            continue
        png = SHOTS / f"{site[0]}-cruor.png"
        run = run_cruor(binary, site[2], png, args.limit)
        ref = chrome_load(chrome, site[2], str(SHOTS / f"{site[0]}-chrome.png"))
        version = ref["version"] or version
        row = measure(site, run, ref, png)
        rows.append(row)
        print(f"{row['id']:14s} {row['class']:22s} sim={row['similarity']} "
              f"text={row['recall']} {row['ms']}ms {row['cause'][:80]}", flush=True)
    if only:
        print(json.dumps(rows, indent=1, ensure_ascii=False))
        return
    meta = {"date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d"),
            "commit": commit, "chrome": version, "limit_s": int(args.limit)}
    OUT_JSON.write_text(json.dumps({**meta, "sites": rows}, indent=1, ensure_ascii=False) + "\n",
                        encoding="utf-8")
    OUT_MD.write_text(markdown(meta, rows), encoding="utf-8")
    print("WROTE", OUT_MD, OUT_JSON)


if __name__ == "__main__":
    main()
