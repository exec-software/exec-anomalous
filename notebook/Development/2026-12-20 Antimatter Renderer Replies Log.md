---
title: "Anomalous — Antimatter renderer replies"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Antimatter renderer replies

The original Antimatter Next WebView consumed a full 2,048-byte
`sidebar:load` reply from the Anomalous guest on TCG and KVM.
The same guest now handles the 513-byte sidebar and 519-byte desktop
responses that exceeded the version-2 limit. The earlier protocols
remain available.

## What ran in the guest

[ADR 0186](../../docs/adr/0186-qualify-bounded-antimatter-renderer-replies.md)
defines the opt-in version-3 transport. The guest still executes
the four previously qualified NIL programs. Only desktop and sidebar
receive a larger output budget. Their snapshots, execution grants
and 65,536-instruction limits are unchanged. A successful response
contains a 24-byte header followed by the exact body. A service
failure is a complete 24-byte frame with the original request ID.

The pinned Linux application at revision
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7` supplied the reference
bytes. Each of the five new cases used two reads from a disposable
profile. Repeated responses matched and the input stayed unchanged.

| Case | Snapshot bytes | Linux body bytes | Guest instructions | Published body bytes |
| --- | ---: | ---: | ---: | ---: |
| Sidebar over the old limit | 493 | 513 | 24,384 | 513 |
| Desktop over the old limit | 235 | 519 | 17,517 | 519 |
| Five projects | 694 | 714 | 35,243 | 714 |
| Full sidebar reply | 2,028 | 2,048 | 35,243 | 2,048 |
| Oversized sidebar reply | 2,029 | 2,049 | 35,239 | 0 |

The two largest sidebar cases differ by one byte in the saved order
data. The overflow case stopped before a write. Desktop, appearance
and setup then succeeded and a second sidebar read failed cleanly.
The desktop fuel-limit case also left the other methods usable.
A separate host run stopped one instruction short of returning after
staging a complete body. The candidate bytes stayed private.

## Window and session checks

Four ordinary WebView launches covered first-run and saved profiles on
both engines. All 18 guest queries reached the renderer, including both
full-size sidebar replies. The two first-run launches each queried setup
twice. In a separate KVM window the 714-byte body displayed five projects.
Selecting the NIL runtime leaf highlighted it and updated both ancestor
counts. Linux hosted the WebView, compositor, relay and remaining routes.
A separate offline preview loaded a synthetic conversation from the
disposable Linux profile. Project selection does not establish persistence.

The new `make native-renderer-replies-smoke` matrix exercised ten cases
at 96 MiB and 320 MiB on both TCG and KVM. Independent decoding compared
the wire bytes, task reports, grant lifetimes, state reads and setup
media. Among 252 version-3 frames, 124 carried only the header, 56 had
bodies above the previous limit and eight had 2,048-byte bodies.
Mixed versions, stale IDs and an unsolicited version-3 query launched
no application tasks. The same inputs still produced the expected
version-2 output refusals. All 40 setup disks stayed unchanged.

Eight more boots exercised frame exhaustion and recovery. Each engine
completed eight consecutive full-size sidebar reads in one session
and a second session mixing all four methods. Empty and unsupported
documents returned the expected application errors without preventing
the next query. Eight controls on the rebuilt earlier images confirmed
that an attempted version-3 open returns a legacy bad request. A wrong
version inside a version-2 session left the next request ID available.

## Resource use and regressions

The four-method vessel occupied 180,856 executable and read-only bytes
in 45 pages, with 4,352 writable bytes in two pages. The linked loadable
segments matched the build with stack metadata. The deepest observation
was 866,096 bytes and the measured phase bound was 866,128 bytes, leaving
182,448 bytes on the guarded stack. The maximum shared arena reservation
remained 1,284,256 of 1,310,720 bytes. The two earlier vessels also fit
their previous page reservations.

| Proof | Boots | Exact reply frames | Retired tasks |
| --- | ---: | ---: | ---: |
| Setup and appearance | 16 | 124 | 88 |
| Desktop | 40 | 180 | 160 |
| Sidebar | 56 | 320 | 344 |
| Extended replies and compatibility controls | 40 | 296 | 312 |
| Total | 152 | 920 | 904 |

All 29 validation targets passed. The 426 commands in `make check`
included 674 default kernel tests, 705 sidebar kernel tests, 833
all-feature kernel tests, 63 sidebar runtime tests and 513 xtask tests.
The earlier language profiles matched 2,861 NIL receipts and 45 raw
Matrix invocations. The normal boot image was byte-identical to the
previous checkpoint. The VirtualBox driver was inaccessible to this user.

## Next route under investigation

The renderer also issues `conversations:load` with an empty argument
list. The pinned application reads one optional conversation snapshot.
Load checks the version, revision range and top-level shapes for threads,
pins and drafts. It accepts duplicate thread IDs and opaque child entries.
The save path performs additional validation. A missing revision falls
back to zero during validation without inserting a field into the reply.

A private compiler experiment matched seven reachable Matrix functions
from the release and exercised 24 synthetic inputs in textual and binary
NIL. Each form reproduced 16 successful Linux bodies and eight typed
errors. The textual edition measured 53,315 bytes. A diagnostic host
build temporarily substituted a reader in copied sources. It produced
14 exact bodies within 2,048 bytes, eight application errors and two
clean output refusals. The longest observed path used 2,659 instructions.

The repository still needs a distinct conversation profile, an isolated
read grant and a narrow NILData integer constructor for the default
revision. Keep setup clock and write operations restricted to completion.
The diagnostic substitution provides sizing evidence only. Conversation
loading and saving still run on Linux. Linux ELF work remains paused at
`92599dcdf9720e95fe0031102ce71abbc8e5275c`.
