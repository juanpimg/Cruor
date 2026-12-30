#!/usr/bin/env python3
"""Unit tests for tools/site_compat.py (no network, no Chrome)."""
import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("site_compat", ROOT / "tools/site_compat.py")
site_compat = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(site_compat)

class SiteCompatTest(unittest.TestCase):
    def test_list_has_30_unique_public_sites(self):
        sites = site_compat.load_sites()
        self.assertEqual(len(sites), 30)
        self.assertEqual(len({s[0] for s in sites}), 30)
        for sid, cat, url in sites:
            self.assertTrue(sid and cat and url.startswith("https://"), (sid, cat, url))

    def test_classify_blocked_roto_crash_usable_defect(self):
        step_ok = {"ok": True, "result": "loaded https://x · 200 · 984x100 · 3 links",
                   "snapshot": "\n".join(["text " + "a" * 60] * 2)}
        run_ok = {"rc": 0, "timeout": False, "stderr": "", "ms": 10}
        self.assertEqual(site_compat.classify(step_ok, run_ok, "https://x")[0], "usable")
        step_err = dict(step_ok)
        step_err["result"] += " · scripts: {message: WeakMap is not defined}"
        self.assertEqual(site_compat.classify(step_err, run_ok, "https://x")[0], "legible con defectos")
        blocked = {"ok": False, "result": "", "error": "http 403", "snapshot": ""}
        self.assertEqual(site_compat.classify(blocked, run_ok, "https://x")[0], "bloqueado por el sitio")
        crash = {"ok": False, "result": "", "error": "", "snapshot": ""}
        run_crash = {"rc": 101, "timeout": False, "stderr": "blood trap: bounds_check", "ms": 5}
        cls, cause = site_compat.classify(crash, run_crash, "https://x")
        self.assertEqual(cls, "roto")
        self.assertIn("crash", cause)
        timeout = {"ok": False, "result": "", "error": "", "snapshot": ""}
        self.assertEqual(site_compat.classify(timeout, {"rc": 124, "timeout": True, "stderr": "", "ms": 30000}, "https://x")[0], "roto")

    def test_parse_step_takes_last_json_line(self):
        step = site_compat.parse_step('noise\n{"step":0,"ok":true,"result":"loaded x"}\n')
        self.assertEqual(step["result"], "loaded x")
        self.assertEqual(site_compat.parse_step("no json"), {})

if __name__ == "__main__":
    unittest.main()
