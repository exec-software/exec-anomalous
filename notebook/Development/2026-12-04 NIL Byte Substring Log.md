---
title: "Anomalous — NIL Byte Substring"
date: 2026-12-04
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# NIL Byte Substring

The Matrix and Ny fixture preserves the exact `append-line-part`,
`make-sse-decoder`, `join-parts`, `retry-delay`, `substring`, and
`byte_at` helpers. Of 345 retained helper instructions, 340 match
exactly and five match after resolving an empty-text constant index.
The retained desktop and server contain 60 and 71 sites for the exact
three-argument substring call, respectively.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` reproduced
the 19,119-byte binary and 22,501-byte text editions. The VM returns
84 with empty stdout and stderr. Both host paths return 84 after
2,062 instructions with zero grants. The fixture splits multibyte
characters across three fragments, verifies continuation bytes,
rejoins the text, and checks that rejection at the SSE line cap
preserves the line and its fragment count.

The independent wire fixture returns 86 after 165 instructions. It
checks signed extremes, escape decoding, partial byte indexing,
literal and computed equality, slicing a computed span, and rejoining
the fragments. At the 64 KiB text cap a computed slice succeeds
through an existing span. One more decoded literal byte returns
`text_limit`.

The proof covers 12 refusals before execution and two runtime
boundaries. The console returns `output_policy` with no sink calls
when it receives an incomplete UTF-8 sequence. After reassembly the
same bytes publish as UTF-8 under the console grant. Both complete
Antimatter packages still exceed the 64 KiB execution edition cap.

The earlier indexed-storage and binary profile receipts reproduced.
The binary corpus replay matched 28 invocations across 21 roots and
retained all 45 production refusals. Both Antimatter inventory reports
matched their qualified copies byte for byte.

All 18 repository checks passed against 911 frozen non-Markdown files.
The surface-transport check was rerun after its runner was interrupted.
The native manifest image, mixed Matrix/Ny vessel image, and mixed
vessel transcript match the prior qualification byte for byte.

The next application helper is `dispatch-event`. Its retained
67-instruction body needs the binary `Option<sse_event>` declaration
and variant operations. The compiler emits a canonical Option row
and two identical concrete alias rows. A separate fixture passes
on the pinned VM and exercises empty and populated dispatch,
default and explicit event names, and decoder reset.

[ADR 0145](../../docs/adr/0145-qualify-bounded-v3-byte-substring.md)
records the host contract. The compiler, VM, exact inputs and receipts
are indexed in `work/program-v3-byte-substring-2026-12-04`.
