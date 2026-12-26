#!/usr/bin/env python3
"""Preview the native Antimatter conversation reader on Linux.

Build with 'cargo xtask build-native-renderer-baseline'. Supply the two pinned
Matrix packages with --fixtures DIR or ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES.
The trusted local boot image is checked for Threshold integrity and the baseline
profile, not authenticated. No network adapter or host renderer is used.
With --edit, press F2 to edit the selected draft. Enter saves, Esc cancels.
With --chat, Ctrl+Enter also posts a user message locally. No model is connected.
With --inference, Ctrl+Enter posts and asks the pinned Qwen3 model on this Linux host.
With --stream, see the reply as it arrives and press Esc to stop it.
With --session, also use Ctrl+N to create a chat and F3 to rename one.
With --history, use F7 and F8 to move between 25 independent pages.
With --threads, use F9 to continue a local chat on a fresh page.
Use --self-test --replay --receipt FILE to repeat two fixed turns without a model.
"""

import argparse
from copy import deepcopy
from contextlib import ExitStack, contextmanager
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import resource
import select
import socket
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

from antimatter_baseline_volume import encrypted_volume


repo = Path(__file__).resolve().parents[1]
packages = {
    "conversations.re": ("conversation", 53_521,
                         "981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89"),
    "save.re": ("save", 129_328,
                "6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723"),
}
open_session, close_session = 0xfffffffe, 0xffffffff
load, save, edit_draft, compose_message, compose_turn, assistant_reply = 5, 6, 7, 8, 9, 10
compose_stream, assistant_stream = 11, 12
renew_session, manage_chat, history_chat, thread_chat = 13, 14, 15, 16
thread_continued = 9
page_methods = (history_chat, thread_chat)
history_pages = 25
page_steps = {7: -1, 8: 1}
management_methods = (manage_chat, *page_methods)
model_methods = {compose_turn: assistant_reply, compose_stream: assistant_stream,
                 manage_chat: assistant_stream, history_chat: assistant_stream, thread_chat: assistant_stream}
keyboard_methods = (edit_draft, compose_message, *model_methods)
frame_limit = 8  # Per allowance, including renewal or close.
maximum_renewals = 65_535
empty = {"activeThreadId": None, "drafts": {}, "pinned": [], "revision": 0,
         "threads": [], "version": 1}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def guest_reply(body):
    """Decode a successful conversation reply without losing ambiguous fields."""
    def unique_fields(pairs):
        fields = dict(pairs)
        require(len(fields) == len(pairs), "Duplicate field in guest reply.")
        return fields

    def finite(text):
        value = float(text)
        require(math.isfinite(value), "Nonfinite number in guest reply.")
        return value

    envelope = json.loads(body.decode("utf-8"), object_pairs_hook=unique_fields,
                          parse_constant=finite, parse_float=finite)
    require(isinstance(envelope, dict) and envelope.keys() == {"ok", "result"}
            and envelope["ok"] is True, "Invalid guest success envelope.")
    state = envelope["result"]
    require(isinstance(state, dict) and type(state.get("version")) is int and state["version"] == 1
            and type(state.get("revision")) is int and state["revision"] >= 0
            and isinstance(state.get("threads"), list) and isinstance(state.get("drafts"), dict)
            and isinstance(state.get("pinned"), list), "Invalid guest conversation document.")
    return envelope


def same_json(actual, expected):
    # Python equality treats True, 1 and 1.0 as equal, even in nested objects.
    return (json.dumps(actual, sort_keys=True, allow_nan=False)
            == json.dumps(expected, sort_keys=True, allow_nan=False))


def sample():
    def thread(name, title, created, *messages):
        return {"id": name, "title": title, "createdAt": created,
                "messages": [{"role": "assistant" if i % 2 else "user", "content": text}
                             for i, text in enumerate(messages)]}

    return {
        **empty,
        "activeThreadId": "welcome",
        "threads": [
            thread("welcome", "First steps", 2,
                   "What am I looking at?",
                   "This is the Antimatter reader in Anomalous. These are sample messages.",
                   "How do I switch chats?",
                   "Press Down to open the second conversation. Press Up to come back.",
                   "Can I scroll?",
                   "Yes. Press Page Down to read the rest of this conversation. "
                   "Use Page Up to return here.",
                   "Can I type a reply?",
                   "This preview is read only. The box below shows a draft saved with the chat."),
            thread("notes", "Field notes", 1,
                   "What should we bring on the hike?",
                   "Pack water, a trail map and a pencil. The lookout is a good place to sketch.",
                   "Which trail reaches the lookout?",
                   "Take the ridge path past the old stone wall. Turn left at the pine grove."),
        ],
        "drafts": {"notes": {"text": "Check the weather before we set out.", "attachments": []}},
    }


def checked_file(path, size):
    with path.open("rb") as stream:
        data = stream.read(size + 1)
    require(len(data) == size, f"Unexpected size for {path.name}.")
    return data


def check_boot(image, editing=False, chat=False, inference=False, stream=False, managing=False,
               history=False, threads=False):
    # Use the same manifest offsets and FNV-1a checks as Threshold. A fresh
    # build can relink the kernel without changing the pinned Matrix editions.
    def check_sum(data, expected):
        value = 0x811c9dc5
        for byte in data:
            value = ((value ^ byte) * 0x01000193) & 0xffffffff
        require(value == expected, "Threshold image checksum mismatch.")

    header = image[512:608]
    require(image[510:512] == b"\x55\xaa" and header[:8] == b"THRESHLD"
            and struct.unpack_from("<II", header, 8) == (1, 96), "Expected a Threshold image.")
    check_sum(header[20:], struct.unpack_from("<I", header, 16)[0])
    stage, size, count = struct.unpack_from("<QII", header, 24)
    start, length, memory, sectors, transfer, load_address, entry = struct.unpack_from("<Q6I", header, 56)
    # Threshold reuses the same low-memory buffer for each disk transfer.
    require(stage == 2 and 0 < count <= 127 and count == (size + 511) // 512
            and start == stage + count and 0 < length <= 4 * 1024 * 1024
            and length <= memory <= 64 * 1024 * 1024 and transfer == 0x30000
            and load_address == 0x100000 and load_address <= entry < load_address + length
            and sectors == (length + 511) // 512 and (start + sectors) * 512 <= len(image),
            "Invalid Threshold image layout.")
    # The native user image starts at 4 MiB, above both supervisor leaf tables.
    require(load_address + memory <= 0x400000,
            "Antimatter requires the kernel and BSS to fit in 3 MiB of resident memory.")
    check_sum(image[1024:1024 + size], struct.unpack_from("<I", header, 48)[0])
    kernel = image[start * 512:start * 512 + length]
    check_sum(kernel, struct.unpack_from("<I", header, 88)[0])
    require(all(marker in kernel for marker in (
        b"ANMCVOL2", b"conversation_window_readback", b"opt/anomalous-renderer-save",
        b"opt/anomalous-renderer-conversation", b"candidate_readback",
    )), "Expected the opt-in image from 'cargo xtask build-native-renderer-baseline'.")
    if editing:
        require(b"F2  Edit draft" in kernel, "Rebuild the baseline image to enable --edit.")
    if threads:
        require(b"F9  Continue" in kernel and b".thread_continued" in kernel,
                "Rebuild the baseline image to enable --threads.")
        history = True
    if history:
        require(b"F7 Prev   F8 Next" in kernel and b"ANMCHS01" in kernel,
                "Rebuild the baseline image to enable --history.")
    if managing or history:
        require(b"Ctrl+N  New" in kernel and b".session_renewed" in kernel,
                "Rebuild the baseline image to enable --session.")
    if stream or managing or history:
        require(b"Esc  Stop reply" in kernel, "Rebuild the baseline image to enable --stream.")
    if inference:
        require(b"Ctrl+Enter  Ask Qwen3" in kernel, "Rebuild the baseline image to enable --inference.")
    if chat:
        require(b"Ctrl+Enter  Post locally" in kernel, "Rebuild the baseline image to enable --chat.")


