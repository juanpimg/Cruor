"""Tests for tools/migrate_src_layout.py."""

from __future__ import annotations

import unittest

from tools import migrate_src_layout as layout


class MigrateSrcLayoutTests(unittest.TestCase):
    FILES = {"paint.blood": "paint", "agent_cli.blood": "browser", "sandbox_mode.blood": "sandbox"}

    def test_folder_follows_layer_name_prefix_and_test_owner(self) -> None:
        for name, folder in (
            ("paint.blood", "paint"),
            ("paint_tests.blood", "paint"),
            ("agent_cli.blood", "agent"),
            ("sandbox_mode.blood", "isolation"),
            ("js_tests_json.blood", "js"),
        ):
            self.assertEqual(layout.folder_of(name, self.FILES), folder, name)

    def test_a_new_test_follows_the_nearest_production_name(self) -> None:
        self.assertEqual(layout.folder_of("paint_shadow_blur_tests.blood", self.FILES), "paint")
        self.assertIsNone(layout.folder_of("zebra_tests.blood", self.FILES))

    def test_unknown_production_file_is_not_guessed(self) -> None:
        self.assertIsNone(layout.folder_of("brand_new.blood", self.FILES))

    def test_every_real_source_file_has_a_folder(self) -> None:
        self.assertEqual(layout.plan(layout.ROOT)[1], [])

    def test_rewrite_only_touches_moved_files(self) -> None:
        text = "blood/src/paint.blood blood/src/other.blood"
        self.assertEqual(layout.rewrite(text, {"paint.blood": "paint"}),
                         "blood/src/paint/paint.blood blood/src/other.blood")


if __name__ == "__main__":
    unittest.main()
