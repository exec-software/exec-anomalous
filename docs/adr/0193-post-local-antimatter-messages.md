# ADR 0193 — Post local Antimatter messages

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Builds on — ADRs 0131, 0190, 0191 and 0192

## Context

The [draft editor](0192-edit-antimatter-drafts-from-the-guest-keyboard.md)
can save text without modifying the transcript. A local user message
changes several fields together. A partial thread list can delete other
chats, a stale thread revision can discard the append, and clearing a
draft separately can lose the only copy of a message.

## Decision

Add method 8 (`compose_message`) to the opt-in version-5 bridge. The
launcher supplies a fresh header with no body. While waiting, the
guest accepts F2 to compose, Enter to save a draft and Ctrl+Enter to
post to the selected chat. The draft-only method 7 cannot post. Only
the local keyboard action selects the operation. Key events carry no
model authority or proof of a person's identity.

Post one trimmed, nonempty line as a user message. Reject lossy input,
unhandled files and opaque draft fields. Use a history-local identifier
derived from the next root revision and reject collisions with existing
message IDs. Omit optional time metadata. Never manufacture an assistant
turn. Model dispatch, retries against an external service and workspace
access are outside this operation.

Build a single proposal from the exclusive snapshot. Preserve thread
order, revisions, existing messages and metadata. Omit workspace grants
from the proposal so only the pinned Matrix service can retain them.
Select the posted chat persistently, remove just its draft and use the
first message to name an empty `New Conversation` using the pinned
renderer rule. Preserve any other title. Draft saves still leave the
persistent selection alone.

Use the [existing writer and independent reader](0191-qualify-the-native-antimatter-elf-baseline.md).
Require a byte-identical readback of the writer's candidate. Before
publishing, check it against the prior projection in separate scratch
storage. Require one exact append, the expected draft removal, selection,
title and single revision increments on the selected thread and document.
Check every other entry, including pins, earlier messages and bindings.
Ignore JSON object key order and spelling of escapes. Clear verification
scratch on both success and failure.

Publish through the existing two-generation protocol. Only display
**Posted** and scroll to the new message after durable readback. A
recoverable refusal preserves the local text for correction or cancel.
A stale request or held Enter cannot repeat the append. Uncertain
storage outcomes must stop the session without resubmitting the post.

## Consequences

The draft editor's keyboard, document, structural and session limits
still apply. The `--chat` self-test is separate from the original reader
comparison and the `--edit` workload. No claim of full application
hosting, globally unique IDs, message delivery or model execution
follows from a local post.
