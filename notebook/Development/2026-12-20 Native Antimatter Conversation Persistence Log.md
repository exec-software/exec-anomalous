---
title: "Anomalous — Native Antimatter conversation persistence"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi, storage]
status: active
---

# Native Antimatter conversation persistence

The unmodified Antimatter Next WebView switched between two pinned
chats and saved the selection through Anomalous. A fresh guest and
window with an empty Linux profile reopened the last selection and
its draft from the private disk. This worked on QEMU TCG and KVM.
[ADR 0190](../../docs/adr/0190-qualify-native-antimatter-conversation-persistence.md)
defines the wire, task and disk contracts.

## What ran

The application reference was
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7`. Linux hosted the WebView
and local relay in a loopback-only network namespace. Setup,
appearance, desktop, sidebar and conversation reads and conversation
saves went to the guest. The offline relay reported that no workspace
was configured. The Linux profile never received conversation state.
The proof attached no workspace and used no inference provider.

Method 6 reconciles the renderer update in the native Rust vessel.
The same admitted 53,521-byte profile-60 package used by method 5
must read the resulting document successfully. The controller waits
for both tasks to retire before it publishes anything. The complete
Matrix save handler and the window host still need native execution.

## Window and release checks

Each row ran on both engines. Each reopen started new application
processes with a fresh temporary profile and retained only the private
guest disk. The sample chats were installed by an initial guest save.
All sizes include the response envelope.

| Starting case | First load | Cold load | Observation |
| --- | ---: | ---: | --- |
| No state | 106 | 326 | The renderer created a conversation. |
| Two pinned chats | 1,673 | 1,673 | Three switches advanced revision 1 to 4. |
| Longer pinned chat | 2,327 | 2,327 | The selected chat and draft survived. |
| Full version-3 example | 2,048 | 2,287 | Creating another chat crossed the previous limit. |

The renderer deliberately removes an empty unpinned conversation that
has no draft when restoring a session. In the last row the first cold
reply contained the exact 2,287 saved bytes. The renderer then sent
a new save removing that placeholder. Both populated examples stayed
at revision 4 across the restart. Their startup autosaves issued no
disk writes.

Across 16 window launches the relay delivered 147 guest replies,
including 63 saves. Those saves required 22 changed publications.
Replaying the 16 loads, 63 saves and 12 sample installation calls
against independent instances of the pinned Linux backend matched
all 91 response bodies byte for byte. The earlier differential run
compared 72 recorded saves and 179 synthetic updates. All 219 successful
responses matched byte for byte and all 32 refusals agreed. This
measures the tested subset of the release contract.

The window test initially stopped after a fixed delay. Under load
the viewer could close before the last response reached it. The final
runs waited for delivery and checked the request IDs, payloads,
response bytes and shutdown records. A separate Wayland launch and
the self-tests for populated and empty profiles also passed.

## Rejection and recovery

The public smoke built its own 2,329-byte expected reply and one
complete expected disk image. The changed save issued seven writes
and two flushes. Reopen, a repeated save and a stale editor's attempted
deletion left the disk unchanged. Malformed frames, stale IDs and
future revisions could not publish state. The version-3 session
rejected method 6 without launching a task or touching the disk.

One update had 400 small keys inside a message. It fit the byte and
node limits, but repeated decoding exhausted the NILData work budget
after 1,033 instructions. The original controller treated this as
inconsistent evidence. The corrected controller accepts the verified
refusal with no staged reply, sends a header-only failure and serves
the prior document on the next load. The public smoke checks this
case alongside early reconciliation refusals at 15 instructions.

Thirteen additional boots per engine checked the exact reply limit,
no-op saves, alternating generations, reuse of a slot, malformed
framing and recovery. A 3,072-byte reply reopened byte for byte.
A proposal that needed one more reply byte failed without changing
media. Damage to either the newest payload or its publication record
recovered the prior generation. A subsequent save reproduced the
expected repaired image. Unmarked media and a damaged sole generation
stopped the proof without writes. Host tests covered failed commands
and sector-prefix tears while replacing an older generation.

The volume assumes one writer. A torn first publication with no
complete generation requires recovery outside the proof. A lost
acknowledgment requires a fresh read. The disk contains plaintext
and may retain the previous generation after deletion. Use synthetic
data only.

## Resources

The vessel used 196,264 executable bytes and 4,352 writable bytes.
Its 50-page executable mapping had 8,536 bytes free. The largest
package layout occupied 1,284,256 of the 1,310,720 arena bytes.
The public guest smoke touched 865,664 stack bytes. The conservative
stack bound was 865,696 bytes, leaving 182,880 bytes of the 1 MiB
stack. The five earlier vessel configurations retained identical
loadable segments. The separate host vessel harness passed 72 cases.

## Regression checks

All 37 validation targets passed on the final code, including all
442 commands in `make check`. The persistence selections passed 77 runtime,
162 executor and 715 kernel tests. The all-features kernel run passed
843 tests. The workspace smoke reproduced the boot image used in the
separate window tests.

The earlier setup and renderer suites covered 304 QEMU boots across
TCG and KVM. All 1,580 reply frames, the retained raw disks and the
logical outcomes of 1,504 retired tasks matched the previous checkpoint.
The normal boot image was byte-identical. The earlier NIL checks matched
2,861 receipts and all 45 Matrix corpus invocations.

A second launch against the same preview profile kept the disk digest
unchanged. Only the first launch installed the pinned examples. The
launcher uses an owner-only directory and file with an exclusive
session lock. Its self-test uses a disposable disk. VirtualBox was
unavailable to this account because its device was root-only.

The next application work is to qualify the Matrix save implementation
and remove the need for the Rust reconciliation helper. The renderer
also needs a native window host. Linux ELF compatibility work remains
paused at the earlier checkpoint.
