# ADR 0196 — Renew native Antimatter sessions and manage chats

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Extends — [ADR 0221](0221-qualify-native-antimatter-renderer-sessions.md) and [ADR 0195](0195-stream-native-assistant-previews.md)

## Context

The guest used to exit after eight frames. The launcher reopened QEMU on
the same encrypted volume, interrupting navigation and losing the window
position. A longer session also needs fresh handles beyond the original
range and a way to distinguish a keyboard post from a change of title.

## Decision

### Renew a bounded allowance in place

After the normal version-5 open, accept bodyless method 13
(`renew_session`) with a fresh ID smaller than the maximum unsigned
64-bit value. Charge the request to the current eight-frame allowance,
including when it occupies the last slot. Return a correlated empty
status 4 and make eight more frames available. The launcher checks this
receipt before using the credit. Without renewal the original limit
applies. Earlier protocols cannot renew.

Carry the last accepted ID, current window, retained device, poison state,
launch count and all storage counters across renewals. An invalid or
stale request consumes a slot without adding credit. A fresh unsupported
request also spends its ID. A renewal consumes any pending assistant
invitation and discards its preview. It cannot launch a task, acquire a
device, write a sector, publish conversation data or replay a completion.
Closing remains terminal.

Permit at most 65,535 renewals per boot. This bounds the session at
524,288 post-open frames and at most 2,097,152 task launches. Deny further
renewals with status 1. Retain the two scenario pairs per successful save,
with a fresh denial and admitted invocation for the independent readback.
For each 32 launches, advance the edition and state handle bases together
by 256. Use the cumulative launch ordinal within each block. Neither
early renewal nor a refused action can recycle a handle.

All interactive editors renew before arming input if the allowance cannot
cover a submission, a correction, an optional model reply and close.
Keep the same QEMU process. Truncate the launcher's temporary interactive
diagnostics after successful renewal. Headless tests retain the complete
event log and explicitly close the bridge.

### Create and name conversations from the keyboard

The new `--session` mode uses bodyless method 14 (`manage_chat`).
It enables the streaming editor and two local actions. The host supplies
no title, chat ID, prompt or keyboard event in that request.

- Ctrl+N creates a selected first row titled **New Conversation**. Require
  a fresh key press. Use `anomalous-chat-<next root revision>` as a
  history-local ID and refuse collisions. Set `createdAt` to one more than
  the greatest existing nonnegative value, starting at one for empty
  history. This value orders rows locally and conveys no wall-clock time.
  Refuse an unrepresentable successor. The new row starts at revision one
  with an empty message list.
- F3 opens the selected title. Enter accepts a changed, trimmed title of
  one to 64 printable ASCII bytes. Esc discards it. A title the editor
  cannot reproduce stays intact until the user enters a replacement.
  A rename selects the target durably and increments its revision once.
  Merely navigating leaves the saved selection untouched.
- F2 retains draft editing. Only a verified Ctrl+Enter message authorizes
  the immediately following streaming completion using method 12. A
  create, rename, draft save, refusal or renewal never dispatches a prompt.

Reuse the existing Matrix save and independent load editions and
[volume protocol](0191-qualify-the-native-antimatter-elf-baseline.md).
Check the proposed result against the old document before writing.
Require one root revision increment, the selected ID, expected order
and exact change to the target. Preserve pins, drafts, messages, other
threads and unknown fields on creation and rename. Workspace bindings
stay under Matrix control. A failed title edit can be corrected without
turning its text into a draft.

## Consequences

The reader comparison, earlier keyboard methods, storage format and
ordinary boot remain available. Existing encrypted profiles need no
migration. The 16,363-byte document ceiling and structural limits still
apply. A named empty chat persists in Anomalous. The pinned Linux
renderer omits unpinned chats with no messages or nonempty draft text
when restoring a session. Keep that distinction visible in comparisons.
Model execution remains on the Linux host.