def prepare(args, work):
    # Keep all QEMU filenames relative to a private working directory. Neither
    # changes to the originals after verification nor commas in paths affect it.
    for name, (_, size, digest) in packages.items():
        data = checked_file(args.fixtures / name, size)
        require(sha256(data).hexdigest() == digest, f"Unexpected {name} identity.")
        (work / name).write_bytes(data)
    image = checked_file(args.image, 16 * 1024 * 1024)
    check_boot(image, getattr(args, "edit", False), getattr(args, "chat", False),
               getattr(args, "inference", False), getattr(args, "stream", False),
               getattr(args, "session", False), getattr(args, "history", False), getattr(args, "threads", False))
    if not getattr(args, "self_test", False) and any(
            getattr(args, mode, False) for mode in ("edit", "chat", "inference", "stream")):
        require(b".session_renewed" in image, "Rebuild the baseline image for continuous editing.")
    (work / "boot.img").write_bytes(image)
    print(f"Boot image SHA-256 {sha256(image).hexdigest()}", flush=True)


def appended(state, thread_id, role, text):
    """Predict the complete durable snapshot, including the new message."""
    expected = deepcopy(state)
    row = next((r for r in expected["threads"] if r["id"] == thread_id), None)
    require(row is not None, "Unknown conversation.")
    expected["revision"] += 1
    row["revision"] = row.get("revision", 0) + 1
    if role == "user":
        expected["activeThreadId"] = thread_id
        expected["drafts"].pop(thread_id, None)
        if not row["messages"] and row["title"] == "New Conversation":
            row["title"] = text if len(text) <= 42 else text[:42] + "…"
    row["messages"].append({"id": f"anomalous-local-{expected['revision']}",
                            "role": role, "content": text})
    return expected


def created(state):
    """Independently predict the new row and all unaffected application state."""
    expected = deepcopy(state)
    expected["revision"] += 1
    thread = f"anomalous-chat-{expected['revision']}"
    rows = expected["threads"]
    require(all(row["id"] != thread and type(row["createdAt"]) is int
                and 0 <= row["createdAt"] < 9_007_199_254_740_990 for row in rows),
            "Invalid new conversation identity or ordering.")
    order = max((row["createdAt"] for row in rows), default=0) + 1
    rows.insert(0, {"id": thread, "title": "New Conversation", "createdAt": order,
                    "revision": 1, "messages": []})
    expected["activeThreadId"] = thread
    return expected


def renamed(state, thread, title):
    expected = deepcopy(state)
    row = next((row for row in expected["threads"] if row["id"] == thread), None)
    require(row and isinstance(title, str) and title.isascii() and title.isprintable()
            and 0 < len(title) <= 64 and title.strip() == title and title != row["title"],
            "Invalid conversation title change.")
    row["title"] = title
    row["revision"] += 1
    expected["activeThreadId"] = thread
    expected["revision"] += 1
    return expected


def keyboard_change(previous, reply, method):
    """Match one complete guest publication before deciding whether to ask the model."""
    saved = guest_reply(reply)["result"]
    require(saved["revision"] == previous["revision"] + 1, "Unexpected keyboard save result.")
    rows = saved["threads"]
    if same_json(rows, previous["threads"]):
        drafts = previous["drafts"]
        changed = [key for key, draft in saved["drafts"].items() if not same_json(draft, drafts.get(key))]
        require(len(changed) == 1 and any(row["id"] == changed[0] for row in rows),
                "Expected a single draft update.")
        key = changed[0]
        expected = deepcopy(previous)
        expected["revision"] += 1
        text = saved["drafts"][key]["text"]
        require(isinstance(text, str) and len(text) <= 1024 and text.isascii() and text.isprintable(),
                "Invalid keyboard draft.")
        expected["drafts"].setdefault(key, {"attachments": []})["text"] = text
        require(same_json(saved, expected), "Unexpected change alongside draft.")
        return "draft"
    if method in management_methods and len(rows) == len(previous["threads"]) + 1:
        require(same_json(saved, created(previous)), "Unexpected new conversation.")
        return "create"
    thread = saved["activeThreadId"]
    row = next((r for r in rows if r["id"] == thread), None)
    old = next((r for r in previous["threads"] if r["id"] == thread), None)
    require(row and old, "Missing selected chat.")
    if method in management_methods and same_json(row["messages"], old["messages"]):
        require(same_json(saved, renamed(previous, thread, row["title"])), "Unexpected rename result.")
        return "rename"
    text = row["messages"][-1]["content"] if row["messages"] else None
    require(method != edit_draft and isinstance(text, str) and 0 < len(text) <= 1024
            and text.strip() == text and text.isascii() and text.isprintable()
            and same_json(saved, appended(previous, thread, "user", text)),
            "Unexpected message update.")
    return "post"


def linked_prefix(row, page):
    """Only the numbered prefix on its recorded destination can be context."""
    link = row.get("anomalousContinuation")
    if (page is None or row["id"] != "anomalous-chat-1" or not isinstance(link, dict)
            or link.keys() != {"page", "threadId", "revision", "destination"}
            or any(type(link[key]) is not int for key in ("page", "destination", "revision"))
            or not (1 <= link["page"] < link["destination"] == page + 1 <= history_pages)
            or not 0 < link["revision"] <= 9_007_199_254_740_990
            or not isinstance(link["threadId"], str)
            or not 1 <= len(link["threadId"].encode()) <= 256
            or any(ord(c) < 32 for c in link["threadId"])):
        return 0
    count = 0
    for message in row["messages"][:15]:
        if not isinstance(message, dict) or message.get("id") != f"anomalous-context-{count + 1}":
            break
        count += 1
    return count


def recent_messages(row, revision, page, count, remaining):
    """Stop at the first gap, foreign record, or exhausted budget."""
    prefix = linked_prefix(row, page)
    context = []
    messages = row["messages"]
    for index in range(len(messages) - 1, -1, -1):
        message = messages[index]
        if (len(context) >= count or not isinstance(message, dict)
                or message.keys() != {"role", "content", "id"}):
            break
        identifier, content = message["id"], message["content"]
        if index >= prefix:
            if not isinstance(identifier, str) or not identifier.startswith("anomalous-local-"):
                break
            suffix = identifier[len("anomalous-local-"):]
            if (not suffix.isascii() or not suffix.isdecimal() or len(suffix) > 16
                    or not 0 < int(suffix) <= revision or (page is not None and suffix[0] == "0")):
                break
            revision = int(suffix) - 1
        if message["role"] not in ("user", "assistant") or not isinstance(content, str):
            break
        if page is not None and (not content.strip() or any(
                (ord(c) < 32 and c not in "\n\t") or 127 <= ord(c) <= 159 for c in content)):
            break
        remaining -= len(content.encode())
        if remaining < 0:
            break
        context.append({"role": message["role"], "content": content})
    return context[::-1]


