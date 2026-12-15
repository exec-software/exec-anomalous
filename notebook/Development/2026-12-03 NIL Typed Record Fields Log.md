---
title: "Anomalous — NIL Typed Record Fields"
date: 2026-12-03
tags: [nil, matrix, antimatter, execution, conformance]
status: active
---

# NIL Typed Record Fields

The Matrix fixture includes the exact SSE decoder declaration and the
original `make-sse-decoder`, `accept-utf8-byte`, `join-parts`, and
`finish-sse` functions from nil-web
`b7b3c6fddf88d43365131b0a87f948d45a39a0de`. All 14 fields match
the retained server after normalizing `String` and `array<String>`
to `text` and `array<text>`. Of 343 helper instructions, 338 match
exactly. The other five refer to the same empty string through a
different constant-table index.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced both editions byte for byte. The 37,003-byte binary and
44,536-byte text editions both return 83 on the pinned VM with empty
stdout and stderr. Both host paths return 83 after 1,989 instructions
with zero grants. The fixture checks all constructor fields, valid
and invalid UTF-8 byte transitions, and reset. The test harness uses
separate boolean field assertions so the compiler can emit direct
branches. All four application helpers keep their original source.

The independent wire fixture returns 84 after 72 instructions. A
field read retains the same array descriptor across relocation.
Replacing the field makes a new array visible through both record
aliases and leaves the previously read array accessible. The fixture
also checks mixed field kinds, computed text, and the integer default.

Both host paths agree on 14 pre-execution refusals and four runtime
faults. Wrong-kind writes fail validation. Unset text, boolean, and
text-array reads return `record_uninitialized`. The 129th four-field
record allocation reaches the descriptor cap and returns
`record_limit`. Both complete Antimatter packages exceed the 64 KiB
execution cap. Their retained declarations include 32 and 150 text,
6 and 45 boolean, and 4 and 9 text-array field sites, respectively.

The earlier indexed-storage and binary profile receipts reproduced.
The binary corpus replay matched 28 invocations across 21 roots and
retained all 45 production refusals. Both Antimatter inventory reports
matched their qualified copies byte for byte.

All 18 repository checks passed against 907 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed
vessel transcript match the prior qualification byte for byte.

The exact 83-instruction `retry-delay` helper also passes profile 27
with the existing byte-at intrinsic. The next missing operation is
`CALL String__substr 3` in the retained `substring` helper. A
separate fixture exercises the original `append-line-part`, which
uses that helper to retain SSE fragments. The VM passes when a
fragment contains only part of a UTF-8 code point and the caller
rejoins the fragments. Both current host paths refuse the substring
call before execution.

[ADR 0144](../../docs/adr/0144-qualify-bounded-v3-typed-record-fields.md)
records the host contract. The compiler, VM, exact inputs and receipts
are indexed in `work/program-v3-typed-record-fields-2026-12-03`.
