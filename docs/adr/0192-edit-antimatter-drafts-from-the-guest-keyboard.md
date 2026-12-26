# ADR 0192 — Edit Antimatter drafts from the guest keyboard

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-20
- Builds on — ADRs 0131, 0190 and 0191

## Context

The [ELF reference](0191-qualify-the-native-antimatter-elf-baseline.md)
exercises the guest save path with a proposal supplied by the launcher.
Testing a visible edit also requires the guest to bind local input to
the selected chat, confirm what will be stored and recover from a
refused update without losing the previous revision.

## Decision

Reserve method 7 (`edit_draft`) in the opt-in version-5 session. Its
request has the existing 24-byte header, a fresh request ID and no
body. A request waits for one changed keyboard submission. Reject
payloads and earlier protocol versions. Keep method 6 and the original
reader workload intact. The launcher has no editing deadline while it
waits for the first reply byte. Normal receive limits apply thereafter.

F2 copies the selected draft to a private buffer. Esc and submitting
unchanged text return to browsing without completing the request.
A changed submission constructs a drafts-only update from the current
snapshot. Matrix replaces the drafts map, so preserve all other entries,
attachments and non-text fields. Refuse snapshots that would lose
references or be normalized incidentally. Never write the local row
selection to `activeThreadId` as a side effect of editing.

Use the existing profile-61 writer, task-bound grants and independent
profile-60 readback from ADR 0191. Verify the entire reply and require
the selection to resolve to the same row, thread ID and exact submitted
text before publication. Display **Saved** only after the inactive slot
has been written, flushed, published, flushed and read back. Return the
verified success envelope to the controller. Keep input and proposals
out of diagnostic events.

Return a bodyless service failure for a refused submission. While the
original projection is still trusted, keep the buffer and cursor for
correction. Require a fresh request and a user change before retrying.
Do not retry automatically. Clear private editing state if the view
can no longer be trusted. Respect the eight-frame limit after open,
including close. Reopen on the same volume between successful batches.
When repeated refusals exhaust the correction allowance, leave the
unsaved text visible until the user closes the VM.

After a keyboard discontinuity, reset modifier state and resynchronize
the PS/2 transport while leaving IRQ1 masked. Preserve the visible
draft and caret. Require another edit before Enter can submit. If the
keyboard remains unavailable, report bodyless `unsupported` for method 7.
The launcher must stop requesting edits and let the user close the VM.
Losing input must never submit text or spend the remaining requests.

## Consequences

The bootstrap keyboard and bitmap font limit edits to one line of at
most 1,024 printable US ASCII bytes. After overflow the user must
delete text or cancel. Existing unsupported text stays intact. The
16,363-byte document budget and structural limits still apply across
all chats. The preview assumes one writer, a trusted launcher and a
trusted VM host. Emulated key events do not authenticate a person.

This adds local draft editing. Sending messages, hosting the complete
Antimatter renderer, inference and workspace access remain outside
this guest workload. Preserve the original comparison receipt separately.
