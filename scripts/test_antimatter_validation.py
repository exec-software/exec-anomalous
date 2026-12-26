"""An ambiguous guest publication must not authorize inference or a page switch."""

from copy import deepcopy
import json
import struct
import unittest
from unittest.mock import Mock

import preview_native_antimatter as preview


def envelope(state, ok=True):
    return json.dumps({"ok": ok, "result": state}, sort_keys=True).encode()


class guest_validation_test(unittest.TestCase):
    def setUp(self):
        self.before = preview.created(preview.empty)
        self.thread = self.before["activeThreadId"]
        self.post = preview.appended(self.before, self.thread, "user", "hello")
        self.guest = preview.session(Mock(), None, None)
        self.guest.keyboard_method = preview.compose_turn
        self.guest.provider = Mock(max_messages=16, max_prompt_bytes=3072)
        self.guest.exchange = Mock()

    def refuse_post(self, body):
        with self.assertRaises(ValueError):
            preview.keyboard_change(self.before, body, preview.thread_chat)
        with self.assertRaises(ValueError):
            self.guest.complete_turn(self.before, body)
        self.guest.provider.complete.assert_not_called()
        self.guest.exchange.assert_not_called()

    def test_success_and_document_numbers_have_exact_types(self):
        self.refuse_post(envelope(self.post, ok=1))
        for key, value in (("version", True), ("version", 1.0), ("revision", 2.0)):
            with self.subTest(key=key, value=value):
                self.refuse_post(envelope({**self.post, key: value}))

    def test_equal_python_values_are_distinct_in_the_nested_snapshot(self):
        # A different field order is harmless. A type change in an otherwise
        # identical thread must fail even when parsing the post independently.
        self.assertEqual(preview.keyboard_change(self.before, envelope(self.post), preview.thread_chat), "post")
        for value in (True, 1.0):
            altered = deepcopy(self.post)
            altered["threads"][0]["createdAt"] = value
            self.refuse_post(envelope(altered))
            with self.assertRaises(ValueError):
                preview.model_context(self.before, altered, self.guest.provider)

    def test_duplicate_names_and_nonfinite_numbers_fail_before_dispatch(self):
        valid = envelope(self.post)
        self.refuse_post(valid.replace(b'"ok": true', b'"ok": false, "ok": true'))
        self.refuse_post(valid.replace(b'"createdAt": 1', br'"creat\u0065dAt": 2, "createdAt": 1'))
        for number in (b"NaN", b"Infinity", b"-Infinity", b"1e9999"):
            with self.subTest(number=number), self.assertRaisesRegex(ValueError, "Nonfinite"):
                preview.guest_reply(valid.replace(b'"createdAt": 1', b'"createdAt": ' + number))

    def test_assistant_echo_cannot_change_an_unrelated_type(self):
        self.guest.provider.complete.return_value = "answer"
        reply = preview.appended(self.post, self.thread, "assistant", "answer")
        reply["threads"][0]["createdAt"] = True
        self.guest.exchange.return_value = envelope(reply)
        with self.assertRaisesRegex(ValueError, "Unexpected assistant save"):
            self.guest.complete_turn(self.before, envelope(self.post))
        self.guest.provider.complete.assert_called_once()
        self.guest.exchange.assert_called_once_with(preview.assistant_reply, b"answer")

    def test_ambiguous_continuation_preserves_page_and_source(self):
        guest = self.guest
        guest.keyboard_method = preview.thread_chat
        source = envelope(self.post)
        guest.current_reply = source
        guest.page_digests = {0: b"source"}
        child = preview.continued(self.post, self.thread, 0, 1)
        body = envelope(child).replace(b'"destination": 2', b'"destination": 3, "destination": 2')
        header = struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + len(body), 9, len(body), 2)
        guest.request_id = 2
        guest.bridge.recv.side_effect = [header, body]
        with self.assertRaisesRegex(ValueError, "Duplicate field"):
            guest.receive(preview.thread_chat)
        self.assertEqual((guest.page, guest.current_reply, guest.page_digests), (0, source, {0: b"source"}))
        self.assertFalse(guest.continued)


if __name__ == "__main__":
    unittest.main()
