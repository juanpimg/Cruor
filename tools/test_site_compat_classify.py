#!/usr/bin/env python3
"""Unit tests for the tools/site_compat.py thresholds, classes and causes."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_compat_classify as rules  # noqa: E402

TEXT = " ".join(f"word{i}" for i in range(400))


def sample(**kw):
    m = {"crash": "", "timeout": False, "similarity": 0.9, "recall": 0.95,
         "cruor": {"status": 200, "error": "", "text": TEXT, "js_errors": [], "ink": 0.2},
         "chrome": {"ok": True, "status": 200, "text": TEXT, "error": "", "ink": 0.2}}
    for key, value in kw.items():
        if key in ("cruor", "chrome"):
            m[key] = dict(m[key], **value)
        else:
            m[key] = value
    return m


class ClassifyTest(unittest.TestCase):
    def cls(self, **kw):
        return rules.classify(sample(**kw))[0]

    def test_thresholds_are_inclusive_for_usable(self):
        self.assertEqual(self.cls(), rules.USABLE)
        self.assertEqual(self.cls(recall=rules.USABLE_RECALL, similarity=rules.USABLE_SIMILARITY), rules.USABLE)
        self.assertEqual(self.cls(recall=0.79), rules.DEFECTS)
        self.assertEqual(self.cls(similarity=0.59), rules.DEFECTS)
        self.assertEqual(self.cls(cruor={"js_errors": ["x is not defined"]}), rules.DEFECTS)

    def test_broken_by_cruor(self):
        self.assertEqual(self.cls(recall=0.39), rules.BROKEN)
        self.assertEqual(self.cls(cruor={"ink": 0.0}), rules.BROKEN)
        self.assertEqual(self.cls(crash="blood trap: bounds_check"), rules.BROKEN)
        self.assertEqual(self.cls(timeout=True), rules.BROKEN)
        # A load error Chrome does not have is ours, not a block.
        self.assertEqual(self.cls(cruor={"status": 200, "error": "undecodable body"}), rules.BROKEN)

    def test_blocked_by_site_is_not_broken_by_cruor(self):
        cls, why = rules.classify(sample(cruor={"status": 403, "error": "http 403"}))
        self.assertEqual(cls, rules.BLOCKED)
        self.assertIn("Chrome sí pasa", why)
        cls, why = rules.classify(sample(cruor={"status": 429, "error": "http 429"},
                                         chrome={"status": 429}))
        self.assertIn("también a Chrome", why)
        self.assertEqual(self.cls(cruor={"text": "Just a moment... verify you are human"}), rules.BLOCKED)
        # A long article quoting a challenge phrase is not a block.
        self.assertEqual(self.cls(cruor={"text": TEXT + " access denied"}), rules.USABLE)

    def test_declared_waf_challenge_is_a_block(self):
        m = sample()
        m["cruor"].update(status=202, error="Error: bot challenge: aws waf challenge", text="")
        cls, why = rules.classify(m)
        self.assertEqual(cls, rules.BLOCKED)
        self.assertTrue(why.startswith("bot challenge"), why)

    def test_without_reference_nothing_is_claimed(self):
        self.assertEqual(self.cls(chrome={"ok": False}), rules.NO_REF)
        self.assertEqual(self.cls(chrome={"status": 403}), rules.NO_REF)
        self.assertEqual(self.cls(recall=None), rules.NO_REF)

    def test_human_proof_page_in_reference_is_not_a_reference(self):
        self.assertEqual(self.cls(chrome={"text": "Prove your humanity. I am not a robot"}), rules.NO_REF)

    def test_module_resolution_errors_group_into_one_cause(self):
        self.assertEqual(rules.js_cause("{message: Failed to resolve module './a.js'}"),
                         rules.js_cause("{message: Failed to resolve module '/b.js'}"))

    def test_text_recall_counts_repeats(self):
        ref = "alpha " * 10 + "beta " * 10
        self.assertEqual(rules.text_recall("alpha " * 10, ref), 0.5)
        self.assertIsNone(rules.text_recall("alpha", "alpha beta"))

    def test_cell_similarity_ignores_shared_white(self):
        white, black = (255, 255, 255), (0, 0, 0)
        page = [black] * 2 + [white] * 98
        self.assertEqual(rules.cell_similarity(page, page), 1.0)
        self.assertEqual(rules.cell_similarity(page, [white] * 100), 0.0)

    def test_causes_group_by_site_and_module(self):
        rows = [{"id": i, "class": rules.DEFECTS, "cause": "", "similarity": 0.9, "recall": 0.9,
                 "js_errors": [f"{{message: expected TokenKind.{t}}}"],
                 "resource_reasons": ["skipped: tracker host"]}
                for i, t in (("a", "Colon"), ("b", "RParen"))]
        self.assertEqual(rules.top_causes(rows),
                         [("JS: error de sintaxis (parser)", "js parser/tokenizer", ["a", "b"])])

if __name__ == "__main__":
    unittest.main()
