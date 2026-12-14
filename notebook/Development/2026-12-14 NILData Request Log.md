---
title: "Anomalous — NILData Requests"
date: 2026-12-14
tags: [nil, ny, matrix, antimatter, execution, conformance]
status: active
---

# NILData Requests

The pinned NIL compiler at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced the original 13-instruction `nildata.request` wrapper.
The retained fixture parses JSON, reads its object and array
members, extracts UTF-8 text and handles malformed input. Both
SDK formats and both host paths return 99. The host receipt
records 221 instructions at a zero service ceiling.

The byte-framed SDK observer measured 46 exact replies in both
formats. The authored assertion fixture checks those replies
and returns 100 on all paths. The host receipts record 2,902
instructions. Cases include canonical object order, exact number
spellings, escaped Unicode, present null, missing members, array
bounds and malformed diagnostics with byte offsets.

The independent wire fixture checks the two-cell reply directly
and returns 101 in 211 instructions on both host paths. It also
verifies raw NUL, invalid UTF-8 and the SDK's diagnostic for a
duplicate decoded key containing an escaped NUL.

Iterative parsing uses fixed scratch. The parser can visit 1,024
nodes per request, and scan, compare and render work is charged
against a separate run-local budget. The host paths agree on
13 pre-execution refusals and four runtime faults. Array and text
output use the existing arenas. A failed reply allocation leaves
both arenas consistent, and a new execution restores the budget.

Profiles 14, 20 and 21–36 reproduced their receipts. The binary
corpus matched 28 invocations across 21 roots and reproduced all
45 production refusals. Both Antimatter inventories match byte
for byte.

All 18 repository checks passed against 951 frozen non-Markdown
files. The host disk guard stopped the first mixed Ny and Matrix
vessel run. The retry passed after temporarily moving the generated
Cargo incremental cache, which was restored afterward. The native
manifest image, mixed vessel image, and vessel transcript match the
previous qualification byte for byte.

## Real decoder admission

The retained `decode-chat-packet` fixture reaches the current
enum-table limit at 11 wire rows. The rows include seven canonical
choices and four copies of a compiler Option alias. Separate
SDK fixtures pin the `Result<i64,text>` schema and
`convert.try_to_i64` intrinsic used to read the NILData size
reply. Both host paths refuse those fixtures before execution.

The compiler, VM, exact inputs and receipts are indexed in
`work/program-v3-nildata-request-2026-12-14`.
[ADR 0154](../../docs/adr/0154-qualify-bounded-v3-nildata-requests.md)
