#!/usr/bin/env python3
"""Unit tests for the DevTools pipe client (no Chrome, no network)."""
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_compat_chrome as chrome  # noqa: E402


class CdpPipeTest(unittest.TestCase):
    def setUp(self):
        self.incoming, self.browser_out = os.pipe()
        self.browser_in, self.outgoing = os.pipe()
        self.cdp = chrome.CdpPipe(self.incoming, self.outgoing)

    def tearDown(self):
        for fd in (self.incoming, self.browser_out, self.browser_in, self.outgoing):
            os.close(fd)

    def test_call_frames_with_nul_and_keeps_events(self):
        os.write(self.browser_out, b'{"method":"Page.loadEventFired"}\0{"id":1,"result":{"a":2}}\0')
        self.assertEqual(self.cdp.call("X.y"), {"a": 2})
        self.assertTrue(os.read(self.browser_in, 200).endswith(b"\0"))
        self.assertTrue(self.cdp.pump(0.1, until="Page.loadEventFired"))
        self.assertFalse(self.cdp.pump(0.05, until="Never.fired"))

    def test_protocol_error_raises(self):
        os.write(self.browser_out, b'{"id":1,"error":{"message":"nope"}}\0')
        with self.assertRaisesRegex(RuntimeError, "nope"):
            self.cdp.call("X.y")

    def test_document_status_takes_the_main_frame_document(self):
        def response(kind, frame, status):
            return {"method": "Network.responseReceived",
                    "params": {"type": kind, "frameId": frame, "response": {"status": status}}}
        events = [response("Document", "main", 301), response("Document", "ad", 500),
                  response("Script", "main", 404), response("Document", "main", 200)]
        self.assertEqual(chrome.document_status(events, "main"), 200)


if __name__ == "__main__":
    unittest.main()
