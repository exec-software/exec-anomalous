# ADR 0150: Qualify bounded v3 SSE batch Result helpers

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104 and 0149

## Context

Antimatter Next's `accept-stream` uses the NIL standard library's
`is_error`, `unwrap` and `unwrap_error` specializations for
`Result<array<nilweb::http::sse::sse_event>,text>`. The compiler
emits a nonvoid fallthrough marker after an exhaustive match, and
both extraction helpers call `panic` on the opposite variant.

## Decision

Use host tag 33 through `binary_v3::sse_batch_helpers` and
`conformance::validate_binary_v3_sse_batch_helpers`. Inherit
the profile 32 schemas, capacity limits and service accounting.
In binary v3, admit the exact single operand
`$ny.generated.nonvoid-fallthrough` on `RET` in a function
with a return value. If execution reaches that marker, return
the existing `generated_fallthrough` fault.

Resolve an undeclared `CALL panic` with arity one after checking
local and declared targets. Validate the reachable argument as
text. The operation terminates the block and the executor reports
`program_panic` without sending the argument to any output sink.
It derives zero service grants. The verifier still accounts for
every console instruction, including unreachable instructions.

## Acceptance

Compare the retained helper bodies with the pinned compiler output
and run valid extraction and both opposite-variant cases. Check the
SDK diagnostics and Anomalous fault receipts, reached fallthrough,
computed text, the service ceiling for dead console instructions,
and profile 32 controls. Replay prior receipts and boot continuity.
Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
