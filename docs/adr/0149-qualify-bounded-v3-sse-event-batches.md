# ADR 0149: Qualify bounded v3 SSE event batches

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104, 0118, 0146 and 0148

## Context

Antimatter Next's `feed-sse` accumulates delivered records in an
event array. It returns the array in `Result.Ok` or text in
`Result.Error`. The compiler emits the batch Result layout alongside
the event Option and the concrete Option aliases.

## Decision

Use host tag 32 through `binary_v3::sse_feed` and
`conformance::validate_binary_v3_sse_feed`. Admit the exact
`nil::std::core::Result<array<nilweb::http::sse::sse_event>,text>`
schema with ordered Ok and Error variants. The typed wire constructors,
tests, and extraction bind to this layout. The separate nested Result
from `process-line` keeps its existing rules.

Event arrays retain the nominal element layout. The verifier checks
literal elements, append operands and function signatures against it.
Length and indexed reads expose the array size and nominal event
record. The existing record handles preserve identity across array
growth and Result extraction. A missing event index returns
`array_bounds` so a read never supplies an integer where the plan
expects a record.

Use the existing 128-descriptor, 1,024-cell array arena. Relocation
follows the same accounting as text arrays. The successful Result
holds the original array handle inline. Array or shape failures return
structured errors. All added operations derive zero service grants.
Exact edition identity, authored intent and the caller's existing
ceiling govern admission.

## Acceptance

Compare the original `feed-sse` and `reject-fragment` helpers with
the pinned VM. Run empty and ordered batches, split UTF-8 and CRLF,
exact error text, and rollback after an invalid fragment. Check
nominal array identity through relocation and extraction, capacity,
and the record-index policy. Replay prior profiles and boot
continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