def continued(previous, thread, source, target):
    """Predict a complete fresh document using only the selected chat."""
    require(type(target) is int and 0 <= source < target < history_pages
            and type(previous["revision"]) is int and 0 < previous["revision"] <= 9_007_199_254_740_990,
            "Invalid continuation range.")
    row = next((r for r in previous["threads"] if r["id"] == thread), None)
    require(row and "workspaceBinding" not in row and "directory" not in row,
            "Ineligible continuation source.")
    draft = previous["drafts"].get(thread, {"text": ""})
    require(isinstance(draft, dict) and draft.keys() <= {"text", "attachments"}
            and isinstance(draft.get("text"), str) and draft.get("attachments", []) == [],
            "Cannot continue a rich draft.")
    messages = recent_messages(row, previous["revision"], source, 15, 3072)
    require(messages, "Missing local context.")
    result = created(empty)
    child = result["threads"][0]
    child.update(title=row["title"], anomalousContinuation={
        "threadId": thread, "page": source + 1, "revision": previous["revision"],
        "destination": target + 1,
    }, messages=[dict(message, id=f"anomalous-context-{i}")
                 for i, message in enumerate(messages, 1)])
    if draft["text"]:
        result["drafts"][child["id"]] = {"text": draft["text"], "attachments": []}
    return result


def model_context(previous, posted, provider, *, page=None):
    """Take a contiguous tail of plain local messages from the posted thread."""
    thread = posted["activeThreadId"]
    row = next((r for r in posted["threads"] if r["id"] == thread), None)
    require(row and row["messages"], "Missing user turn.")
    text = row["messages"][-1]["content"]
    require(isinstance(text, str) and 0 < len(text) <= 1024 and text == text.strip()
            and text.isascii() and text.isprintable()
            and same_json(posted, appended(previous, thread, "user", text)), "Unverified user turn.")
    context = recent_messages(row, posted["revision"], page, provider.max_messages, provider.max_prompt_bytes)
    require(context, "The new message did not fit the local model.")
    return context


def exact(stream, length):
    data = bytearray()
    while len(data) < length:
        block = stream.recv(length - len(data))
        require(block, "The guest closed COM2 before completing its reply.")
        data.extend(block)
    return bytes(data)


class reply_stream:
    """The guest acknowledges each preview before the next record is sent."""

    def __init__(self, bridge, request_id):
        self.bridge = bridge
        self.request_id = request_id
        self.sequence = 0
        self.sent = 0
        self.text = ""
        self.updated = 0.0
        self.updates = 0
        self.status = self.ack(0, 0)

    def ack(self, opcode, length):
        raw = exact(self.bridge, 24)
        magic, number, seq, used, code, reserved = struct.unpack("<8sQHHHH", raw)
        require((magic, number, seq, reserved) == (b"ANMSA001", self.request_id, self.sequence, 0)
                and (code in (1, 2) or (opcode, code) in ((0, 0), (1, 3)))
                and used == self.sent + (length if code == 0 else 0),
                "Invalid stream acknowledgement.")
        return code

    def record(self, opcode, chunk=b""):
        require(self.status == 0 and self.sequence < 1024 and len(chunk) <= 128,
                "Unexpected stream record.")
        self.sequence += 1
        data = struct.pack("<8sQHHHH128s", b"ANMST001", self.request_id, self.sequence,
                           self.sent, opcode, len(chunk), chunk)
        for start in range(0, len(data), 64):
            self.bridge.sendall(data[start:start + 64])
            time.sleep(.0005)
        self.status = self.ack(opcode, len(chunk))
        if self.status == 0:
            self.sent += len(chunk)
            self.updates += bool(chunk)
            self.updated = time.monotonic()
        return self.status == 0

    def progress(self, prefix, flush=False):
        if self.status:
            return False
        if not prefix.startswith(self.text) or len(prefix.encode()) > 2048:
            raise RuntimeError("Model changed or exceeded the preview.")
        self.text = prefix
        pending = prefix.encode()[self.sent:]
        # Coalesce bursts, show the first text promptly, and poll Esc even
        # during model startup. Never split a UTF-8 scalar across records.
        if not flush and (self.sent or not pending) and time.monotonic() - self.updated < .05:
            return True
        if not pending:
            return flush or self.record(0)
        while pending:
            end = min(len(pending), 128)
            while end < len(pending) and pending[end] & 0xc0 == 0x80:
                end -= 1
            if not self.record(0, pending[:end]):
                return False
            pending = pending[end:]
        return True

    def generate(self, provider, messages):
        if self.status == 0:
            try:
                answer = provider.stream(messages, self.progress)
                if not answer or answer != self.text:
                    raise RuntimeError("Incomplete model stream.")
                if self.progress(answer, flush=True):
                    self.record(1)
            except RuntimeError:
                if self.status == 0:
                    self.record(2)
        return self.text if self.status == 3 else ""


