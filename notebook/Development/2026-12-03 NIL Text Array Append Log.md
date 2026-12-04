---
title: "Anomalous — NIL Text Array Append"
date: 2026-12-03
tags: [nil, matrix, antimatter, execution, conformance]
status: active
---

# NIL Text Array Append

The Matrix fixture includes the exact `join-parts` function from
nil-web `b7b3c6fddf88d43365131b0a87f948d45a39a0de` in
`nilweb/http/sse.matrix`. It keeps the original book and source lines.
All 69 compiled instructions match the retained server's function
after resolving the empty string's constant-table index.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` reproduced
both editions byte for byte. The 9,757-byte binary edition and the text
edition return 79 on the pinned VM with empty stdout and stderr. Both
host paths return 79 after 608 instructions with zero grants. They
exercise empty, singleton, and odd joins. A helper appends through a
parameter, and aliases retain the original and appended values across
relocation next to a populated array. The text includes multibyte
characters, an escaped quote, a backslash, and a newline.

The independent wire fixture returns 82 after 66 instructions. It
checks both branches of growth, a neighboring integer array, and text
default reads. At 1,024 cumulative cells, relocation still completes
and returns the new length. With one additional filler cell, both
paths report `array_limit` during append. Runtime tests also check that
failed growth and wrong-kind operands preserve values and capacity.

The proof checks 15 admission refusals in both paths, including
incorrect arity in unreachable code, integer-array fallback,
insufficient console ceiling, and both unchanged application packages
above the 64 KiB execution cap. The prior compiler fixture confirms
that declared `array__push` still calls the ordinary function.

The 102 indexed-storage boundary cases and all earlier binary profile
receipts reproduced. The binary corpus replay still matches 28
invocations across 21 roots with all 45 production refusals. The two
Antimatter inventory reports match their qualified copies byte for byte.

All 18 repository checks passed against 903 frozen non-Markdown files.
The native manifest image, mixed Matrix/Ny vessel image, and mixed
vessel transcript match the previously qualified files byte for byte.

The next bounded fixture can use the SSE decoder's exact record layout
and the `make-sse-decoder`, `accept-utf8-byte` and `finish-sse`
functions to qualify `text`, `bool` and `array<text>` fields. The
retained 14-field record has six integer, three text, three boolean
and two text-array fields. Those functions need zero service grants.

[ADR 0143](../../docs/adr/0143-qualify-bounded-v3-text-array-append.md)
records the host contract. The compiler, VM, exact inputs and receipts
are indexed in `work/program-text-array-append-2026-12-03`.
