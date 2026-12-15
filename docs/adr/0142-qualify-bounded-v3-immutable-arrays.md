# ADR 0142: Qualify bounded v3 immutable arrays

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0104, 0109, 0138 and 0141

## Context

The retained Antimatter Next desktop and server editions contain 7 and
61 array literal sites with `i64` or `text` element types. The existing
bounded executor already represents these immutable arrays, including
their lifetimes across function calls. Binary v3 needs to admit the
corresponding compiler records.

## Decision

Use host tag 25 through `binary_v3::immutable_arrays` and
`conformance::validate_binary_v3_immutable_arrays`. Include the
profile 24 instructions and admit these additional wire forms.

```text
NEW_ARRAY_LITERAL <count> i64
NEW_ARRAY_LITERAL <count> text
LEN
GET_INDEX
```

Allow exactly `array<i64>` and `array<text>` as array function parameter
and return types. Validate element kinds, literal counts, call arguments
and index operands through the existing plan verifier. Each literal
preserves source order and creates a fresh typed handle, including
empty literals. Handles share immutable array and text storage through
locals, parameters and returns.

Use the pinned VM's default bounds behavior from ADR 0109. An out-of-range
integer array read produces zero, and an out-of-range text array read
produces empty text. Keep the existing literal and arena limits. Reject
array mutation opcodes and the undeclared `array__push` fallback in this
profile. Calls still resolve declared and local functions in the existing
order. The array forms require no service grant. Keep the prior console
ceiling, authored intent, and original binary identity.

## Acceptance

Compile an authored Ny fixture and match the pinned default-bounds VM.
Exercise both types, empty and populated literals, helper signatures,
aliasing and signed index boundaries. Verify that the declared helper
path works and that an undeclared mutation call refuses even in
unreachable code. Exercise bounded storage exhaustion in the candidate.
Replay earlier profiles and run repository regressions.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
