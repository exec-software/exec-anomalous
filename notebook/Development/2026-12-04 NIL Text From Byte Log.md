---
title: "Anomalous — NIL Text From Byte"
date: 2026-12-04
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# NIL Text From Byte

Both retained Antimatter packages contain the exact seven-instruction
`text.from_byte` wrapper. The server makes 21 direct calls across 13
routines, including four in SSE `process-line`.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced the 12,826-byte binary and 15,385-byte text editions.
The VM returns 87 with empty stdout and stderr. Both host paths
return 87 after 592 instructions with zero grants. The fixture
constructs a UTF-8 BOM, removes it from a line, and detects NUL
in an event ID.

The independent wire fixture round-trips all 256 byte values through
`STRLEN` and `text.byte_at`. It returns 88 after 5,945 instructions
and checks signed extremes, BOM assembly, and slicing after NUL.
A valid byte uses the last free arena byte, and an out-of-range
value still returns empty at capacity. Another valid byte faults
with `text_limit`.

Both host paths agree on 13 pre-execution refusals and three
runtime faults. The console rejects NUL and invalid UTF-8 before
calling its sink. Valid UTF-8 assembled from two bytes publishes
under the existing console grant. Both complete Antimatter
packages exceed the 64 KiB edition cap.

The earlier indexed-storage and binary profile receipts reproduced.
The binary corpus replay matched 28 invocations across 21 roots and
retained all 45 production refusals. Both Antimatter inventory reports
matched their qualified copies byte for byte.

All 18 repository checks passed against 920 frozen non-Markdown files.
The native manifest image, mixed Matrix/Ny vessel image, and mixed
vessel transcript match the prior qualification byte for byte.

The next isolated fixture includes Antimatter's original
`process-line`. Both compiler editions pass on the pinned VM. Its
203 instructions match the retained server after resolving nine
literal IDs. The remaining forms include nested `Result` and
`Option` values, with erased variant operands and no matching
`Result` declaration in the edition.

[ADR 0147](../../docs/adr/0147-qualify-bounded-v3-text-from-byte.md)
records the host contract. The compiler, VM, exact inputs and receipts
are indexed in `work/program-v3-text-from-byte-2026-12-04`.
