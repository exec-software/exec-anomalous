"""Session renewal and keyboard publication checks independent of QEMU."""

from copy import deepcopy
import json
import struct
import unittest
from unittest.mock import Mock, patch

import preview_native_antimatter as preview


def envelope(state):
    return json.dumps({"ok": True, "result": state}).encode()


class session_test(unittest.TestCase):
    def setUp(self):
        self.bridge = Mock()
        self.guest = preview.session(self.bridge, None, None)
        self.guest.keyboard_method = preview.manage_chat
        self.before = preview.sample()
        self.before["revision"] = 5
        for row in self.before["threads"]:
            row["revision"] = 2
        self.before["pinned"] = [{"threadId": "notes"}]
        self.before["threads"][0]["workspaceBinding"] = {"grant": "opaque"}

    def test_renewal_preserves_ids_and_reserves_reply_and_close(self):
        for method in preview.keyboard_methods:
            with self.subTest(method=method):
                guest = preview.session(self.bridge, None, None)
                guest.keyboard_method = method
                guest.request_id = 49
                guest.remaining = 3 + int(method in preview.model_methods)
                self.assertTrue(guest.reserve_input())
                self.assertEqual(guest.renewals, 0)
                guest.send(method)
                self.bridge.recv.side_effect = [struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24, 4, 0, 51)]
                self.assertTrue(guest.reserve_input())
                self.bridge.sendall.assert_called_with(
                    struct.pack("<8sHHIQ", b"ANMRQ001", 5, 24, preview.renew_session, 51))
                self.assertEqual((guest.request_id, guest.remaining, guest.renewals), (51, 8, 1))
                guest.send(method)
                self.assertEqual((guest.request_id, guest.remaining), (52, 7))

    def test_no_credit_for_unverified_or_exhausted_renewal(self):
        for status, number, size in [(4, 5, 0), (0, 6, 0), (1, 6, 0), (4, 6, 1)]:
            guest = preview.session(self.bridge, None, None)
            guest.keyboard_method = preview.manage_chat
            guest.remaining, guest.request_id = 3, 5
            self.bridge.recv.side_effect = [
                struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + size, status, size, number)]
            with self.assertRaises(ValueError):
                guest.reserve_input()
            self.assertEqual((guest.remaining, guest.renewals), (2, 0))
        self.guest.remaining = 1
        self.guest.renewals = preview.maximum_renewals
        self.bridge.reset_mock()
        self.assertFalse(self.guest.reserve_input())
        self.bridge.sendall.assert_not_called()
        self.guest.send(preview.close_session)
        with self.assertRaises(ValueError):
            self.guest.send(preview.renew_session)

    @patch.object(preview.select, "select")
    def test_only_a_successful_window_close_can_end_the_input_wait(self, select_ready):
        for error in (None, BrokenPipeError(), ConnectionResetError()):
            for code in (0, 1):
                with self.subTest(error=error, code=code):
                    bridge = Mock()
                    guest = preview.session(bridge, None, None)
                    if isinstance(error, BrokenPipeError):
                        bridge.sendall.side_effect = error
                    bridge.recv.side_effect = error
                    bridge.recv.return_value = b""
                    process = Mock()
                    process.wait.return_value = code
                    if code:
                        with self.assertRaises(ValueError):
                            guest.wait_for_input(process)
                    else:
                        self.assertFalse(guest.wait_for_input(process))
                    process.wait.assert_called_once_with(timeout=20)
        select_ready.assert_called_with([bridge], [], [])

    @patch.object(preview.select, "select")
    def test_disconnect_during_a_reply_still_fails(self, select_ready):
        self.bridge.recv.side_effect = [b"A", ConnectionResetError()]
        self.guest.remaining = preview.frame_limit - 1  # After the initial load.
        process = Mock()
        with self.assertRaises(ConnectionResetError):
            self.guest.edit_interactively(process, envelope(self.before))
        select_ready.assert_called_once_with([self.bridge], [], [])
        process.wait.assert_not_called()

    def test_only_an_exact_post_can_dispatch(self):
        created = preview.created(self.before)
        self.assertEqual(created["threads"][0], {
            "id": "anomalous-chat-6", "title": "New Conversation", "messages": [],
            "revision": 1, "createdAt": 3,
        })
        renamed = preview.renamed(self.before, "notes", "Travel")
        self.assertEqual(renamed["threads"][1]["revision"], 3)
        self.assertEqual(renamed["activeThreadId"], "notes")
        draft = deepcopy(self.before)
        draft["revision"] += 1
        draft["drafts"]["notes"]["text"] = ""
        post = preview.appended(self.before, "notes", "user", "next")
        for state, action in [(created, "create"), (renamed, "rename"), (draft, "draft"), (post, "post")]:
            self.assertEqual(preview.keyboard_change(self.before, envelope(state), preview.manage_chat), action)
            if action in ("create", "rename"):
                for method in (preview.edit_draft, preview.compose_message, preview.compose_stream):
                    with self.assertRaises(ValueError):
                        preview.keyboard_change(self.before, envelope(state), method)
            for field, value in [("pinned", []), ("revision", 7), ("activeThreadId", None)]:
                with self.assertRaises(ValueError):
                    preview.keyboard_change(self.before, envelope({**state, field: value}), preview.manage_chat)
            state["threads"][-2]["workspaceBinding"] = {}
            with self.assertRaises(ValueError):
                preview.keyboard_change(self.before, envelope(state), preview.manage_chat)

    def test_empty_history_and_ordering_limits(self):
        self.assertEqual(preview.created(preview.empty)["threads"][0]["createdAt"], 1)
        self.assertEqual(preview.empty["threads"], [])
        for timestamp in (-1, 0.5, 9_007_199_254_740_990):
            self.before["threads"][0]["createdAt"] = timestamp
            with self.assertRaises(ValueError):
                preview.created(self.before)
        self.before["threads"][0].update(id="anomalous-chat-6", createdAt=3)
        with self.assertRaises(ValueError):
            preview.created(self.before)

    def test_title_and_draft_boundaries(self):
        for title in ["", " ", " a", "x ", "a\tb", "é", "x" * 65, "Field notes"]:
            with self.assertRaises(ValueError):
                preview.renamed(self.before, "notes", title)
        self.assertEqual(preview.renamed(self.before, "notes", "x" * 64)["revision"], 6)
        for text in [None, "x" * 1025, "a\nb"]:
            updated = deepcopy(self.before)
            updated["revision"] += 1
            updated["drafts"]["notes"]["text"] = text
            with self.assertRaises(ValueError):
                preview.keyboard_change(self.before, envelope(updated), preview.manage_chat)


if __name__ == "__main__":
    unittest.main()
