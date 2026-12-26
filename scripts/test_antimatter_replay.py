"""Public synthetic checks for the three-page comparison. No VM or model required."""

from contextlib import redirect_stderr
from copy import deepcopy
from io import StringIO
import json
import struct
import sys
import unittest
from unittest.mock import Mock, patch

import antimatter_replay as workload
import compare_antimatter_receipts as receipts
import preview_native_antimatter as preview


def draft(document, text):
    saved = deepcopy(document)
    saved["revision"] += 1
    saved["drafts"][saved["activeThreadId"]] = {"attachments": [], "text": text}
    return saved


def synthetic_replay():
    # Predict the canonical envelopes from the keyboard edits. The comparator's
    # independent pins must still agree with the real KVM and TCG workload.
    run = workload.replay()
    seed = preview.sample()
    seed["threads"][0].update(title="New Conversation", messages=[])
    body = json.dumps(seed, separators=(",", ":")).encode()
    seed["revision"] = 1
    for thread in seed["threads"]:
        thread["revision"] = 1
    user = preview.appended(seed, "welcome", "user", workload.question)
    context = preview.model_context(seed, user, run, page=0)
    assistant = preview.appended(user, "welcome", "assistant", run.stream(context, lambda _: True))
    home = draft(assistant, workload.follow_up)
    new = preview.created(preview.empty)
    thread = new["activeThreadId"]
    named = preview.renamed(new, thread, "travel")
    other = draft(named, "work")
    child = preview.continued(home, "welcome", 0, 2)
    follow = preview.appended(child, thread, "user", workload.follow_up)
    context = preview.model_context(child, follow, run, page=2)
    answer = preview.appended(follow, thread, "assistant", run.stream(context, lambda _: True))

    def record(plan, states, requests):
        for i, ((_, page, method, status), state) in enumerate(zip(plan, states, strict=True)):
            reply = b"" if state is None else workload.encoded({"ok": True, "result": state})
            run.record(i + 2, method, status, page - 1, requests.get(i, b""), reply, state)

    record(workload.first_boot, [preview.empty, seed, seed, user, assistant, home, preview.empty, new,
                                 named, other, home, child, follow, answer, other, answer, other, home, home],
           {1: body})
    closed = {"authority_revoked": True, "resources_restored": True, "termination": "closed"}
    run.boots.append(dict(closed, program_tasks=58, commits=10, sector_writes=714, sector_flushes=20))
    run.observed.clear()
    record(workload.cold_boot, [home, other, answer, other, home, None, None, home],
           {5: b"{", 6: b'{"revision":99}'})
    run.boots.append(dict(closed, program_tasks=16, commits=0, sector_writes=0, sector_flushes=0))
    run.observed.clear()
    home_frame = "e55240762b57d355a40077a1cb58ca4529329b3e903ba869d59da68f57d9d234"
    run.frames.update(home=home_frame, reopen=home_frame,
                      page_1="c87f3df669700a2305587d03ce883d79347f915fe04940fbf2e447948156a5be",
                      page_2="9ae1019d37704285fcbbb4aee80eb1d04458b8f519cbc9dad663a2f63c9e74c6",
                      page_3="071c2821d71d4daa12cb1d1943e8334720f39e3d4c90c12f9a95753c5c70f889")
    reference = run.receipt(b"test", receipts.packages, False, b"test")
    reference["native"]["logical_disk_sha256"] = "8dc46aba68bcdfd7e39e9bab07595d64ec753e11f1b4eab87143a35dda736164"
    return reference


