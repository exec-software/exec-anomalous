---
title: "Anomalous — Native Antimatter sidebar loading"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter sidebar loading

The four-method guest served the original Antimatter Next WebView's
`sidebar:load`, `desktop:get`, `appearance:get` and `setup:get` calls
over one version-2 connection. The sidebar used the same 111,616-byte
package as the host and freestanding proofs. The guest received the
package and input document. The Linux reference replies stayed with
the verifier.

## What appeared in the window

Four ordinary launches covered absent and saved state under TCG and
KVM. All 18 requests for the four selected methods returned exact
guest bodies while the WebView was open. The first-run sessions each
included an additional setup query. No selected renderer request went
to the Linux backend.

A separate KVM run used a synthetic three-level project tree. The
492-byte input produced a 512-byte response in 22,297 instructions.
Selecting the leaf highlighted it and updated the counts on both
ancestors. This exercises the renderer's use of the hierarchy. It
does not establish that edits persist. The WebView, compositor, relay,
assets and remaining application routes still ran on Linux.

The stock timed smoke program exits after it reads setup. An initial
run closed its HTTP connection before the sidebar response arrived.
Four diagnostic repeats on the two engines confirmed the timing.
The guest finished all four methods and the sessions closed cleanly,
but each sidebar response reached the relay 303 to 813 ms after the
WebView had exited. The extra setup response also found a closed
client. Use a normal window to verify delivery of all four methods.
These timings include the proof workload and depend on host load.

## Guest outcomes

Run `make native-renderer-sidebar-smoke` with the private inputs in
[ADR 0185](../../docs/adr/0185-qualify-native-antimatter-sidebar-loading.md).
The proof stages a denied launch before every permitted launch. Each
task reads the sealed edition in 28 chunks. Only the permitted launch
may read the sidebar document.

| Sidebar input | Instructions | Result | Published bytes |
| --- | ---: | --- | ---: |
| Absent | 14,771 | Default tree | 352 |
| Saved | 21,537 | Saved tree | 474 |
| Nested Unicode projects | 19,244 | Normalized tree | 409 |
| Six projects in reverse order | 24,490 | Valid chain | 476 |
| Exact session limit | 24,311 | Complete reply | 512 |
| Malformed JSON | 251 | Application result 42 | 0 |
| Unsupported version | 1,110 | Application result 43 | 0 |
| Cyclic project links | 21,840 | Application result 44 | 0 |
| 513-byte Linux reply | 24,380 | Output limit | 0 |

An application rejection or output limit returned an empty service
failure with the original request ID. The next desktop, appearance
and setup queries succeeded. A repeated ID started no task. The
legacy protocol and a version-2 session missing the sidebar edition
both returned unsupported. Altering the package or saved document
while preserving its length prevented publication.

The four-method matrix covered 14 cases at each combination of 96 MiB
and 320 MiB with TCG and KVM. Independent checks reconstructed every
frame, grant, report and disk image. Of 64 permitted sidebar executions,
48 produced replies, 12 returned application errors and four hit the
output limit. Eight replies filled the frame's entire body. All 56
setup media remained unchanged. Only setup issued disk reads.

Eight additional boots covered the eight-frame limit and recovery.
A session containing only sidebar loads and a session mixing all four
methods each retired 16 tasks with fresh handles before closing at
the limit. An empty document produced result 42. An unsupported
document of the same length as the saved fixture produced result 43.
Both sessions remained usable.

## Linked image and memory

| Measurement | Bytes |
| --- | ---: |
| Executable and read-only segment, 45 pages | 180,472 |
| Writable segment, two pages | 4,352 |
| Shared arena | 1,310,720 |
| Maximum desktop reservation | 1,284,256 |
| Maximum sidebar reservation | 1,202,336 |
| Guarded stack | 1,048,576 |
| Deepest observed stack use | 866,112 |
| Conservative bound for the measured phases | 866,144 |

The normal release and the build with stack metadata have identical
loadable segments. The validation constructor determines the largest
stack estimate, with 182,432 bytes remaining. The execution constructor
uses 345,232 bytes. These figures apply to the measured build and
audited paths. The largest shared arena reservation still belongs to
desktop and leaves 26,464 bytes available.

## Regressions

| Guest methods | Boots | Exact wire replies | Task records |
| --- | ---: | ---: | ---: |
| Setup and appearance | 16 | 124 | 88 |
| Plus desktop | 40 | 180 | 160 |
| Plus sidebar | 56 | 320 | 344 |
| Total | 112 | 624 | 592 |

The normal image was byte-identical to the previous checkpoint. The
earlier two renderer vessels also retained byte-identical loadable
segments. The kernel changes altered the proof images' boot hashes.
Both the retained and rebuilt images rejected method 4 before and after
a successful setup query, even with all four editions supplied.

All 27 validation targets passed. The 426 commands in `make check`
included 674 default, 705 sidebar and 833 all-feature kernel tests,
60 sidebar runtime tests and 510 xtask tests. Earlier language profiles
matched 2,861 NIL receipts and 45 raw Matrix invocations. The host did
not grant access to the VirtualBox driver.

## Remaining integration

The sidebar still reads a fixed snapshot for each proof session.
Production storage, project edits, larger replies and native window
hosting remain open. The stock WebView requested
`conversations:load` in every ordinary launch. To size that request,
we ran the pinned Linux release with synthetic profiles on isolated
loopback. The empty profile returned 106 bytes. A thread with two
short messages returned 440 bytes and a four-message thread returned
679 bytes. Changing a draft by one byte produced 512- and 513-byte
replies. Two reads per case produced identical bodies and left the
snapshots unchanged.

These are Linux measurements only. A larger response path needs a
bounded total size, request correlation and clean cancellation before
the guest can serve ordinary saved conversations. A client must never
receive the beginning of a failed or incomplete response as a complete
document.
