---
title: "Anomalous — NIL Immutable Arrays"
date: 2026-12-03
tags: [nil, ny, antimatter, execution, conformance]
status: active
---

# NIL Immutable Arrays

The retained Antimatter Next desktop and server editions contain 7 and
61 literal sites with the qualified `i64` or `text` element type. This
inventory counts encoded sites. The existing bounded array arena supplies
typed storage to profile 25.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` compiled
the authored Ny program to a 13,596-byte v3 edition and a text edition.
Both editions return 77 on the pinned VM, and both profile 25 paths
return 77 after 328 instructions. The fixture passes integer and text
arrays across helper calls, reads retained storage after later
allocations, and compares escaped and computed text. A declared read-only
helper named `array__push` resolves as an ordinary function.

The wire fixture returns 78 after 130 instructions and matches the
pinned default-bounds VM. It checks source order, empty arrays, signed
64-bit values, and out-of-range reads at negative indexes, the exact
end and signed extremes. Integer arrays return zero for a missing
element and text arrays return empty text. Both fixtures require zero
service grants and produce empty console output.

The proof checks 18 pre-execution refusals in both lanes, including
indexed writes, the undeclared `array__push` fallback and the same
fallback in unreachable code. The executor reports `array_limit` when a
run exceeds 128 descriptors, including empty literals. The previous
console fixture still uses the trusted console ceiling. Both Antimatter
package editions exceed the 64 KiB execution cap.

Profiles 21 through 24 reproduced their prior receipts. The corpus replay
includes 28 matches across 21 roots and all 45 production refusals. Both
Antimatter inventory reports match their qualified copies byte for byte.

All 18 repository checks passed against 899 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.

The server's Matrix `join-parts` helper gives the next bounded text
append target. Its binary body contains 69 instructions and two
`CALL array__push 2` sites. The other emitted instruction forms are
within the profile 25 vocabulary. The exact source comes from nil-web
`b7b3c6fddf88d43365131b0a87f948d45a39a0de` in
`nilweb/http/sse.matrix`. An authored fixture can check its joined
text, shared handles and bounded arena relocation.

[ADR 0142](../../docs/adr/0142-qualify-bounded-v3-immutable-arrays.md)
records the host contract. The compiler, VM, exact inputs and
regression receipts are indexed in `work/program-immutable-arrays-2026-12-03`.
