---
title: "Anomalous — NIL SSE Feed"
date: 2026-12-14
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# NIL SSE Feed

The fixture uses the exact nil-web SSE decoder source. The 230
`feed-sse` instructions match the retained Antimatter server after
resolving six literal-table indexes. All 21 `reject-fragment`
instructions match exactly.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced the 62,799-byte binary and 72,638-byte text editions.
The binary lowers to 65,427 bytes, 109 bytes below the existing
64 KiB limit. Both editions return 91 on the pinned VM with empty
stdout and stderr. Both host paths return 91 after 23,740 instructions
with zero service grants.

The authored fixture covers empty, single-event and ordered
multi-event batches. UTF-8 and CRLF can span calls. An invalid
fragment restores the last committed event ID and retry hint,
closes the decoder, and reports the exact error text without
delivering its tentative events.

The wire fixture returns 92 after 75 instructions. It checks that
the batch Result and array aliases refer to the same records after
relocation. The capacity fixture appends 1,024 handles and reads
the final record. The next append returns `array_limit`. Negative
and past-end record indexes report `array_bounds`, and extracting
an array from an active Error reports `enum_shape`. Both host
paths agree on 15 pre-execution refusals and four runtime faults.
The complete Antimatter packages still exceed the edition cap.

The Anomalous, NIL and Antimatter worktree links were repaired
after the checkouts moved. The pinned SDK and retained application
editions match their prior hashes at the restored locations.

The earlier indexed-storage, typed-choice, and binary profile
receipts reproduced. The binary corpus replay matched 28
invocations across 21 roots and retained all 45 production refusals.
Both inventory reports match after recording their relocated input
paths.

All 18 repository checks passed against 929 frozen non-Markdown files.
The mixed Matrix/Ny vessel passed after its runtime link was updated
to the relocated, hash-matched SDK. Its image and transcript and
the native manifest image match the prior qualification byte for byte.

The retained 142-instruction Antimatter `accept-stream` helper calls
`feed-sse` once and uses three typed Result helpers to consume the
batch. A separate pinned VM fixture passes the three helpers and
captures both wrong-variant panics. Their generated nonvoid return
marker and panic call are the next admission requirements.

[ADR 0149](../../docs/adr/0149-qualify-bounded-v3-sse-event-batches.md)
records the host contract. The compiler, VM, exact inputs and receipts
are indexed in `work/program-v3-sse-feed-2026-12-14`.
