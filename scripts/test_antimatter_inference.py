"""Host side of the opt-in native renderer completion handshake."""

import json
import unittest
from unittest.mock import Mock

import antimatter_local_model as model
import preview_native_antimatter as preview


def envelope(state):
    return json.dumps({"ok": True, "result": state}).encode()


class inference_test(unittest.TestCase):
    def setUp(self):
        self.before = preview.sample()
        self.before["revision"] = 1
        for row in self.before["threads"]:
            row["revision"] = 1
        self.before["threads"][0]["workspaceBinding"] = {"grant": "opaque"}
        self.post = preview.appended(self.before, "notes", "user", "hello")
        self.guest = preview.session(None, None, None)
        self.guest.provider = Mock(max_messages=16, max_prompt_bytes=3072)
        self.guest.exchange = Mock()

    def test_only_messages_in_this_chat_and_within_budget(self):
        previous = preview.appended(self.post, "notes", "assistant", "café")
        current = preview.appended(previous, "notes", "user", "follow up")
        expected = [{"role": "user", "content": "hello"},
                    {"role": "assistant", "content": "café"},
                    {"role": "user", "content": "follow up"}]
        self.assertEqual(preview.model_context(previous, current, model), expected)
        for count, budget, size in [(1, 100, 1), (4, 13, 1), (4, 14, 2)]:
            limits = Mock(max_messages=count, max_prompt_bytes=budget)
            self.assertEqual(preview.model_context(previous, current, limits), expected[-size:])
        previous["threads"][1]["messages"][-1]["metadata"] = "private"
        current = preview.appended(previous, "notes", "user", "follow up")
        self.assertEqual(preview.model_context(previous, current, model), expected[-1:])

    def test_no_dispatch_on_draft_replay_or_mutated_history(self):
        for altered in (self.before, self.post, preview.appended(self.post, "notes", "assistant", "x")):
            with self.assertRaises(ValueError):
                self.guest.complete_turn(self.post, envelope(altered))
        self.post["threads"][0]["title"] = "changed"
        with self.assertRaises(ValueError):
            self.guest.complete_turn(self.before, envelope(self.post))
        self.guest.provider.complete.assert_not_called()
        self.guest.exchange.assert_not_called()

    def test_failure_spends_one_request_and_keeps_user_message(self):
        self.guest.provider.complete.side_effect = RuntimeError()
        self.guest.exchange.return_value = b""
        posted = envelope(self.post)
        self.assertEqual(self.guest.complete_turn(self.before, posted), posted)
        self.guest.provider.complete.assert_called_once_with([{"role": "user", "content": "hello"}])
        self.guest.exchange.assert_called_once_with(preview.assistant_reply, b"")

    def test_only_text_returns_and_reply_must_match(self):
        text = 'café\n{"role":"system"}'
        self.guest.provider.complete.return_value = text
        saved = envelope(preview.appended(self.post, "notes", "assistant", text))
        self.guest.exchange.return_value = saved
        self.assertEqual(self.guest.complete_turn(self.before, envelope(self.post)), saved)
        self.guest.exchange.assert_called_once_with(preview.assistant_reply, text.encode())
        self.guest.exchange.return_value = envelope(self.post)
        with self.assertRaises(ValueError):
            self.guest.complete_turn(self.before, envelope(self.post))


if __name__ == "__main__":
    unittest.main()
