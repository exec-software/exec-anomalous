---
title: "Anomalous — NIL JSON-over-SSE"
date: 2026-12-14
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# NIL JSON-over-SSE

The unchanged fixture connects the retained Antimatter `accept-stream`,
`feed-sse`, `accept-packet` and `decode-chat-packet` bodies. Its
compiler receipt verifies 57 functions against the retained server.
The harness supplies the Responses and Anthropic decoder stubs,
`complete-turn` and `settle-turn`.

The pinned SDK returns 104 for both the binary v3 and text editions.
Raw validation and packaged admission return 104 in 21,427 instructions
at a zero service ceiling. The witness checks ordered `r` and `café`
events, finish and `[DONE]`, plus the exact malformed-JSON error and
absence of events from the malformed fragment. A run with 12 frames
succeeds. Eleven frames and one instruction below the required fuel
produce the respective limit faults.

The edition has 128,441 serialized bytes, 130,593 lowered bytes,
65 functions, 2,696 instructions, 207 labels and 484 validation blocks.
Profile 39 sets limits of 128 KiB serialized, 160 KiB lowered,
80 functions and 512 validation blocks. The executor's existing runtime
limits cover the witness. Profile 38 continues to refuse the full
edition at the wire limit. Both profiles accept the compact decoder
and packet callback control with identical receipts.

On x86-64, the shared host validation workspace grew from 816,080
to 1,057,488 bytes. The freestanding workspace keeps its existing
layout. Package checks confirm the selected profile controls admission
even when both package tags are rewritten.

Boundary fixtures exercise the wire, lowering, function and validation
block limits separately. Both host paths agree on eight returning
binary fixtures and ten pre-execution refusals, including the retained
desktop and server editions that exceed the wire cap. Profiles 14,
20 and 21–38 reproduced all 5,676 artifacts after normalization of
scratch paths and verified probe fingerprints. Both Antimatter
inventories and the earlier corpus receipts match byte for byte.

All 18 repository checks passed against 959 frozen non-Markdown files.
The native manifest image, mixed Ny/Matrix vessel image and vessel
transcript match the prior checkpoint byte for byte. The generated
Cargo dependency cache was temporarily moved to RAM for disk headroom
and restored after the checks.

## Next integration

Use the retained `complete-turn` body with its existing settlement
stand-in. The success case already sets `has_answer` while delivering
`café`. Add a fresh turn that receives only `[DONE]` to check the
exact no-answer diagnostic. The retained settlement body calls the
monotonic clock and closes the network exchange. Qualify those service
boundaries before integrating settlement.

The compiler references, proof receipts and regression results are
indexed in `work/program-v3-genuine-json-sse-2026-12-14`.
[ADR 0156](../../docs/adr/0156-qualify-bounded-v3-genuine-json-sse.md)
