#!/usr/bin/env python3
"""Unit tests for tools/check_native_ids.py (Python only)."""
from __future__ import annotations

import contextlib
import importlib.util
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

MODULE_PATH = Path(__file__).with_name("check_native_ids.py")
_spec = importlib.util.spec_from_file_location("check_native_ids", MODULE_PATH)
checker = importlib.util.module_from_spec(_spec)
sys.modules["check_native_ids"] = checker
_spec.loader.exec_module(checker)


def registry_source(*entries: str) -> str:
    """Build a minimal native_ids.rs containing the given registry entries."""
    body = "\n".join(f"    {entry}," for entry in entries)
    return (
        "pub const NATIVE_IDS: NativeIdRegistry = NativeIdRegistry::new(&[\n"
        f"{body}\n"
        "]);\n"
    )


def host_source(*arms: str) -> str:
    """Build a minimal dom_vm_host.rs containing the given match arms."""
    body = "\n".join(f"            {arm}" for arm in arms)
    return (
        "impl WebDomHost {\n"
        "    fn call(&mut self, id: u16, args: &[Value]) -> JsResult<Value> {\n"
        "        match id {\n"
        f"{body}\n"
        "            _ => Err(unsupported(id)),\n"
        "        }\n"
        "    }\n"
        "}\n"
    )


class CheckNativeIdsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def run_checker(self, registry_text: str, host_text: str) -> tuple[int, str]:
        """Run main() against temporary copies, never the repository files."""
        registry_path = self.root / "native_ids.rs"
        host_path = self.root / "dom_vm_host.rs"
        registry_path.write_text(registry_text, encoding="utf-8")
        host_path.write_text(host_text, encoding="utf-8")
        output = io.StringIO()
        with (
            mock.patch.object(checker, "REGISTRY_PATH", registry_path),
            mock.patch.object(checker, "HOST_PATH", host_path),
            contextlib.redirect_stdout(output),
        ):
            code = checker.main()
        return code, output.getvalue()

    def test_clean_registry_and_host_pass(self) -> None:
        code, output = self.run_checker(
            registry_source('(350, 360, "element", "element ids")'),
            host_source("350..=360 => super::dom_elements::call(self, id, args),"),
        )
        self.assertEqual(code, 0)
        self.assertIn("check_native_ids: OK", output)

    def test_overlapping_registry_blocks_are_duplicates(self) -> None:
        code, output = self.run_checker(
            registry_source(
                '(350, 360, "element", "element ids")',
                '(355, 365, "shadow", "shadow ids")',
            ),
            host_source("350..=365 => super::dom_elements::call(self, id, args),"),
        )
        self.assertEqual(code, 1)
        self.assertIn("duplicate ids 355..=360: element and shadow", output)

    def test_host_id_without_registry_entry_is_a_gap(self) -> None:
        code, output = self.run_checker(
            registry_source('(350, 360, "element", "element ids")'),
            host_source("350..=365 => super::dom_elements::call(self, id, args),"),
        )
        self.assertEqual(code, 1)
        self.assertIn("gap 361..=365: routed by the host bridge, not registered", output)

    def test_registry_range_without_host_route_is_reported(self) -> None:
        code, output = self.run_checker(
            registry_source(
                '(350, 360, "element", "element ids")',
                '(400, 410, "media", "media ids")',
            ),
            host_source("350..=360 => super::dom_elements::call(self, id, args),"),
        )
        self.assertEqual(code, 1)
        self.assertIn("missing-host-route 400..=410 (media): no matching host arm", output)

    def test_one_id_claimed_by_two_host_owners_is_a_duplicate(self) -> None:
        code, output = self.run_checker(
            registry_source('(350, 360, "element", "element ids")'),
            host_source(
                "350..=360 => super::dom_elements::call(self, id, args),",
                "355..=365 => super::dom_shadow::call(self, id, args),",
            ),
        )
        self.assertEqual(code, 1)
        self.assertIn(
            "duplicate id 355: dom_elements(arm 0) and dom_shadow(arm 1)", output
        )


if __name__ == "__main__":
    unittest.main()