class session:
    def __init__(self, bridge, monitor, work, evidence=None):
        self.bridge = bridge
        self.monitor = monitor
        self.work = work
        self.request_id = 0
        self.remaining = frame_limit
        self.renewals = 0
        self.keyboard_method = edit_draft
        self.page = 0
        self.page_digests = {}
        self.empty_pages = set()
        self.current_reply = None
        self.continued = False
        self.test_moves = []
        self.test_continuations = []
        self.provider = None
        self.preview_updates = 0
        self.evidence = evidence
        self.replay = None
        self.refused_saves = []

    def command(self, action, **arguments):
        self.monitor.write(json.dumps({"execute": action, "arguments": arguments}).encode() + b"\n")
        self.monitor.flush()
        while True:
            reply = json.loads(self.monitor.readline(4096))
            if "event" not in reply:
                require("return" in reply, f"QEMU rejected {action}.")
                return

    def send(self, method, body=b""):
        require(not body or method == save or (method == assistant_reply and len(body) <= 2048),
                "Unexpected renderer request body.")
        if method != open_session:
            require(self.remaining > 0, "Renderer frame limit reached.")
            self.remaining -= 1
        self.request_id += 1
        request = struct.pack("<8sHHIQ", b"ANMRQ001", 5, 24 + len(body), method, self.request_id)
        started = time.monotonic_ns()
        self.bridge.sendall(request)
        # Leave time for the polled UART to drain during longer proposals.
        for start in range(0, len(body), 64):
            self.bridge.sendall(body[start:start + 64])
            time.sleep(0.0005)
        if self.replay is not None:
            self.replay_body = body
        return started

    def receive(self, method, *, expect_refusal=False):
        header = exact(self.bridge, 24)
        magic, version, size, status, length, number = struct.unpack("<8sHHHHQ", header)
        expected = {open_session: 4, renew_session: 4, close_session: 5}.get(method, 0)
        if expect_refusal:
            require(self.replay is not None and method == save, "Unexpected refusal test.")
            expected = 3
        moving = method == self.keyboard_method and method in page_methods and status in page_steps
        continuing = method == self.keyboard_method == thread_chat and status == thread_continued
        if moving or continuing:
            expected = status
        if (method in keyboard_methods and status in (1, 3)) or (method in model_methods.values() and status == 3):
            expected = status  # Unavailable input and rejected edits are bodyless.
        require((magic, version, size, status, number) ==
                (b"ANMRS001", 5, length + 24, expected, self.request_id)
                and (0 < length <= 16_384 if moving or continuing or expected == 0 else length == 0),
                f"Invalid or refused v5 reply to method {method} (status {status}).")
        if method in keyboard_methods and status == 1:
            self.continued = False
            return None
        reply = exact(self.bridge, length)
        state = None
        if reply and self.keyboard_method in page_methods:
            result = guest_reply(reply)
            state = result["result"]
            target = self.page + (page_steps[status] if moving else 0)
            if continuing:
                # F9 can create a segment, never post or invoke the model.
                require(self.current_reply, "Missing continuation source.")
                previous = guest_reply(self.current_reply)["result"]
                rows = state["threads"]
                require(len(rows) == 1 and isinstance(rows[0], dict),
                        "Invalid continuation document.")
                link = rows[0].get("anomalousContinuation")
                require(isinstance(link, dict) and type(link.get("destination")) is int
                        and isinstance(link.get("threadId"), str), "Invalid continuation destination.")
                target = link["destination"] - 1
                predicted = continued(previous, link["threadId"], self.page, target)
                require((target not in self.page_digests or target in self.empty_pages)
                        and same_json(state, predicted),
                        "Unexpected continuation publication.")
            require(0 <= target < history_pages, "History page out of range.")
            digest = sha256(reply).digest()
            if moving or method == load:
                require((state["revision"] > 0 or same_json(state, empty))
                        and self.page_digests.get(target, digest) == digest,
                        "Unexpected history page or changed conversation data.")
            # Only fingerprints of other pages survive a switch. Page-local
            # revisions and thread identifiers can legitimately overlap.
            if self.keyboard_method == thread_chat:
                self.current_reply = reply
                if (moving or method == load) and same_json(state, empty):
                    self.empty_pages.add(target)
                else:
                    self.empty_pages.discard(target)
            self.page_digests[target] = digest
            self.page = target
        self.continued = continuing
        if self.replay is not None and method not in (open_session, renew_session, close_session):
            self.replay.record(number, method, status, self.page, self.replay_body, reply, state)
        return reply

    def exchange(self, method, body=b""):
        started = self.send(method, body)
        reply = self.receive(method)
        if self.evidence is not None and method in (load, save):
            self.evidence["exchanges"].append({
                "method": "conversations:load" if method == load else "conversations:save",
                "request_bytes": len(body), "request_sha256": sha256(body).hexdigest(),
                "reply_bytes": len(reply), "reply_sha256": sha256(reply).hexdigest(),
            })
            self.evidence["elapsed_ns"].append(time.monotonic_ns() - started)
        return reply

    def reserve_input(self):
        # Leave room for a correction, optional completion and close. Never
        # interpose a renewal between a post and its one permitted completion.
        if self.remaining < 3 + int(self.keyboard_method in model_methods):
            if self.renewals == maximum_renewals:
                return False
            self.exchange(renew_session)
            self.renewals += 1
            self.remaining = frame_limit
        return True

    def open(self, pristine, editing=False):
        require(json.loads(self.monitor.readline(4096)).get("QMP"), "Missing QMP greeting.")
        self.command("qmp_capabilities")
        self.command("cont")
        require(exact(self.bridge, 8) == b"ANMRDY01", "Missing native renderer bridge.")
        self.exchange(open_session)
        reply = self.exchange(load)
        state = guest_reply(reply)["result"]
        if not pristine:
            require(not editing or state["threads"] or self.keyboard_method in management_methods,
                    "There are no chats with editable drafts.")
            # A history profile may have populated secondary pages while
            # its primary document is still absent. Never seed such a disk.
            require(state["revision"] > 0 or (self.keyboard_method in page_methods and same_json(state, empty)),
                    "Refusing to seed a nonblank disk.")
            return reply
        require(same_json(state, empty), "Expected an empty guest volume.")
        proposal = sample()
        if self.keyboard_method in model_methods:
            proposal["threads"][0].update(title="New Conversation", messages=[])
        elif self.keyboard_method == compose_message:
            proposal["threads"][0]["messages"][-1]["content"] = (
                "Press F2 to compose. Enter saves a draft. Ctrl+Enter posts it to this local chat. "
                "No model is connected.")
        elif editing:
            proposal["threads"][0]["messages"][-1]["content"] = (
                "In edit mode, use F2 to change a draft. Enter saves it and Esc cancels. "
                "Saving a draft does not send a message.")
        saved = self.exchange(save, json.dumps(proposal, separators=(",", ":")).encode())
        proposal["revision"] = 1
        for thread in proposal["threads"]:
            thread["revision"] = 1
        require(same_json(guest_reply(saved)["result"], proposal),
                "The saved sample differs from the proposed conversations.")
        require(self.exchange(load) == saved, "Reload did not reproduce the saved conversations.")
        return saved

    def frame(self):
        self.command("screendump", filename="frame.ppm")
        header = b"P6\n1024 768\n255\n"
        data = checked_file(self.work / "frame.ppm", len(header) + 1024 * 768 * 3)
        require(data.startswith(header), "Unexpected QEMU framebuffer geometry.")
        # The left rail must change when selecting a chat, and stay fixed
        # while scrolling the transcript. Check both against the full frame.
        pixels = memoryview(data)[len(header):]
        rail = sha256()
        for offset in range(0, len(pixels), 1024 * 3):
            rail.update(pixels[offset:offset + 275 * 3])
        return sha256(pixels).digest(), rail.digest()

    def navigate(self):
        first = self.frame()
        if self.evidence is not None:
            self.evidence["frames"]["initial"] = first[0].hex()
        for key, restore in [("down", False), ("up", True), ("pgdn", False), ("pgup", True)]:
            self.command("send-key", keys=[{"type": "qcode", "data": key}], **{"hold-time": 50})
            deadline = time.monotonic() + 8
            previous = None
            while time.monotonic() < deadline:
                time.sleep(0.12)
                current = self.frame()
                selection_changed = current[1] != first[1]
                if (previous == current and (current == first) == restore
                        and selection_changed == (key == "down")):
                    if self.evidence is not None:
                        self.evidence["frames"][key] = current[0].hex()
                    break
                previous = current
            else:
                raise ValueError(f"The guest did not repaint as expected after {key}.")
        return first

    def close(self, process):
        self.exchange(close_session)
        require(process.wait(timeout=20) == 33 and not self.bridge.recv(1), "Guest did not close cleanly.")

    def complete_turn(self, previous, reply):
        """Dispatch once after publication. Never replay on failure or cold open."""
        posted = guest_reply(reply)["result"]
        messages = model_context(previous, posted, self.provider,
                                 page=self.page if self.keyboard_method == thread_chat else None)
        if self.keyboard_method in (compose_stream, *management_methods):
            self.send(assistant_stream)
            timeout = self.bridge.gettimeout()
            try:
                self.bridge.settimeout(5)
                turn = reply_stream(self.bridge, self.request_id)
                text = turn.generate(self.provider, messages)
            finally:
                self.bridge.settimeout(timeout)
            saved = self.receive(assistant_stream)
            self.preview_updates = turn.updates
            if turn.status == 1:
                require(not saved, "The guest published a cancelled reply.")
                print("Reply cancelled. Your message is saved.", flush=True)
                return reply
        else:
            try:
                text = self.provider.complete(messages)
            except RuntimeError:
                text = ""  # Cancel the pending request without fabricating a response.
            saved = self.exchange(assistant_reply, text.encode())
        if not saved:
            print("No model reply saved. Your message is saved. No automatic retry.", flush=True)
            return reply
        require(text and same_json(guest_reply(saved)["result"],
                                   appended(posted, posted["activeThreadId"], "assistant", text)),
                "Unexpected assistant save result.")
        print(f"Reply saved at revision {posted['revision'] + 1}.", flush=True)
        return saved

    def wait_for_input(self, process):
        # A normal window close can race the next bodyless keyboard request.
        # If QEMU exits before draining it, the socket resets instead of
        # delivering EOF. Neither event acknowledges a save.
        try:
            self.send(self.keyboard_method)
            select.select([self.bridge], [], [])
            if self.bridge.recv(1, socket.MSG_PEEK):
                return True
        except (BrokenPipeError, ConnectionResetError):
            pass
        require(process.wait(timeout=20) == 0, "The editor exited unexpectedly.")
        return False

    def edit_interactively(self, process, current):
        print("Up/Down select a chat. F2 edits its draft. Enter saves and Esc cancels. "
              "Wait for Saved before closing QEMU.", flush=True)
        if self.keyboard_method == compose_message:
            print("Ctrl+Enter posts to the local conversation. No model is connected.", flush=True)
        inference = self.keyboard_method in model_methods
        if inference:
            print("Ctrl+Enter asks Qwen3 on this Linux host using recent messages in this chat.", flush=True)
        if self.keyboard_method in (compose_stream, *management_methods):
            print("Esc stops a streaming reply. Your posted message remains saved.", flush=True)
        if self.keyboard_method in management_methods:
            print("Ctrl+N creates a chat. F3 renames it. Ctrl+A selects all text.", flush=True)
        if self.keyboard_method in page_methods:
            print("F7/F8 switch history pages. Each opens independently. Every boot starts on page 1.",
                  flush=True)
        if self.keyboard_method == thread_chat:
            print("F9 continues the selected chat on the next unused page. The original stays saved.", flush=True)
        while self.reserve_input():
            if self.remaining == frame_limit:
                # The guest is idle after a successful renewal. Keep only
                # the current batch of diagnostics in the interactive log.
                (self.work / "boot.log").write_bytes(b"")
            if not self.wait_for_input(process):
                return
            # Once a reply starts, a disconnect is always a transport failure.
            page = self.page
            reply = self.receive(self.keyboard_method)
            if self.page != page:
                current = reply
                if self.continued:
                    print(f"Continued chat from page {page + 1}.", flush=True)
                print(f"History page {self.page + 1} of {history_pages}.", flush=True)
                continue
            if reply is None:
                print("Editing unavailable. Close QEMU to exit. The previous save is intact.", flush=True)
                require(process.wait() == 0, "The editor exited unexpectedly.")
                return None
            if not reply:
                if self.keyboard_method in page_methods:
                    print("The guest kept the previous save. See the window for details.", flush=True)
                    continue
                print("Update refused. Edit and retry, or press Esc to discard." if
                      self.keyboard_method != edit_draft else
                      "Draft not saved. Shorten it and press Enter, or press Esc to discard.", flush=True)
                continue
            previous = guest_reply(current)["result"]
            change = keyboard_change(previous, reply, self.keyboard_method)
            verb = {"post": "Posted locally at", "draft": "Saved",
                    "create": "Created chat at", "rename": "Renamed chat at"}[change]
            print(f"{verb} revision {previous['revision'] + 1}.", flush=True)
            current = reply
            if inference and change == "post":
                current = self.complete_turn(previous, reply)
        print("Session limit reached. Close QEMU and reopen your profile to continue.", flush=True)
        require(process.wait() == 0, "The editor exited unexpectedly.")

    def edit_test(self, reply, *, cancel_stream=False, history=None):
        # Keyboard methods carry no body. Only guest keystrokes choose
        # whether to save a draft or append a local user message.
        def key(chord):
            self.command("send-key", keys=[{"type": "qcode", "data": code}
                                          for code in chord.split("+")], **{"hold-time": 35})

        def repaint(before):
            previous = None
            deadline = time.monotonic() + 8
            while time.monotonic() < deadline:
                time.sleep(0.10)
                current = self.frame()
                if current != before and current == previous:
                    return current
                previous = current
            raise ValueError("The guest editor did not repaint after keyboard input.")

        def press(chord, before):
            key(chord)
            return repaint(before)

        expected = guest_reply(reply)
        requests = []

        def arm():
            before = self.frame()
            require(self.reserve_input(), "No remaining keyboard allowance.")
            self.send(self.keyboard_method)
            requests.append((self.request_id, self.keyboard_method))
            # The first arm enables F2. Later ones keep the Saved indicator
            # and local selection until the next key, with no extra repaint.
            if len(requests) == 1 and not self.test_moves:
                return repaint(before)
            time.sleep(0.20)
            return self.frame()

        def commit(frame, keys, thread, text, post=False):
            for chord in keys.split():
                frame = press(chord, frame)
            key("ctrl+ret" if post else "ret")
            saved = self.receive(self.keyboard_method)
            state = expected["result"]
            require(saved and keyboard_change(state, saved, self.keyboard_method)
                    == ("post" if post else "draft"), "Unexpected keyboard action.")
            if post:
                expected["result"] = appended(state, thread, "user", text)
            else:
                state["revision"] += 1
                state["drafts"][thread] = {"attachments": [], "text": text}
            require(saved and same_json(guest_reply(saved), expected), "The edited conversation differs.")
            return saved

        def move(chord, target):
            nonlocal expected
            arm()
            key(chord)
            page = self.receive(self.keyboard_method)
            require(page and self.page == target, "History navigation failed.")
            expected = guest_reply(page)
            self.test_moves.append((requests.pop()[0], target))
            if self.replay is not None and history:
                self.replay.frame(target, self.frame()[0])
            return page

        if history:
            # On a fresh boot, no edits or model dispatches are needed to
            # recover the exact contents of every page in the exercise.
            for target in (1, 2, 1, 0):
                move("f8" if target > self.page else "f7", target)
            if self.replay is not None:
                # Test failed writes only on the synthetic cold disk. The whole
                # logical volume must remain unchanged, including both slots.
                require(self.reserve_input(), "Missing replay refusal allowance.")
                for body in self.replay.invalid_updates:
                    self.send(save, body)
                    self.receive(save, expect_refusal=True)
                    self.refused_saves.append(self.request_id)
            require(self.page_digests == history and self.exchange(load) == reply,
                    "A history page changed across cold reopen.")
            return reply, requests

        first = arm()
        editing = press("f2", first)
        require(press("esc", press("x", editing)) == first, "Esc did not discard local changes.")
        require(press("ret", press("f2", first)) == first, "Unchanged Enter did not cancel.")
        require(not select.select([self.bridge], [], [], 0)[0], "Cancellation completed the request.")
        if self.keyboard_method in management_methods:
            def manage(frame, title=None, *, down=False):
                state = expected["result"]
                if title is None:
                    key("ctrl+n")
                    after = created(state)
                else:
                    if down:
                        frame = press("down", frame)
                    for chord in ["f3", "ctrl+a", *title]:
                        frame = press(chord, frame)
                    key("ret")
                    target = "welcome" if down else state["activeThreadId"]
                    after = renamed(state, target, title)
                saved = self.receive(self.keyboard_method)
                require(saved and keyboard_change(state, saved, self.keyboard_method)
                        == ("create" if title is None else "rename"), "Unexpected management action.")
                expected["result"] = after
                require(same_json(guest_reply(saved), expected), "Conversation management changed unrelated state.")

            if self.keyboard_method == thread_chat:
                def keys_for(text):
                    return "f2 " + " ".join("spc" if c == " " else c for c in text)

                def ask(frame, keys, text):
                    nonlocal expected
                    previous = expected["result"]
                    posted = commit(frame, keys, previous["activeThreadId"], text, post=True)
                    saved = self.complete_turn(previous, posted)
                    requests.append((self.request_id, assistant_stream))
                    expected = guest_reply(saved)
                    last = expected["result"]["threads"][0]["messages"][-1]
                    if self.replay is not None:
                        require(self.preview_updates == 2, "Fixed turn did not stream both segments.")
                    require(self.preview_updates and last["role"] == "assistant"
                            and "paris" in last["content"].lower(), "Unexpected model answer.")
                    return saved

                question = "name the capital of france"
                ask(first, keys_for(question), question)
                follow_up = "what city did you just name"
                home = commit(arm(), keys_for(follow_up), "welcome", follow_up)
                move("f8", 1)
                manage(arm())
                if self.replay is not None:
                    manage(arm(), "travel")
                other = commit(arm(), "f2 w o r k", "anomalous-chat-1", "work")
                require(move("f7", 0) == home, "Source changed before continuation.")
                arm()
                key("f9")
                saved = self.receive(thread_chat)
                require(self.continued and self.page == 2 and saved
                        and same_json(guest_reply(saved)["result"], continued(
                            expected["result"], "welcome", 0, 2)), "Unexpected continuation.")
                self.test_continuations.append((self.request_id, 0, 2))
                expected = guest_reply(saved)
                answer = ask(arm(), "f2", follow_up)
                require(move("f7", 1) == other and move("f8", 2) == answer
                        and move("f7", 1) == other and move("f7", 0) == home
                        and self.exchange(load) == home, "A continuation changed another page.")
                history.update(self.page_digests)
                return home, requests

            if history is not None:
                home = commit(first, "f2 k e e p", "welcome", "keep")
                question = "name the capital of france"
                for target, title, draft in [(1, "travel", question), (2, "work", "private")]:
                    move("f8", target)
                    require(same_json(expected["result"], empty), "A new page inherited conversation state.")
                    manage(arm())
                    thread = expected["result"]["activeThreadId"]
                    require(thread == "anomalous-chat-1", "New thread identity was not page-local.")
                    manage(arm(), title)
                    keys = " ".join("spc" if c == " " else c for c in draft)
                    commit(arm(), "f2 " + keys, thread, draft)
                move("f7", 1)
                previous = deepcopy(expected["result"])
                posted = commit(arm(), "f2", thread, question, post=True)
                saved = self.complete_turn(previous, posted)
                requests.append((self.request_id, assistant_stream))
                answer = guest_reply(saved)["result"]["threads"][0]["messages"][-1]["content"]
                require(self.preview_updates and "paris" in answer.lower(), "Unexpected page-local answer.")
                move("f8", 2)
                require(move("f7", 1) == saved and move("f7", 0) == home and self.exchange(load) == home,
                        "A page change modified another conversation.")
                history.update(self.page_digests)
                return home, requests

            # Two renewals, two prompts and three separate drafts in one VM.
            cancelled = press("esc", press("x", press("ctrl+a", press("f3", first))))
            require(cancelled == first, "Cancelling the title changed the chat.")
            commit(first, "f2 k e e p", "welcome", "keep")
            manage(arm())
            thread = expected["result"]["activeThreadId"]
            manage(arm(), "travel")
            question = "name the capital of france"
            keys = " ".join("spc" if c == " " else c for c in question)
            commit(arm(), "f2 " + keys, thread, question)
            manage(arm(), "home", down=True)
            manage(arm())
            manage(arm(), "work")
            for chords, text in [("down f2", question), ("f2 m o r e", "more")]:
                previous = deepcopy(expected["result"])
                posted = commit(arm(), chords, thread, text, post=True)
                saved = self.complete_turn(previous, posted)
                requests.append((self.request_id, assistant_stream))
                require(saved != posted and self.preview_updates, "Expected a streamed answer.")
                expected = guest_reply(saved)
                if text == question:
                    answer = expected["result"]["threads"][1]["messages"][-1]["content"]
                    require("paris" in answer.lower(), "Unexpected local model answer.")
            require(self.renewals >= 2 and self.exchange(load) == saved,
                    "Continuous editing or conversation reload failed.")
            return saved, requests
        if cancel_stream:
            # Use the same worker after cold reopen. Stop on a guest-visible
            # prefix, even if further deltas have already reached the host.
            posted = commit(first, "f2 m o r e", "welcome", "more", post=True)
            messages = model_context(guest_reply(reply)["result"], expected["result"], self.provider)
            self.send(assistant_stream)
            turn = reply_stream(self.bridge, self.request_id)

            def interrupt(prefix):
                if not turn.progress(prefix):
                    return False
                if turn.updates:
                    key("esc")
                    time.sleep(.15)
                    return turn.record(0)
                return True

            try:
                self.provider.stream(messages, interrupt)
            except RuntimeError:
                pass  # The terminal acknowledgement must still prove guest cancellation.
            require(turn.updates == 1 and turn.status == 1 and self.receive(assistant_stream) == b"",
                    "Esc did not stop the model after the first preview.")
            require(self.exchange(load) == posted, "A cancelled reply changed the post.")
            return posted, requests
        if self.keyboard_method in model_methods:
            question = "name the capital of france"
            keys = " ".join("spc" if c == " " else c for c in question)
            draft = commit(first, "f2 " + keys, "welcome", question)
            posted = commit(arm(), "f2", "welcome", question, post=True)
            saved = self.complete_turn(guest_reply(draft)["result"], posted)
            requests.append((self.request_id, model_methods[self.keyboard_method]))
            if self.keyboard_method == compose_stream:
                require(self.preview_updates >= 2, "Expected separate streaming updates.")
            require(saved != posted and "paris" in
                    guest_reply(saved)["result"]["threads"][0]["messages"][-1]["content"].lower(),
                    "The pinned local model did not answer the guest question.")
        else:
            commit(first, "f2 shift+s a v t left delete e shift+1 home shift+apostrophe end "
                   "shift+apostrophe", "welcome", '"Save!"')
        if self.keyboard_method == compose_message:
            # Replace a draft, trim the post, then post an unchanged saved draft
            # in the other chat. Nothing on the wire supplies a role or content.
            commit(arm(), "down f2 ctrl+a spc h i shift+1 spc", "notes", "hi!", post=True)
            saved = commit(arm(), "up f2", "welcome", '"Save!"', post=True)
        elif self.keyboard_method == edit_draft:
            commit(arm(), "down f2 ctrl+a a 9 dot", "notes", "a9.")
            # Local selection must survive a save without changing activeThreadId.
            saved = commit(arm(), "f2 backspace home right delete b shift+slash", "notes", "ab?")
        require(self.exchange(load) == saved, "Reload changed the edited conversations.")
        return saved, requests


