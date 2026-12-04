# ADR 0146: Qualify the bounded v3 SSE event Option

- Status: Accepted for experimental host qualification
- Date: 2026-12-04
- Builds on: ADRs 0104, 0136, 0144 and 0145

## Context

Antimatter Next's `dispatch-event` returns `None` for an empty event
and `Some` with an SSE event record when data is present. The binary
edition carries a canonical Option layout and repeated concrete
compiler alias rows.

## Decision

Use host tag 29 through `binary_v3::event_option` and
`conformance::validate_binary_v3_event_option`. Admit the canonical
`nil::std::core::Option<nilweb::http::sse::sse_event>` schema with
ordered variants `Some` carrying the nominal event record and `None`
with no payload. A table may also contain up to two identical alias
rows, using either the isolated SDK or retained Antimatter alias
spelling. Validate every row against the canonical schema and lower
them to one layout. References use the canonical wire name. Function
signatures reuse the existing typed choice parser.

Accept the exact typed `NEW_VARIANT` and `IS_VARIANT` forms for
`Some` and `None`. Accept the emitted `UNWRAP_VARIANT 1` shape
that extracts the event record. The executor retains record identity
inside the choice and returns `enum_shape` if a record extraction
reaches an active `None` value. These operations require zero
service grants. The edition identity still covers all wire bytes,
including the alias rows. The authored intent and caller's service
ceiling continue to govern production admission.

## Acceptance

Compare the original dispatcher, its constructor dependencies, and
independent wire fixtures with the pinned VM at zero grants. Exercise
empty and populated dispatch, event name defaults, Unicode text,
decoder reset and payload aliasing. Check both replayed alias names
and pre-execution rejection of malformed schema, operand types and
unqualified extraction forms. Replay the earlier profiles. Native
interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
