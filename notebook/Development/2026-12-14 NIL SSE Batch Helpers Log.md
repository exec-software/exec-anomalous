---
title: "Anomalous — NIL SSE Batch Helpers"
date: 2026-12-14
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# NIL SSE Batch Helpers

Antimatter's retained server uses three NIL standard library helpers
to consume the Result returned by `feed-sse`. The pinned SDK at
`4dad0512dfd3fa4e351f2816196cb48956f5442e` reproduced the 20
`is_error` instructions and both 21-instruction extraction helpers.
The two panic messages match after resolving the literal-table
indexes. The test harness uses numeric selectors to keep its own
calls within the existing exact parameter rules.

The text and binary SDK fixtures return 92 after checking both
variants, a delivered record's name, UTF-8 data and event ID, and
the exact error text. Both Anomalous host paths return 92 after
150 instructions at a zero service ceiling. An independently
encoded v3 fixture returns 93 on all three paths.

The SDK exits 1 on each opposite-variant extraction and emits
the corresponding Result error message to stderr. Both Anomalous
paths return the structured `program_panic` fault with zero
console calls and zero output bytes. The same policy holds for
computed text containing a byte outside UTF-8. A reached compiler
return marker produces `generated_fallthrough`. The SDK exits 1
with a nonvoid fallthrough diagnostic for the same binary.
A console instruction after panic still requires console
authority at admission. Both host paths stop before that
instruction.

Both host paths agree on two return fixtures, six runtime faults
and 15 pre-execution refusals. The retained desktop and server
editions still exceed the bounded host edition limit.

The indexed-storage, typed-choice and binary profile receipts
reproduced. The binary corpus replay matched 28 invocations
across 21 roots and reproduced all 45 production refusals.
Both retained application inventories match byte for byte.

All 18 repository checks passed against 933 frozen non-Markdown
source files. The native manifest image, mixed Ny and Matrix
vessel image, and vessel transcript match the previous
qualification byte for byte.

The next `accept-stream` fixture preserves 37 instructions from
three retained predicates. It returns 93 in both SDK formats.
Profile 33 refuses the binary before execution. The fixture
isolates text `CMP_NE` and a short-circuit local that holds a
boolean or integer before a conditional branch.

[ADR 0150](../../docs/adr/0150-qualify-bounded-v3-sse-batch-helpers.md)
records the host contract. The compiler, VM, exact inputs and
receipts are indexed in `work/program-v3-sse-batch-helpers-2026-12-14`.