def verify_shutdown(log, seeded, edits, guest, frame):
    keyboard_method, renewals = guest.keyboard_method, guest.renewals
    moves, continuations = guest.test_moves, guest.test_continuations
    refused_saves = guest.refused_saves
    rows = [json.loads(line) for line in log.read_bytes().splitlines()
            if line.startswith(b'{"schema":1,"event":"kernel.native_setup_bridge_test.')]
    end = rows[-1] if rows else {}
    loads = 1 + seeded + bool(edits or moves) + len(moves)
    saves = int(seeded) + len(edits)
    continued_ids = {number for number, _, _ in continuations}
    events = [(r["request_id"], r["source"], r["page"]) for r in rows
              if r["event"].endswith(".thread_continued") and r["verified"]]
    require(events == list(continuations), "Continuation targets differed.")
    secondary = 0
    if moves or continuations:
        selected = [(r["request_id"], r["page"]) for r in rows
                    if r["event"].endswith(".history_page") and r["verified"]]
        steps = [(r["request_id"], r["reply_status"]) for r in rows
                 if r["event"].endswith(".passed") and r["method"] == keyboard_method
                 and r["program_tasks"] == 2 and r["reply_publications"] == 1]
        timeline = sorted([*moves, *((number, page) for number, _, page in continuations)])

        def page_at(number):
            return next((page for move, page in reversed(timeline) if move <= number), 0)

        require(selected == list(moves) and steps == [
            (number, 7 if target < page_at(number - 1) else 8) for number, target in moves
        ], "History page read or publication differed.")
        secondary = sum(page_at(number) != 0 for number, _ in edits)
    cancelled = keyboard_method == compose_stream and bool(edits) and not seeded
    if cancelled:
        refusals = [r for r in rows if r["event"].endswith(".passed") and r["reply_status"] != 0]
        require(len(refusals) == 1 and refusals[0]["request_id"] == edits[-1][0] + 1
                and refusals[0]["method"] == assistant_stream and refusals[0]["reply_status"] == 3
                and refusals[0]["program_tasks"] == refusals[0]["reply_publications"] == 0,
                "Cancellation launched a task or published a reply.")
    if refused_saves:
        refused = [r for r in rows if r["event"].endswith(".passed") and r["reply_status"] == 3]
        require([r["request_id"] for r in refused] == refused_saves and all(
            r["method"] == save and r["program_tasks"] == 2 and r["reply_publications"] == 0
            and r["sector_writes"] == r["sector_flushes"] == 0 for r in refused),
            "A refused update had unexpected effects.")
    attempts = saves + len(refused_saves)
    require(end.get("event") == "kernel.native_setup_bridge_test.session_end"
            and end["conversation_requests"] == loads and end["save_requests"] == attempts + int(cancelled)
            and end["program_tasks"] == 2 * (loads + len(refused_saves)) + 4 * saves
            and end["termination"] == "closed" and end["resources_restored"]
            and end["authority_revoked"] and end["commits"] == saves
            and end["sector_writes"] == 129 * (saves - secondary) + 33 * secondary and end["sector_flushes"] == 2 * saves,
            "Guest resource accounting or storage verification failed.")
    candidates = [row for row in rows if row["event"].endswith(".candidate_readback")]
    require(len(candidates) == saves and all(
        row["verified"] and row["resources_restored"] and row["authority_revoked"]
        for row in candidates), "Expected verified guest candidate readback.")
    if edits or moves:
        accepted = [row for row in rows if row["event"].endswith(".passed")
                    and row["method"] in (*keyboard_methods, *model_methods.values())
                    and row["reply_status"] == (thread_continued if row["request_id"] in continued_ids else 0)
                    and row["program_tasks"] == 4 and row["reply_publications"] == 1
                    and row["resources_restored"] and row["authority_revoked"]]
        committed = [row for row in rows if row["event"].endswith(".conversation_commit")
                     and row["changed"] and row["verified"]]
        candidate_ids = [row["request_id"] for row in candidates if row["program_tasks"] == 2]
        expected_ids = ([3] if seeded else []) + [number for number, _ in edits]
        renewed = [r for r in rows if r["event"].endswith(".session_renewed")]
        grants = [r for r in rows if r["event"].endswith(".session_grants")]
        handles = [value for row in grants for key, value in row.items() if key.endswith("_handle")]
        require(len(renewed) == renewals and all(
            r["request_id"] == r["frames"] + 1 and r["frame_limit"] == frame_limit for r in renewed)
            and len(grants) == loads + attempts and len(set(handles)) == 4 * len(grants),
            "Renewal or grant accounting differed.")
        require(end["frames"] == loads + attempts + 1 + int(cancelled) + renewals
                and [(row["request_id"], row["method"]) for row in accepted] == edits
                and candidate_ids == [row["request_id"] for row in committed] == expected_ids,
                "Guest edit requests, candidate reads or commits differed.")
    terminal = {key: end[key] for key in (
        "program_tasks", "commits", "sector_writes", "sector_flushes",
        "authority_revoked", "resources_restored", "termination",
    )}
    if guest.replay is not None:
        guest.replay.finish_boot(rows, terminal, frame)
    return terminal


