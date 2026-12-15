# ADR 0167 — Qualify bounded NIL extensions

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0166

## Context

The unchanged `extensions.matrix` edition contains 420,485 bytes. Its
reachable code extends text, integers, a measurement record and a
concrete `envelope<i64>`. The compiler lowers each extension to an
ordinary call with the receiver as its first argument. The full SDK
bundle also includes unused pattern, text and collection declarations.

## Decision

Select host profile 49 through `bundled_extensions` and cap its textual
editions at 416 KiB. Authenticate the SDK catalogue around the
application and retain the complete edition bytes for validation and
admission. Keep the verified dormant bodies outside the callable
plan. Check the compiler's repeated pattern Option aliases for their
exact payload and common book namespace. Reserve every omitted symbol.

Use the existing call path and nominal record checks for receivers.
A receiver must match the concrete parameter type even when another
record has the same field layout. Keep the exact shared empty-string
constant and the application constants available. Use the existing
console grant and authored main intent requirements.

## Acceptance

Compare the unchanged edition and an independently compiled extension
program with the pinned SDK. Test integer bounds, empty and nonempty text
repetition, record fields and concrete generic receivers. Refuse
modified catalogue entries and calls to inert definitions before
dispatch. Guest execution remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
