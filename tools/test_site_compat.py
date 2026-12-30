#!/usr/bin/env python3
"""Unit tests for tools/site_compat.py (no network, no Chrome, no Pillow)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_compat  # noqa: E402


class SiteCompatTest(unittest.TestCase):
    def test_list_has_30_unique_public_sites(self):
        sites = site_compat.load_sites()
        self.assertEqual(len(sites), 30)
        self.assertEqual(len({s[0] for s in sites}), 30)
        for sid, cat, url in sites:
            self.assertTrue(sid and cat and url.startswith("https://"), (sid, cat, url))

    def test_published_urls_lose_query_strings(self):
        self.assertEqual(site_compat.public_url("https://a.test/x.js?sid=secret#f"), "https://a.test/x.js")

    def test_crash_line(self):
        self.assertEqual(site_compat.crash_line(1, "landlock: enforced\n"), "")
        self.assertIn("bounds", site_compat.crash_line(133, "blood trap: bounds_check\n"))
        self.assertEqual(site_compat.crash_line(-9, ""), "rc=-9")


if __name__ == "__main__":
    unittest.main()