class replay_test(unittest.TestCase):
    def setUp(self):
        self.reference = synthetic_replay()
        self.other = {"schema": workload.schema, "target": "linux-elf",
                      "application": deepcopy(self.reference["application"])}

    def test_native_and_application_checks_are_separate(self):
        receipts.check_reference(self.reference)
        receipts.compare(self.reference, dict(self.reference, accelerator="kvm", boot_sha256="f" * 64), False)
        receipts.compare(self.reference, self.other, True)
        with self.assertRaises(ValueError):
            receipts.compare(self.reference, self.other, False)
        with self.assertRaises(ValueError):
            receipts.compare(self.reference, dict(self.other, schema=receipts.schema), True)

    def linux_host(self):
        candidate = self.other
        candidate["target"] = "linux-host-bridge"
        candidate["bridge"] = {
            "server_sha256": "8970f2dfe1cf907dbce108fb310f79a3fe361c807867d1fbe6b7735045d7eb95",
            "interpreter_sha256": "ca3174e628b80e06df23e44a32872ae3e3aa37750b0ef2b8f8903414c4c09c05",
            "server_starts": 6, "http_status": [200] * 24 + [400, 422, 200],
            "publications": ["none"] * 27,
        }
        for i in (2, 8, 12):
            candidate["bridge"]["publications"][i - 1] = "created"
        for i in (4, 5, 6, 9, 10, 13, 14):
            candidate["bridge"]["publications"][i - 1] = "replaced"
        errors = candidate["application"]["exchanges"][24:26]
        errors[0].update(reply_bytes=46, reply_sha256="125e51edbadfcf5215fdc67b798b7497688cbe9c6e0474740ab8f3ca033b3e86")
        errors[1].update(reply_bytes=72, reply_sha256="7833bbf59fe4c511681557a7faa61113fe937f1378fc3f8e953e38e298dc1f0a")
        return candidate

    def test_host_service_checks_never_replace_exact_application_comparison(self):
        host = self.linux_host()
        before = deepcopy(self.reference)
        receipts.compare_linux_bridge(self.reference, host)
        self.assertEqual(before, self.reference)
        with self.assertRaisesRegex(ValueError, "exchange 25"):
            receipts.compare(self.reference, host, True)
        with self.assertRaises(ValueError):
            receipts.compare_linux_bridge(self.reference, dict(host, target="linux-elf"))
        for i in range(27):
            changed = deepcopy(host)
            changed["application"]["exchanges"][i]["reply_sha256"] = "0" * 64
            with self.subTest(i=i), self.assertRaisesRegex(ValueError, f"exchange {i + 1} "):
                receipts.compare_linux_bridge(self.reference, changed)

    def test_host_service_requires_exact_status_and_publication_evidence(self):
        host = self.linux_host()
        for key in host["bridge"]:
            changed = deepcopy(host)
            del changed["bridge"][key]
            with self.subTest(key=key), self.assertRaises(ValueError):
                receipts.compare_linux_bridge(self.reference, changed)
        for field, i, value in [("http_status", 24, 422), ("http_status", 25, 400),
                                ("publications", 1, "none"), ("publications", 24, "replaced")]:
            changed = deepcopy(host)
            changed["bridge"][field][i] = value
            with self.subTest(field=field, i=i), self.assertRaises(ValueError):
                receipts.compare_linux_bridge(self.reference, changed)

    def test_shared_drift_and_missing_native_evidence_fail(self):
        for fields, value in [
            (("application", "exchanges", 25, "outcome"), "ok"),
            (("application", "turns", 1, "messages_sha256"), "0" * 64),
            (("native", "boots", 1, "sector_writes"), 1),
            (("native", "boots", 0, "authority_revoked"), 1),
            (("native", "frames_rgb24_sha256", "page_2"), ""),
            (("native", "logical_disk_sha256"), None),
        ]:
            changed = deepcopy(self.reference)
            parent = changed
            for key in fields[:-1]:
                parent = parent[key]
            parent[fields[-1]] = value
            with self.subTest(fields=fields), self.assertRaises(ValueError):
                receipts.compare(changed, changed, False)
            with self.assertRaises(ValueError):
                receipts.compare(changed, self.other, True)
            with self.assertRaises(ValueError):
                receipts.compare(self.reference, changed, False)

    def test_mismatch_identifies_wrong_step_without_echoing_content(self):
        for i, original in enumerate(self.other["application"]["exchanges"]):
            for key, value in original.items():
                candidate = deepcopy(self.other)
                candidate["application"]["exchanges"][i][key] = float(value) if type(value) is int else "other"
                with self.subTest(i=i, key=key), self.assertRaisesRegex(ValueError, f"exchange {i + 1} "):
                    receipts.compare(self.reference, candidate, True)
        for key in self.other["application"]:
            changed = deepcopy(self.other)
            changed["application"].pop(key)
            with self.assertRaises(ValueError):
                receipts.compare(self.reference, changed, True)

    def test_context_must_be_exact_and_cold_dispatch_is_forbidden(self):
        run = workload.replay()
        question = [{"role": "user", "content": workload.question}]
        seen = []
        run.stream(question, lambda value: seen.append(value) or True)
        self.assertEqual(seen, ["The c", workload.answers[0]])
        for invalid in [question, [], [*question, {"role": "user", "content": "work"}]]:
            with self.assertRaises(ValueError):
                run.stream(invalid, lambda _: self.fail("unexpected preview"))
        run.boots.append({})
        with self.assertRaises(ValueError):
            run.stream(question, lambda _: True)
        with self.assertRaises(ValueError):
            run.receipt(b"", {}, True, b"")

    def test_replay_never_opens_an_interactive_profile_or_model(self):
        for switches in ([], ["--self-test"], ["--receipt", "x"], ["--profile", "x", "--receipt", "y"],
                         ["--self-test", "--receipt", "x", "--runtime", "x", "--model", "y"],
                         ["--self-test", "--receipt", "x", "--threads"]):
            with self.subTest(switches=switches), patch.object(sys, "argv", ["preview", "--replay", *switches]), \
                    patch.object(preview, "prepare") as prepare, redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                preview.main()
            prepare.assert_not_called()

    def test_active_row_and_message_must_exist_before_recording(self):
        run = workload.replay()
        run.observed = [(0, 0, 0, 0)] * 3  # Next action is a post.
        for state in (preview.empty, preview.created(preview.empty)):
            with self.assertRaisesRegex(ValueError, "Missing"):
                run.record(5, preview.thread_chat, 0, 0, b"", b"{}", state)
        self.assertFalse(run.exchanges)

    def test_accepted_reply_must_match_a_retired_guest_request(self):
        run = workload.replay()
        run.turns = [{}, {}]
        run.observed = [(i, op, status, 1) for i, (_, _, op, status) in enumerate(workload.first_boot, 2)]
        rows = [dict(event="bridge.passed", request_id=i, method=op, reply_status=status,
                     reply_bytes=size, program_tasks=2, reply_publications=1,
                     authority_revoked=True, resources_restored=True)
                for i, op, status, size in run.observed]
        with self.assertRaisesRegex(ValueError, "disagrees"):
            run.finish_boot(rows[:-1], {}, b"")
        for key, value in (("reply_publications", True), ("authority_revoked", False), ("program_tasks", 4)):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "accounting at load"):
                run.finish_boot([{**rows[0], key: value}, *rows[1:]], {}, b"")
        self.assertFalse(run.boots)

    def test_expected_refusal_requires_bodyless_save_failure(self):
        guest = preview.session(Mock(), None, None)
        guest.replay = workload.replay()
        guest.replay_body = b"{"
        guest.request_id = 2
        for method, status, length in [(preview.load, 3, 0), (preview.save, 0, 1),
                                       (preview.save, 3, 1), (preview.save, 6, 0)]:
            guest.bridge.recv.return_value = struct.pack(
                "<8sHHHHQ", b"ANMRS001", 5, 24 + length, status, length, 2)
            with self.subTest(method=method, status=status, length=length), self.assertRaises(ValueError):
                guest.receive(method, expect_refusal=True)
        self.assertFalse(guest.replay.exchanges)
