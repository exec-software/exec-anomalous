"""Boot image, session renewal and keyboard publication checks independent of QEMU."""

from copy import deepcopy
import json
import struct
import unittest
from unittest.mock import Mock, patch

import preview_native_antimatter as preview


def envelope(state):
    return json.dumps({"ok": True, "result": state}).encode()


class boot_image_test(unittest.TestCase):
    @staticmethod
    def checksum(data):
        value = 0x811c9dc5
        for byte in data:
            value = ((value ^ byte) * 0x01000193) & 0xffffffff
        return value

    def image(self, length, memory=1 << 20):
        stage = b"stage"
        kernel = (b"ANMCVOL2 conversation_window_readback opt/anomalous-renderer-save "
                  b"opt/anomalous-renderer-conversation candidate_readback").ljust(length, b"K")
        sectors = (length + 511) // 512
        image = bytearray((3 + sectors) * 512)
        image[510:512] = b"\x55\xaa"
        struct.pack_into("<8sII", image, 512, b"THRESHLD", 1, 96)
        struct.pack_into("<Q5I", image, 512 + 24, 2, len(stage), 1, 0x10000, 0x10000, self.checksum(stage))
        struct.pack_into("<Q7I", image, 512 + 56, 3, length, memory, sectors,
                         0x30000, 0x100000, 0x100000 + length - 1, self.checksum(kernel))
        struct.pack_into("<I", image, 512 + 16, self.checksum(image[532:608]))
        image[1024:1024 + len(stage)] = stage
        image[1536:1536 + length] = kernel
        return image

    def test_streamed_kernel_checks_the_last_byte_but_excludes_sector_padding(self):
        length = 384 * 1024 + 1
        image = self.image(length)
        image[1536 + length] ^= 1
        preview.check_boot(image)
        image[1536 + length - 1] ^= 1
        with self.assertRaisesRegex(ValueError, "checksum mismatch"):
            preview.check_boot(image)

    def test_owned_kernel_must_end_before_user_code(self):
        # The final file byte can occupy the last supervisor page, or BSS
        # can use the entire extent after a small kernel.
        preview.check_boot(self.image(3 << 20, 3 << 20))
        preview.check_boot(self.image(512, 3 << 20))
        with self.assertRaisesRegex(ValueError, "3 MiB of resident memory"):
            preview.check_boot(self.image(512, (3 << 20) + 1))

    def test_streamed_kernel_extent_limits(self):
        preview.check_boot(self.image(512))
        with self.assertRaisesRegex(ValueError, "resident memory"):
            preview.check_boot(self.image(4 << 20, 64 << 20))
        with self.assertRaisesRegex(ValueError, "Invalid Threshold image layout"):
            preview.check_boot(self.image((4 << 20) + 1, 64 << 20))
        for offset, value in ((68, 511), (68, (64 << 20) + 1), (72, 2), (76, 0x38000),
                              (80, 0x200000), (84, 0x100200)):
            with self.subTest(offset=offset, value=value):
                invalid = self.image(512)
                struct.pack_into("<I", invalid, 512 + offset, value)
                struct.pack_into("<I", invalid, 512 + 16, self.checksum(invalid[532:608]))
                with self.assertRaisesRegex(ValueError, "Invalid Threshold image layout"):
                    preview.check_boot(invalid)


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

    def page_reply(self, status, reply, method=preview.history_chat, *, declared=None, request=2):
        size = len(reply) if declared is None else declared
        self.bridge.recv.side_effect = [
            struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + size, status, size, request), reply, b""]
        self.guest.request_id = 2
        return self.guest.receive(method)

    def test_history_page_changes_require_complete_correlated_publications(self):
        self.guest.keyboard_method = preview.history_chat
        body = envelope(preview.empty)
        for method in (preview.load, preview.save, preview.assistant_stream, preview.manage_chat):
            with self.assertRaises(ValueError):
                self.page_reply(8, body, method)
        for status, reply, options in [(7, body, {}), (8, b"", {}), (8, b"{}", {}),
                                       (8, body, {"request": 1}), (8, body, {"declared": len(body) + 1}),
                                       (8, body, {"declared": 16_385}), (9, body, {})]:
            with self.assertRaises(ValueError):
                self.page_reply(status, reply, **options)
        self.assertEqual(self.page_reply(3, b""), b"")
        self.assertEqual((self.guest.page, self.guest.page_digests), (0, {}))
        self.guest.page = preview.history_pages - 1
        with self.assertRaises(ValueError):
            self.page_reply(8, body)
        self.assertEqual(self.guest.page, preview.history_pages - 1)

    def test_history_open_does_not_seed_a_blank_primary_on_a_used_disk(self):
        self.guest.keyboard_method = preview.history_chat
        self.guest.monitor = Mock()
        self.guest.monitor.readline.return_value = b'{"QMP":true}'
        self.guest.command = Mock()
        self.guest.exchange = Mock(side_effect=[b"", envelope(preview.empty)])
        self.bridge.recv.return_value = b"ANMRDY01"
        self.assertEqual(self.guest.open(False, editing=True), envelope(preview.empty))
        self.assertEqual([call.args for call in self.guest.exchange.call_args_list],
                         [(preview.open_session,), (preview.load,)])

    def test_history_revisit_verifies_the_last_publication_on_that_page_only(self):
        self.guest.keyboard_method = preview.history_chat
        first = preview.created(preview.empty)
        second = preview.renamed(first, first["activeThreadId"], "Travel")
        self.page_reply(0, envelope(first), preview.load)
        self.page_reply(8, envelope(preview.empty))
        self.page_reply(0, envelope(first))
        self.page_reply(0, envelope(second))
        with self.assertRaises(ValueError):
            self.page_reply(7, envelope(second))
        self.assertEqual(self.guest.page, 1)
        self.page_reply(7, envelope(first))
        with self.assertRaises(ValueError):
            self.page_reply(8, envelope(first))
        self.assertEqual(self.guest.page, 0)
        self.page_reply(8, envelope(second))
        self.assertEqual(self.guest.page, 1)

    @patch("builtins.print")
    def test_navigation_that_looks_like_a_post_never_dispatches(self, _print):
        guest = self.guest
        guest.keyboard_method = preview.history_chat
        guest.request_id = 3
        guest.remaining = preview.frame_limit - 2
        guest.wait_for_input = Mock(side_effect=[True, False])
        guest.complete_turn = Mock()
        other = envelope(preview.appended(self.before, "notes", "user", "next"))
        self.bridge.recv.side_effect = [
            struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + len(other), 8, len(other), 3), other]
        guest.edit_interactively(Mock(), envelope(self.before))
        guest.complete_turn.assert_not_called()
        self.assertEqual(guest.page, 1)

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
            for method in preview.management_methods:
                self.assertEqual(preview.keyboard_change(self.before, envelope(state), method), action)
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
