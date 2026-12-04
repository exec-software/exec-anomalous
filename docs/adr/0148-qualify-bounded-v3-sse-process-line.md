# ADR 0148: Qualify bounded v3 SSE process-line

- Status: Accepted for experimental host qualification
- Date: 2026-12-04
- Builds on: ADRs 0104, 0136, 0146 and 0147

## Context

Antimatter Next's `process-line` returns a Result whose success
payload is the qualified SSE event Option. The pinned compiler
emits a Result return signature and variant instructions without
type operands. Its enum table contains the Option declaration and
compiler aliases.

## Decision

Use host tag 31 through `binary_v3::sse_process_line` and
`conformance::validate_binary_v3_sse_process_line`. Recognize the
exact emitted Result signature and derive one internal
`Result<Option<nilweb::http::sse::sse_event>,text>` layout. Resolve its
success payload to the validated Option layout. The original edition
bytes continue to determine the identity.

Accept the emitted erased `Result::Ok 1`, `Result::Error 1`, and
`Option::None 0` constructors and exact supported tag tests. An
erased one-payload extraction must follow the compiler's contiguous,
same-line pattern. It loads a local, tests its tag, branches on false,
and reloads the same local before extraction. The branch targets a
label outside that sequence. Lower the pattern to the existing
typed operations. The verifier checks exact stack and local kinds,
and the executor checks the active payload shape.

Represent the nested Option with one inline child tag and its
terminal payload. `Ok(None)` has no leaf and `Ok(Some(event))`
retains the original nominal event record handle. Error carries
text through the existing byte storage. The operation derives zero
service grants. Authored intent and the caller's ceiling continue
to govern admission.

## Acceptance

Compare the original `process-line` and an independent wire
fixture with the pinned VM. Exercise the BOM path, NUL rejection
in an event ID, empty and populated dispatch, and the SSE data-limit
error. Check exact error bytes, event aliases, and rejection of
wrong payloads and extraction shapes. Replay earlier profiles and
boot continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