def stop(process):
    if process.poll() is None:
        process.kill()
        process.wait()


@contextmanager
def report_storage_failure(log):
    """A closed bridge is not proof that an in-flight save failed to reach disk."""
    try:
        yield
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        # Read only the terminal kernel event after QEMU has exited. Do not
        # echo guest-provided diagnostics, replace the disk or retry the write.
        try:
            with log.open("rb") as stream:
                stream.seek(max(0, stream.seek(0, os.SEEK_END) - 1024))
                last = json.loads(stream.read().splitlines()[-1])
        except (OSError, ValueError, IndexError):
            last = None
        if (isinstance(last, dict) and last.get("event") == "kernel.native_application_test.failed"
                and last.get("reason") == "conversation_commit"):
            raise RuntimeError("The guest could not confirm the disk update. Keep the profile "
                               "and check the last saved revision before repeating the action.") from error
        raise


def run(args, work, volume, pristine, evidence=None, previous=None, *, cancel_stream=False, history=None):
    with report_storage_failure(work / "boot.log"), ExitStack() as stack:
        bridge, com2 = socket.socketpair()
        control, qmp = socket.socketpair()
        for stream in (bridge, com2, control, qmp):
            stack.enter_context(stream)
        bridge.settimeout(90)
        control.settimeout(15)
        command = [
            "qemu-system-x86_64", "-machine", "q35", "-m", "96M", "-nic", "none",
            "-accel", "kvm" if args.kvm else "tcg", "-cpu", "host" if args.kvm else "Nehalem",
            "-name", "Anomalous - Antimatter", "-display", "none" if args.self_test else "gtk",
            "-drive", "format=raw,file=boot.img,snapshot=on",
            "-device", "isa-ide,id=proof_ide,iobase=0x170,iobase2=0x376,irq=15",
            *volume.qemu_args,
            "-device", "ide-hd,drive=proof_data,bus=proof_ide.0,unit=0,logical_block_size=512,physical_block_size=512",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
            "-serial", "file:boot.log", "-monitor", "none",
            "-chardev", f"socket,id=bridge,fd={com2.fileno()}",
            "-device", "isa-serial,chardev=bridge,index=1",
            "-chardev", f"socket,id=qmp,fd={qmp.fileno()}", "-mon", "chardev=qmp,mode=control", "-S",
        ]
        for name, (route, _, _) in packages.items():
            command.extend(["-fw_cfg", f"name=opt/anomalous-renderer-{route},file={name}"])
        process = subprocess.Popen(command, cwd=work, stdin=subprocess.DEVNULL,
                                   pass_fds=(*volume.pass_fds, com2.fileno(), qmp.fileno()))
        stack.callback(stop, process)
        com2.close()
        qmp.close()
        guest = session(bridge, stack.enter_context(control.makefile("rwb")), work, evidence)
        if getattr(args, "chat", False):
            guest.keyboard_method = compose_message
        if getattr(args, "threads", False):
            guest.keyboard_method = thread_chat
            guest.provider = args.provider
            if getattr(args, "replay", False):
                guest.replay = args.provider
        elif getattr(args, "session", False) or getattr(args, "history", False):
            guest.keyboard_method = history_chat if getattr(args, "history", False) else manage_chat
            guest.provider = args.provider
        elif getattr(args, "inference", False) or getattr(args, "stream", False):
            guest.keyboard_method = compose_stream if getattr(args, "stream", False) else compose_turn
            guest.provider = args.provider
        editing = getattr(args, "edit", False) or guest.keyboard_method != edit_draft
        reply = guest.open(pristine, editing)
        require(previous is None or reply == previous, "The editing session reopened different data.")
        if not args.self_test:
            if editing:
                guest.edit_interactively(process, reply)
                return
            print("Up/Down select a chat. Page Up/Page Down scroll. Close QEMU to exit.", flush=True)
            require(process.wait() == 0, "The preview exited unexpectedly.")
            return
        edits = ()
        if cancel_stream:
            require(not pristine and guest.keyboard_method == compose_stream, "Expected a saved model turn.")
            reply, edits = guest.edit_test(reply, cancel_stream=True)
        elif history is not None:
            reply, edits = guest.edit_test(reply, history=history)
        elif editing and pristine:
            reply, edits = guest.edit_test(reply)
        frame = guest.navigate() if pristine and guest.keyboard_method not in model_methods else guest.frame()
        guest.close(process)
        terminal = verify_shutdown(work / "boot.log", pristine, edits, guest, frame[0])
        if evidence is not None:
            evidence["boots"].append(terminal)
            if not pristine:
                evidence["frames"]["reopen"] = frame[0].hex()
        return reply, frame


