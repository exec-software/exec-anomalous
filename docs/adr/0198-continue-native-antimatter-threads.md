# ADR 0198 — Continue a native Antimatter conversation across pages

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Extends — [ADR 0197](0197-page-native-antimatter-history.md) and [ADR 0195](0195-stream-native-assistant-previews.md)

## Context

Long exchanges can fill a 16,363-byte document or reach a structural
limit. The next question often needs only a few earlier messages. A
user needs to see the saved context before sending it and to return to
the original transcript. The existing Matrix editions, version-5 reply
bound and single-page recovery protocol can support that workflow.

## Decision

Offer `--threads` with the history controls and F9 to continue the
selected local chat. A fresh, bodyless version-5 method 16
(`thread_chat`) arms this interaction. Page selection, chat selection
and the decision to continue belong to the guest. Ignore F9 while
editing, waiting for a model, streaming or disarmed. Require a release
before another press can continue again.

### Choosing a page

Start after the current page and search forward through page 25. Never
wrap. Skip occupied pages only after storage recovery and a separate
reader projection succeed. Stop at the first unreadable page so that
the user can reach a new segment with F8 after a restart. Select the
first page where both slots still have the original provisioning fill.
Neither an empty chat list nor an invalid publication implies absence.

During the search the controller owns the device and uses the private
proposal buffer as scratch. No application task is live. Scrub each
occupied snapshot before reusing the buffer. Require the admitted save
to report absence independently. Preserve the original page and every
intervening page without writing to them.

### Recording context

Start a fresh version-1 document containing one selected thread,
`anomalous-chat-1`. Set its logical creation order to 1. Copy its source
title. Give the new thread an `anomalousContinuation` object.

| Field | Meaning |
| --- | --- |
| `page` | One-based source page |
| `threadId` | ID of the selected source thread |
| `revision` | Source document revision at the time of continuation |
| `destination` | One-based page holding this segment |

The reference describes a snapshot. Subsequent edits to the source
cannot rewrite the child. Keep the source's existing draft. If the
selected chat has a nonempty plain text draft, copy it into the new
document with an empty attachments array. Refuse a directory, workspace
binding, attachment, opaque draft or missing eligible message. Copy no
pins, sibling threads, grants or other thread metadata.

Walk backward from the most recent message in the selected thread.
Carry at most 15 contiguous user or assistant messages totaling at most
3,072 UTF-8 content bytes. Leave room in the 16-message model budget for
a new question. Only plain text records with exactly ID, role and
content qualify. Stop at the first unsupported, out-of-order or
over-budget record. Never skip across a gap. Reject an empty suffix.

Local message numbers must be positive, canonical, strictly ordered and
bounded by the source document revision. Store the copied messages in
their original order with fresh IDs `anomalous-context-1` through
`anomalous-context-N`. This separates them from later local message IDs
on the new page. Recognize that prefix only on the first thread ID with
a valid forward link to the current page and consecutive ordinals
starting at one. A later F9 can carry this prefix along with newer turns.

### Publication and recovery

Use the existing conditional Matrix save against revision zero. The
new root and thread each receive revision 1. Require an independent
Matrix reader result and compare the full canonical publication to
the expected projection of the original selection. Commit just the
destination through the usual alternating slot, two flushes and verified
readback. Only then show the new page and report the source and
destination indices on COM1. The controller counts one save, four tasks,
33 written sectors and two flushes for a successful continuation.

Return status 9 (`thread_continued`) and the complete version-5 success
envelope to method 16. The launcher checks the active source snapshot,
forward range, destination and predicted document before changing pages.
A refusal returns bodyless status 3 and keeps the previous view and
selection. An uncertain publication still ends the session without an
automatic retry.

A continuation does not invite an assistant reply. Only an explicit
Ctrl+Enter post can do that. In thread mode, take the permitted recent
suffix from the current document, including its valid carried context.
Apply the existing model limits again with the new question included.
Never read a different page to construct a prompt.

## Consequences

The user can reopen earlier segments with F7 and F8. Every boot begins
on page 1. The first page and the existing slot format remain unchanged.
Each continuation consumes one unused higher page. There is no automatic
rollover, backfill, source deletion, cross-page transaction or combined
scroll view. Two continuations from the same source may diverge.

The earlier history mode can still open these pages. Use thread mode to
include the copied context in follow-up questions. Linux Antimatter can
consume each canonical document separately. The
[read-only ELF comparison](0191-qualify-the-native-antimatter-elf-baseline.md)
continues to use the original reader.
