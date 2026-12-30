#!/usr/bin/env python3
"""Metrics, thresholds, classes and causes for tools/site_compat.py.

The thresholds below were fixed before the measurement they classify.
"""
from __future__ import annotations

import re
from collections import Counter

USABLE = "usable"
DEFECTS = "legible con defectos"
BROKEN = "roto"
BLOCKED = "bloqueado por el sitio"
NO_REF = "sin referencia"
CLASSES = (USABLE, DEFECTS, BROKEN, BLOCKED, NO_REF)

# usable: recall and similarity at or above these, and no JS error.
USABLE_RECALL = 0.80
USABLE_SIMILARITY = 0.60
# roto: less than this share of Chrome's words recovered, or a blank viewport.
BROKEN_RECALL = 0.40
BLANK_INK = 0.005
CONTENT_INK = 0.02
# A reference with fewer words cannot measure text recovery.
MIN_REFERENCE_WORDS = 10
# Challenge phrases only count on short pages (articles may quote them).
CHALLENGE_MAX_WORDS = 150
BLOCK_STATUS = (401, 403, 429, 451, 503)
CHALLENGES = (
    "just a moment", "attention required", "verify you are human",
    "verifying you are human", "robot check", "unusual traffic",
    "access denied", "are you a robot", "enable javascript and cookies",
    "please verify you", "blocked by network security", "prove your humanity",
)
# Grid for the visual metric: 16x16 px cells of the 1024x768 viewport.
GRID = (64, 48)
CELL_DELTA = 32


def words(text: str) -> list[str]:
    return re.findall(r"\w+", (text or "").lower())


def text_recall(cruor: str, chrome: str):
    """Share of Chrome's visible words (with repeats) present in Cruor's."""
    ref = Counter(words(chrome))
    total = sum(ref.values())
    if total < MIN_REFERENCE_WORDS:
        return None
    got = Counter(words(cruor))
    return sum(min(n, got[w]) for w, n in ref.items()) / total


def is_ink(cell) -> bool:
    return any(255 - c > 8 for c in cell)


def cell_similarity(a: list, b: list) -> float:
    """Share of cells inked in either image whose mean colour matches."""
    used = [(x, y) for x, y in zip(a, b) if is_ink(x) or is_ink(y)]
    if not used:
        return 1.0
    same = sum(1 for x, y in used
               if max(abs(p - q) for p, q in zip(x, y)) < CELL_DELTA)
    return same / len(used)


def ink_ratio(cells: list) -> float:
    return sum(1 for c in cells if is_ink(c)) / len(cells) if cells else 0.0


def png_cells(path: str) -> list:
    from PIL import Image  # only the measurement needs Pillow
    with Image.open(path) as img:
        return list(img.convert("RGB").resize(GRID, Image.BOX).getdata())


def challenge(text: str) -> str:
    if len(words(text)) > CHALLENGE_MAX_WORDS:
        return ""
    low = (text or "").lower()
    return next((c for c in CHALLENGES if c in low), "")


def block_reason(status: int, text: str) -> str:
    if status in BLOCK_STATUS:
        return f"http {status}"
    return challenge(text)


def classify(m: dict) -> tuple[str, str]:
    """`m`: crash, timeout, cruor{status,error,text,js_errors,ink},
    chrome{ok,status,text,error,ink}, similarity, recall."""
    cruor, chrome = m.get("cruor") or {}, m.get("chrome") or {}
    if m.get("crash"):
        return BROKEN, f"crash: {m['crash']}"
    if m.get("timeout"):
        return BROKEN, "timeout"
    ref_block = block_reason(chrome.get("status", 0), chrome.get("text", "")) if chrome.get("ok") else ""
    mine_block = block_reason(cruor.get("status", 0), cruor.get("text", ""))
    if not mine_block and cruor.get("error", "").find("bot challenge") >= 0:
        mine_block = cruor["error"][cruor["error"].find("bot challenge"):]
    if mine_block:
        also = "también a Chrome" if ref_block or not chrome.get("ok") else "Chrome sí pasa"
        return BLOCKED, f"{mine_block} ({also})"
    if cruor.get("error"):
        if chrome.get("ok") and not ref_block:
            return BROKEN, f"carga: {cruor['error']}"
        return NO_REF, f"ni Cruor ni Chrome cargan: {cruor['error']}"
    if not chrome.get("ok"):
        return NO_REF, f"Chrome falló: {chrome.get('error', '')}"
    if ref_block:
        return NO_REF, f"Chrome bloqueado: {ref_block}"
    recall, sim = m.get("recall"), m.get("similarity")
    if cruor.get("ink", 0.0) < BLANK_INK and chrome.get("ink", 0.0) >= CONTENT_INK:
        return BROKEN, "captura en blanco"
    if recall is None or sim is None:
        return NO_REF, "referencia con muy poco texto"
    if recall < BROKEN_RECALL:
        return BROKEN, f"texto recuperado {recall:.2f}"
    why = []
    if recall < USABLE_RECALL:
        why.append(f"texto {recall:.2f}")
    if sim < USABLE_SIMILARITY:
        why.append(f"similitud {sim:.2f}")
    if cruor.get("js_errors"):
        why.append(f"errores JS {len(cruor['js_errors'])}")
    return (DEFECTS, ", ".join(why)) if why else (USABLE, "")


