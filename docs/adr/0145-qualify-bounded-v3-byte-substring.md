# ADR 0145: Qualify bounded v3 byte substring

- Status: Accepted for experimental host qualification
- Date: 2026-12-04
- Builds on: ADRs 0104, 0141 and 0144

## Context

Antimatter Next's SSE decoder uses `append-line-part` to store
fragments sliced by the NIL standard library's `substring`. A byte
boundary can fall inside a UTF-8 code point. The decoder can retain
those bytes in separate text elements and later rejoin them.

## Decision

Use host tag 28 through `binary_v3::byte_substring` and
`conformance::validate_binary_v3_byte_substring`. Admit the exact
undeclared `CALL String__substr 3` fallback after normal local and
declared resolution. It consumes text, an i64 start, and an i64 length
and returns text. The operation derives zero service grants. The
original edition bytes, authored intent and caller's ceiling remain
part of admission.

Use the pinned VM's byte bounds. Clamp negative starts and lengths to
zero. Return empty text at or beyond the end, and clamp positive
length to the bytes remaining. The standard library wrapper applies
its own negative-start check before calling the builtin.

Store computed text as bytes. A computed slice references immutable
bytes already committed to the run's arena. A literal slice charges
only its selected decoded bytes to the existing 64 KiB arena and
reports `text_limit` on exhaustion. Length, indexing, equality, and
concatenation work on the resulting byte sequences. Console output
continues to require its existing grant and UTF-8 policy.

## Acceptance

Compile the retained SSE fragment and NIL substring helpers in a
zero-grant fixture. Match the pinned VM on byte slices and rejoining,
including fragments inside a code point. Check signed extremes,
decoded literal escapes, computed slices at capacity, and the console
boundary. Replay prior binary profiles and boot continuity. Native
interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
