# ADR 0140: Qualify bounded v3 integer-to-text interop

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0104, 0112, 0138 and 0139

## Context

The exact Antimatter Next desktop and server editions each contain one
untyped call and one typed call to both runtime integer-to-text helpers.
Both pinned VM implementations format the signed integer they receive.
The compiler emits an explicit cast where it needs signed 32-bit narrowing.

## Decision

Use host tag 23 through `binary_v3::integer_text` and
`conformance::validate_binary_v3_integer_text`. Admit only these additional
v3 operand sequences.

```text
INTEROP_CALL runtime _int_to_string 1 text
INTEROP_CALL runtime _int_to_string 1 text i32
INTEROP_CALL runtime _int64_to_string 1 text
INTEROP_CALL runtime _int64_to_string 1 text i64
```

Lower each sequence to the existing bounded integer-to-text operation.
Check the stack operand as a signed integer and format the full value.
The optional type operand describes the wire signature. An explicit
`CAST i32` performs narrowing.

Recognize the passive `@interop("runtime")` annotation on the two exact
`nil.std.text` wrappers. Validate each emitted name, parameter, result and
complete instruction body before lowering its typed call. Formatting runs
inside the executor and requires no service grant. The existing console
ceiling governs all console instructions in the edition. Keep the binary
identity, authored intent, execution bounds and prior profile contracts.

## Acceptance

Compile an authored Ny fixture with the pinned SDK and compare the v3 and
text results. Exercise all four binary forms under a zero ceiling. Cover
signed extrema, zero, and a value that changes only when explicitly cast
to i32. Refuse malformed or unsupported operand sequences and annotations
before dispatch. Replay earlier profiles and run repository checks.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
