---
title: "Anomalous — NIL Text Byte Reads"
date: 2026-12-03
tags: [nil, ny, antimatter, execution, conformance]
status: active
---

# NIL Text Byte Reads

Both retained Antimatter Next editions contain the same nine-instruction
`text.byte_at` wrapper. The desktop has one call to that wrapper and 71
`STRLEN` instructions. The server has 77 calls and 168 instructions,
respectively. These counts describe the encoded editions.

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` compiled
the 10,866-byte Ny binary v3 fixture with the exact unmodified wrapper
shape. The v3 and text editions return 75 on the pinned VM. Profile 24
returns 75 after 391 instructions through both admission paths with
a zero ceiling and no output.

The wire fixture returns 76 after 155 instructions on both profile 24
paths and matches the pinned VM. It checks byte length and indexing of
empty text, decoded escape sequences, and borrowed and computed
multibyte text. Indexes inside a character return individual unsigned
bytes. A negative index, the exact end, and signed index extremes
outside the text return `-1`. The executor test also checks bytes from
two-, three- and four-byte characters and verifies the text arena
remains byte-identical after the reads.

The proof covers 14 pre-execution refusal cases in both lanes, including
the previous profile, an unknown wrapper annotation, wrong operand
types and mismatched interop shapes. Profile 24 preserves the earlier
Matrix console fixture's output with its grant and refuses it under a
zero ceiling. Both Antimatter package editions exceed the 64 KiB
execution cap.

Profiles 21, 22 and 23 reproduce their previous receipts. The corpus
replay includes 28 matches across 21 roots and all 45 production
refusals. Both retained Antimatter inventory reports match their
qualified copies byte for byte.
All 18 repository checks passed against 895 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.

The next bounded array shapes are the immutable i64 and text literals
and their length and index reads. The existing executor already models
these array types. The Antimatter desktop and server contain 7 and 61
matching encoded literal sites, respectively.

[ADR 0141](../../docs/adr/0141-qualify-bounded-v3-text-byte-reads.md)
records the host contract. The compiler, VM, exact inputs and
regression receipts are indexed in `work/program-text-bytes-2026-12-03`.