def js_cause(message: str) -> tuple[str, str]:
    msg = re.sub(r"^\{message: |\}$", "", message.strip())
    if re.match(r"(expected |unexpected )", msg, re.I):
        return "JS: error de sintaxis (parser)", "js parser/tokenizer"
    if msg.startswith("Failed to resolve module"):
        return "JS: módulo ES no resuelto", "js_module / browser (carga de módulos)"
    missing = re.match(r"(\S+) is not defined", msg)
    if missing:
        return f"JS: `{missing.group(1)}` no definido", "js builtins / js_web_apis"
    if "is not a function" in msg:
        return "JS: llamada a método ausente (not a function)", "js builtins / js_dom"
    if re.search(r"(step|memory|heap) (budget|limit)", msg, re.I):
        return "JS: presupuesto de pasos/heap agotado", "js interp"
    if re.search(r"cannot (read|set)|of (undefined|null)", msg, re.I):
        return "JS: acceso a propiedad de undefined/null", "js_dom (API DOM incompleta)"
    return f"JS: {msg[:60]}", "js"


def resource_cause(reason: str) -> tuple[str, str] | None:
    if reason.startswith("skipped: tracker"):
        return None
    if reason.startswith("not requested"):
        return "Recursos no pedidos (presupuesto o inserción por script)", "browser/nav_subresources"
    if reason.startswith("blocked: csp"):
        return "Recursos bloqueados por CSP", "core/csp"
    if reason.startswith("blocked: mixed"):
        return "Recursos bloqueados por contenido mixto", "core/mixed_content"
    if reason.startswith("http "):
        return "Subrecursos con HTTP >= 400", "net (cabeceras) / sitio"
    if reason.startswith("timeout"):
        return "Subrecursos con timeout", "net / browser/subres_batch"
    return f"Subrecursos: error de transporte ({reason.split(':')[0].split()[0]})", "net / pkg http"


def causes(site: dict) -> set[tuple[str, str]]:
    """Distinct (cause, module) pairs behind a site that is not usable."""
    cls, why = site["class"], site["cause"]
    if cls in (USABLE, NO_REF):
        return set()
    if cls == BLOCKED:
        return {("Bloqueo o reto anti-bot del sitio", "ninguno (sitio)")}
    out: set[tuple[str, str]] = set()
    if why.startswith("crash"):
        where = re.search(r"at (src/\S+?):\d+", why)
        out.add(("Crash (trap) del motor", where.group(1) if where else "motor"))
    elif why == "timeout":
        out.add(("Timeout: la carga no acaba en el límite", "browser / js / layout"))
    elif why.startswith("carga:"):
        out.add((f"Carga fallida: {why[7:67]}", "net / pkg http"))
    for message in site.get("js_errors", []):
        out.add(js_cause(message))
    for reason in site.get("resource_reasons", []):
        found = resource_cause(reason)
        if found:
            out.add(found)
    sim, recall = site.get("similarity"), site.get("recall")
    if sim is not None and sim < USABLE_SIMILARITY:
        out.add(("Disposición/pintado distinto de Chrome", "css / layout / paint"))
    if recall is not None and recall < USABLE_RECALL:
        out.add(("Texto visible perdido", "js (DOM generado) / css / layout"))
    return out


def top_causes(sites: list[dict], limit: int = 12) -> list[tuple[str, str, list[str]]]:
    table: dict[tuple[str, str], list[str]] = {}
    for site in sites:
        for key in causes(site):
            table.setdefault(key, []).append(site["id"])
    ranked = sorted(table.items(), key=lambda kv: (-len(kv[1]), kv[0]))
    return [(cause, module, ids) for (cause, module), ids in ranked[:limit]]
