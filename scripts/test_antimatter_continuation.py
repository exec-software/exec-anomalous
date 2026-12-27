"""The launcher must validate a fresh segment before advancing or asking the model."""

from copy import deepcopy
import json
import struct
import unittest
from unittest.mock import Mock, patch

import antimatter_local_model as model
import preview_native_antimatter as preview


def envelope(document):
    return json.dumps({"ok": True, "result": document}).encode()


class continuation_test(unittest.TestCase):
    def setUp(self):
        current = preview.created(preview.empty)
        self.chat = current["activeThreadId"]
        posted = preview.appended(current, self.chat, "user", "Which city?")
        self.parent = preview.appended(posted, self.chat, "assistant", "Paris")
        self.parent["drafts"][self.chat] = {"text": "Where?", "attachments": []}
        self.source = preview.created(self.parent)
        self.source["threads"][0]["title"] = "Other"
        self.source["drafts"][self.source["activeThreadId"]] = {"text": "Private", "attachments": []}
        self.source["pinned"] = [{"threadId": self.chat}]
        self.child = preview.continued(self.source, self.chat, 0, 2)
        self.guest = preview.session(Mock(), None, None)
        self.guest.keyboard_method = preview.thread_chat
        self.guest.request_id = 3

    def receive(self, status, document, method=preview.thread_chat, *, request_id=3, truncate=False):
        body = envelope(document)
        header = struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + len(body), status, len(body), request_id)
        self.guest.bridge.recv.side_effect = [header, body[:-1] if truncate else body, b""]
        return self.guest.receive(method)

    def test_nonactive_source_contributes_only_its_local_chat(self):
        self.assertNotEqual(self.source["activeThreadId"], self.chat)
        self.assertEqual(self.child, {
            "activeThreadId": self.chat, "pinned": [], "version": 1, "revision": 1,
            "drafts": {self.chat: {"text": "Where?", "attachments": []}},
            "threads": [{
                "anomalousContinuation": {"destination": 3, "page": 1,
                                          "threadId": self.chat, "revision": 4},
                "createdAt": 1, "id": self.chat, "title": "Which city?", "revision": 1,
                "messages": [
                    {"id": "anomalous-context-1", "role": "user", "content": "Which city?"},
                    {"id": "anomalous-context-2", "role": "assistant", "content": "Paris"},
                ],
            }],
        })
        self.assertEqual(self.source["threads"][0]["title"], "Other")
        self.assertEqual(self.source["threads"][1], self.parent["threads"][0])

    def test_context_survives_reopen_and_another_continuation(self):
        current = json.loads(envelope(self.child))["result"]
        question = preview.appended(current, self.chat, "user", "Where?")
        messages = preview.model_context(current, question, model, page=2)
        self.assertEqual([m["content"] for m in messages], ["Which city?", "Paris", "Where?"])
        self.assertEqual(preview.model_context(current, question, model, page=1), messages[-1:])
        self.assertEqual(preview.model_context(current, question, model), messages[-1:])
        again = preview.continued(question, self.chat, 2, 4)
        row = again["threads"][0]
        self.assertEqual(row["anomalousContinuation"]["page"], 3)
        self.assertEqual(row["messages"][-1]["id"], "anomalous-context-3")
        self.assertEqual([m["content"] for m in row["messages"]], [m["content"] for m in messages])
        self.assertEqual(again["drafts"], {})

    def test_context_keeps_a_contiguous_bounded_suffix(self):
        current = self.parent
        for i in range(19):
            current = preview.appended(current, self.chat, "user", str(i))
        row = current["threads"][0]
        self.assertEqual([m["content"] for m in preview.recent_messages(row, 22, 0, 15, 3072)],
                         [str(i) for i in range(4, 19)])
        row["messages"][-2]["content"] = "é" * 1535
        self.assertEqual(len(preview.recent_messages(row, 22, 0, 15, 3072)), 2)
        row["messages"][-2]["content"] += "é"
        self.assertEqual(len(preview.recent_messages(row, 22, 0, 15, 3072)), 1)
        for change in ({"id": "anomalous-local-22"}, {"id": "anomalous-local-01"},
                       {"role": "tool"}, {"content": "bad\x7f"}, {"extra": True}):
            row["messages"][-2] = {"id": "anomalous-local-21", "content": "ok", "role": "user", **change}
            self.assertEqual(len(preview.recent_messages(row, 22, 0, 15, 3072)), 1)

    def test_rejects_bound_or_opaque_source_and_invalid_context(self):
        for field in ("workspaceBinding", "directory"):
            self.parent["threads"][0][field] = None
            with self.assertRaises(ValueError):
                preview.continued(self.parent, self.chat, 0, 1)
            del self.parent["threads"][0][field]
        for draft in ({"text": "keep", "attachments": [1]}, {"text": "keep", "opaque": 0}):
            self.parent["drafts"][self.chat] = draft
            with self.assertRaises(ValueError):
                preview.continued(self.parent, self.chat, 0, 1)
        for page in (0, 1, 3, 25):
            with self.assertRaises(ValueError):
                preview.continued(self.child, self.chat, page, 4)
        self.child["threads"][0]["messages"][0]["id"] = "anomalous-context-3"
        with self.assertRaises(ValueError):
            preview.continued(self.child, self.chat, 2, 3)

    def test_refusals_leave_current_page_and_fingerprints_intact(self):
        self.receive(0, self.source, preview.load)
        fingerprints = self.guest.page_digests.copy()
        for method in (preview.history_chat, preview.load, preview.save, preview.assistant_stream):
            with self.assertRaises(ValueError):
                self.receive(9, self.child, method)
        for options in ({"request_id": 1}, {"truncate": True}):
            with self.assertRaises(ValueError):
                self.receive(9, self.child, **options)
        for malformed in ({}, {"threads": []}, {"threads": [{}]}, self.parent):
            with self.assertRaises(ValueError):
                self.receive(9, malformed)
        for key, value in (("page", 2), ("destination", 26), ("threadId", "wrong"), ("revision", 5)):
            wrong = deepcopy(self.child)
            wrong["threads"][0]["anomalousContinuation"][key] = value
            with self.assertRaises(ValueError):
                self.receive(9, wrong)
        for field, value in (("revision", True), ("drafts", {}), ("pinned", [{"threadId": self.chat}])):
            with self.assertRaises(ValueError):
                self.receive(9, {**self.child, field: value})
        self.assertEqual(self.guest.page_digests, fingerprints)
        self.assertEqual(self.guest.page, 0)
        self.assertEqual(self.guest.current_reply, envelope(self.source))

    def test_a_known_occupied_page_cannot_be_replaced(self):
        self.receive(0, self.source, preview.load)
        self.receive(8, self.parent)
        self.receive(7, self.source)
        with self.assertRaises(ValueError):
            self.receive(9, preview.continued(self.source, self.chat, 0, 1))
        self.receive(9, self.child)
        self.assertEqual(self.guest.page, 2)
        self.assertEqual(self.receive(7, self.parent), envelope(self.parent))
        self.assertEqual(self.receive(7, self.source), envelope(self.source))

    @patch("builtins.print")
    def test_continuation_alone_never_dispatches(self, _print):
        self.receive(0, self.source, preview.load)
        self.guest.remaining = 6
        self.guest.wait_for_input = Mock(side_effect=[True, False])
        self.guest.complete_turn = Mock()
        body = envelope(self.child)
        self.guest.bridge.recv.side_effect = [
            struct.pack("<8sHHHHQ", b"ANMRS001", 5, 24 + len(body), 9, len(body), 3), body]
        self.guest.edit_interactively(Mock(), envelope(self.source))
        self.guest.complete_turn.assert_not_called()
        self.assertEqual(self.guest.page, 2)
        self.assertTrue(self.guest.continued)
