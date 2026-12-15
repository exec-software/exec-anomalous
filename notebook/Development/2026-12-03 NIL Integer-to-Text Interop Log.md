---
title: "Anomalous — NIL Integer-to-Text Interop"
date: 2026-12-03
tags: [nil, ny, antimatter, execution, conformance]
status: active
---

# NIL Integer-to-Text Interop

Each retained Antimatter Next edition contains four direct calls to the
runtime integer-to-text helpers. One typed and one untyped call name
`_int_to_string`, and one of each names `_int64_to_string`. Both CLI
inventories record the calls and the two annotated compiler wrappers.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` compiled
the Ny fixture to 3,823 bytes of binary v3. The two annotated wrapper
bodies match the corresponding ones in both package editions. The compiler
emits direct calls in main. The pinned VM returns 73 from both the v3 and
text editions. Profile 23 returns 73 after 62 instructions on both paths
with a zero service ceiling and empty output.

A wire fixture executes all four forms and compares their results as
text. It tests the signed 64-bit minimum and maximum, zero, and 2147483648.
The typed `i32` operand preserves that last value as `2147483648`.
An explicit `CAST i32` ahead of the same call produces `-2147483648`.
The wire fixture returns 74 on the pinned VM and both profile 23 paths
with no console output.

The differential proof covers 13 pre-execution refusal cases in both lanes,
including unsupported providers, call shapes, a modified wrapper annotation,
and a text value supplied where an integer is required. Profile 22 refuses
the new fixtures. Profile 23 preserves the previous console fixture's output
with a grant and refuses its effects at ceiling zero. Both retained
Antimatter editions exceed the existing 64 KiB execution cap.

The v3 profile 22 replay reproduced its authored fixture receipts.
The v5 profile 21 replay reproduced the 45 corpus receipts, including
28 matches across 21 roots and all 45 production admission refusals.
Both Antimatter inventory reports match their pinned copies byte for byte.
All 18 repository checks passed against 891 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.

The next observed text forms are indexed byte reads and byte length.
Each edition has one `text.byte_at` interop wrapper. The desktop has one
call to that wrapper and the server has 77. The editions have 71 and
168 `STRLEN` instructions, respectively. These operations return
integers from the existing decoded text bytes.

[ADR 0140](../../docs/adr/0140-qualify-bounded-v3-integer-text-interop.md)
records the host contract. Exact inputs, VM evidence and repository tests
are indexed in `work/program-integer-text-2026-12-03`.
