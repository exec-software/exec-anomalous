"""Deterministic input and observations for the disposable Antimatter comparison.

Only synthetic inputs appear here. The fixed provider never starts a worker,
reads a profile, or supplies a conversation document to a cold guest.
"""

from hashlib import sha256
import json


schema = "anomalous.antimatter.conversations.v2"
# Source identities for the two pinned Matrix fixtures. These do not imply
# that the complete Linux application or SDK ran inside the guest.
fixture_source = {
    "antimatter": "4fb1b37db9541263f059f74ee6d4ab9786c9c9d7",
    "nil_sdk": "4dad0512dfd3fa4e351f2816196cb48956f5442e",
}
question = "name the capital of france"
follow_up = "what city did you just name"
answers = ("The capital of France is Paris.", "I named Paris.")

# Names describe application effects, not native opcodes. Pages are one-based
# in both the receipt and the visible UI. A read can be a page switch or load.
# (action, destination, native method, wire status)
first_boot = (
    ("load", 1, 5, 0), ("seed", 1, 6, 0), ("reload", 1, 5, 0),
    ("post", 1, 16, 0), ("answer", 1, 12, 0), ("draft", 1, 16, 0),
    ("read", 2, 16, 8), ("create", 2, 16, 0), ("rename", 2, 16, 0),
    ("draft", 2, 16, 0), ("read", 1, 16, 7), ("continue", 3, 16, 9),
    ("post", 3, 16, 0), ("answer", 3, 12, 0), ("read", 2, 16, 7),
    ("read", 3, 16, 8), ("read", 2, 16, 7), ("read", 1, 16, 7),
    ("reload", 1, 5, 0),
)
cold_boot = (
    ("reopen", 1, 5, 0), ("read", 2, 16, 8), ("read", 3, 16, 8),
    ("read", 2, 16, 7), ("read", 1, 16, 7), ("malformed", 1, 6, 3),
    ("future_revision", 1, 6, 3), ("reload", 1, 5, 0),
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(value):
    return sha256(value).hexdigest()


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


class replay:
    invalid_updates = (b"{", b'{"revision":99}')
    max_messages = 16
    max_prompt_bytes = 3072

    def __init__(self):
        self.exchanges = []
        self.turns = []
        self.boots = []
        self.frames = {}
        self.observed = []

    def stream(self, messages, progress):
        turn = len(self.turns)
        require(turn < 2 and not self.boots, "Unexpected model dispatch during replay.")
        expected = [{"role": "user", "content": question}]
        if turn:
            expected.extend([{"role": "assistant", "content": answers[0]},
                             {"role": "user", "content": follow_up}])
        require(messages == expected, "Replay received different or unrelated chat context.")
        answer = answers[turn]
        require(progress(answer[:5]) and progress(answer), "Interrupted fixed reply.")
        self.turns.append({"messages_sha256": digest(encoded(messages)), "answer_sha256": digest(answer.encode())})
        return answer

    def record(self, number, method, status, page, body, reply, state):
        plan = cold_boot if self.boots else first_boot
        index = len(self.observed)
        require(index < len(plan), "Extra application exchange.")
        action, destination, opcode, code = plan[index]
        require((page + 1, method, status) == (destination, opcode, code),
                f"Unexpected replay outcome at {action} on page {destination}.")
        # Keyboard and streaming requests carry no ordinary request body.
        # Use the text in the verified publication as the portable argument.
        argument = body
        if action in ("post", "answer", "draft", "rename"):
            thread = state.get("activeThreadId")
            row = next((r for r in state["threads"] if isinstance(r, dict) and r.get("id") == thread), None)
            require(isinstance(thread, str) and row, "Missing active thread in replay.")
            if action == "draft":
                draft = state["drafts"].get(thread)
                text = draft.get("text") if isinstance(draft, dict) else None
            elif action == "rename":
                text = row.get("title")
            else:
                messages = row.get("messages")
                require(isinstance(messages, list) and messages and isinstance(messages[-1], dict),
                        "Missing replay message.")
                text = messages[-1].get("content")
            require(isinstance(text, str) and text, "Missing replay text.")
            argument = text.encode()
        self.observed.append((number, method, status, len(reply)))
        self.exchanges.append({
            "action": action, "page": destination, "outcome": "refused" if status == 3 else "ok",
            "argument_bytes": len(argument), "argument_sha256": digest(argument),
            "reply_bytes": len(reply), "reply_sha256": digest(reply),
        })

    def frame(self, page, pixels):
        name = f"page_{page + 1}"
        require(self.frames.setdefault(name, pixels.hex()) == pixels.hex(), "A reopened page repainted differently.")

    def finish_boot(self, rows, terminal, frame):
        cold = bool(self.boots)
        plan = cold_boot if cold else first_boot
        passed = [r for r in rows if r["event"].endswith(".passed")]
        require(len(self.boots) < 2 and len(self.observed) == len(plan) and len(self.turns) == 2,
                "Incomplete replay.")
        actual = [(r["request_id"], r["method"], r["reply_status"], r["reply_bytes"]) for r in passed]
        require(encoded(actual) == encoded(self.observed), "Guest log disagrees with replay exchanges.")
        for row, (action, _, _, status) in zip(passed, plan):
            tasks = 4 if action in ("seed", "post", "answer", "draft", "create", "rename", "continue") else 2
            require(row["program_tasks"] == tasks and type(row["reply_publications"]) is int
                    and row["reply_publications"] == int(status != 3)
                    and row["authority_revoked"] is True and row["resources_restored"] is True,
                    f"Unexpected task or publication accounting at {action}.")
        self.frames["reopen" if cold else "home"] = frame.hex()
        self.boots.append(terminal)
        self.observed.clear()

    def receipt(self, image, packages, kvm, disk):
        require(len(self.boots) == 2 and not self.observed, "Missing verified guest shutdown.")
        require(self.frames.keys() == {"home", "reopen", "page_1", "page_2", "page_3"}
                and self.frames["home"] == self.frames["reopen"]
                and len({self.frames[f"page_{page}"] for page in (1, 2, 3)}) == 3,
                "Missing or inconsistent replay frames.")
        return {
            "schema": schema, "target": "native", "accelerator": "kvm" if kvm else "tcg",
            "boot_sha256": digest(image), "packages": packages,
            "application": {"fixture_source": fixture_source, "provider": "fixed",
                            "exchanges": self.exchanges, "turns": self.turns},
            "native": {"boots": self.boots, "frames_rgb24_sha256": self.frames,
                       "logical_disk_sha256": digest(disk)},
        }