def write_receipt(path, work, kvm, evidence, disk):
    # Only called after two verified boots on a disposable synthetic profile.
    # Keep application results separate from native proof and timing details.
    receipt = {
        "schema": "anomalous.antimatter.conversations.v1",
        "target": "native",
        "accelerator": "kvm" if kvm else "tcg",
        "boot_sha256": sha256((work / "boot.img").read_bytes()).hexdigest(),
        "packages": {name: digest for name, (_, _, digest) in packages.items()},
        "exchanges": evidence["exchanges"],
        "frames_rgb24_sha256": evidence["frames"],
        "native": {"boots": evidence["boots"], "logical_disk_sha256": sha256(disk).hexdigest()},
        "round_trip_ns": evidence["elapsed_ns"],
    }
    publish(path, receipt)


def publish(path, receipt):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(receipt, stream, indent=2, sort_keys=True)
        stream.write("\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, metavar="DIR",
                        default=os.getenv("ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES") or None,
                        help="directory containing conversations.re and save.re")
    parser.add_argument("--image", type=Path, default=repo / "build/native-renderer-baseline-test.img",
                        help="trusted baseline boot image")
    parser.add_argument("--kvm", action="store_true", help="use KVM instead of software emulation")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--self-test", action="store_true", help="test headless with a disposable disk")
    mode.add_argument("--profile", type=Path, metavar="DIR",
                      help="persist an encrypted disk in a private directory using Secret Service")
    keyboard = parser.add_mutually_exclusive_group()
    keyboard.add_argument("--edit", action="store_true", help="edit guest drafts with F2, Enter and Esc")
    keyboard.add_argument("--chat", action="store_true",
                          help="also post a local user message with Ctrl+Enter, without model dispatch")
    keyboard.add_argument("--inference", action="store_true",
                          help="ask the pinned Qwen3 model on this host with Ctrl+Enter")
    keyboard.add_argument("--stream", action="store_true",
                          help="preview the local reply while generating and press Esc to cancel")
    keyboard.add_argument("--session", action="store_true",
                          help="stream replies, create chats with Ctrl+N and rename them with F3")
    keyboard.add_argument("--history", action="store_true",
                          help="include session controls and switch independent history pages with F7 and F8")
    keyboard.add_argument("--threads", action="store_true",
                          help="include history controls and continue a chat on a fresh page with F9")
    keyboard.add_argument("--replay", action="store_true",
                          help="replay two fixed turns on a disposable disk with --self-test --receipt FILE")
    parser.add_argument("--runtime", type=Path, metavar="DIR", help="pinned llama-server runtime")
    parser.add_argument("--model", type=Path, metavar="FILE", help="pinned Qwen3-0.6B Q8_0 GGUF")
    parser.add_argument("--receipt", type=Path, metavar="FILE",
                        help="write a new JSON comparison record for --self-test only")
    args = parser.parse_args()
    inference = args.inference or args.stream or args.session or args.history or args.threads
    if inference != bool(args.runtime) or inference != bool(args.model):
        parser.error("supply --runtime and --model together with --inference, --stream, --session, --history or --threads")
    if args.replay:
        if not args.self_test or not args.receipt:
            parser.error("--replay requires --self-test and --receipt FILE")
        from antimatter_replay import replay
        args.threads = True
        args.provider = replay()
    if args.receipt and (args.edit or args.chat or inference):
        parser.error("--receipt requires the reader self-test or --replay")
    if args.receipt and not args.self_test:
        parser.error("--receipt requires --self-test")
    evidence = ({"exchanges": [], "frames": {}, "boots": [], "elapsed_ns": []}
                if args.receipt and not args.replay else None)
    if not args.fixtures:
        parser.error("supply --fixtures DIR or set ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES")
    os.umask(0o077)
    # The launcher and its children can hold disk keys and guest plaintext.
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with TemporaryDirectory(prefix="anomalous-preview-") as directory, ExitStack() as resources:
        work = Path(directory)
        prepare(args, work)
        if inference:
            from antimatter_local_model import local_model
            args.provider = resources.enter_context(local_model(args.runtime, args.model))
        profile = args.profile or work
        profile.mkdir(mode=0o700, exist_ok=True)
        print("Opening an encrypted profile using Secret Service." if args.profile else
              "Preparing a temporary encrypted disk.", flush=True)
        with encrypted_volume(profile / "conversations.luks", persistent=bool(args.profile),
                              history=args.history or args.threads) as volume:
            before = volume.initial
            history = {} if (args.history or args.threads) and args.self_test else None
            first = run(args, work, volume, before == volume.seed, evidence, history=history)
            if (args.edit or args.chat or inference) and not args.self_test:
                volume.read()  # Validate all guards after the interactive guest closes.
                return
            after = volume.read()
            if before != volume.seed:
                require(before == after, "Browsing changed the saved disk.")
            else:
                require(after != before, "Guest did not publish the sample.")
            if args.self_test:
                require(run(args, work, volume, False, evidence, history=history) == first and volume.read() == after,
                        "Cold reopening changed the reply, the first frame or the disk.")
                if args.replay:
                    receipt = args.provider.receipt((work / "boot.img").read_bytes(),
                                                    {k: v[2] for k, v in packages.items()}, args.kvm, after)
                    publish(args.receipt, receipt)
                    print("Passed fixed turns, continuation, two refused saves and exact three-page cold reopen.")
                    return
                if args.receipt:
                    write_receipt(args.receipt, work, args.kvm, evidence, after)
                if args.threads:
                    print("Passed continuation across an occupied page, draft and context recovery, "
                          "a related model turn and exact encrypted cold reopen.")
                elif args.history:
                    print("Passed independent history pages, overlapping chat IDs, draft isolation, "
                          "streaming and exact encrypted cold reopen.")
                elif args.session:
                    print("Passed guest creation, naming, draft isolation, two streamed turns, "
                          "in-place renewals and encrypted cold reopen.")
                elif args.stream:
                    cancelled = run(args, work, volume, False, previous=first[0], cancel_stream=True)
                    posted = volume.read()
                    require(posted != after and run(args, work, volume, False) == cancelled
                            and volume.read() == posted, "Cancellation did not survive cold reopen.")
                    print("Passed guest streaming, exact reply save, Esc cancellation and encrypted cold reopens.")
                elif args.inference:
                    print("Passed guest post, local Qwen3 completion, exact reply save and encrypted cold reopen.")
                elif args.chat:
                    print("Passed guest draft save, local posts in both chats and encrypted cold reopen.")
                elif args.edit:
                    print("Passed guest draft cancellation, editing both chats and cold reopen.")
                else:
                    print("Passed guest save, keyboard selection, scrolling and cold reopen.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(f"Native preview failed: {error}")
