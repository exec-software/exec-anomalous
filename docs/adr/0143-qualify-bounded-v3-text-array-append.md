# ADR 0143: Qualify bounded v3 text-array append

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0104, 0118, 0138 and 0142

## Context

Antimatter Next's server uses the Matrix `join-parts` helper to assemble
server-sent event fragments. Its retained binary v3 function contains
two `CALL array__push 2` instructions that append text. Profile 25
already supplies the literal arrays, reads, text concatenation and
control flow in the helper.

## Decision

Use host tag 26 through `binary_v3::text_array_append` and
`conformance::validate_binary_v3_text_array_append`. Include all
profile 25 forms. Resolve the exact undeclared `CALL array__push 2`
fallback after local and declared functions. The verifier checks
the arity across the edition and checks reachable operand types from
each function entry. The operation consumes an `array<text>` handle
and a text value in that order and has no result or service grant.

Use the existing indexed storage arena with 128 descriptors and 1,024
cumulative cells. An array at the arena tail uses one additional cell.
Growth elsewhere charges the full new length, moves the values and
clears the previous extent. The descriptor remains stable across
relocation, so every alias observes the new element. Text references
retain their existing execution lifetime. Capacity and kind checks
precede any arena changes. Exhaustion returns `array_limit`.

Reject indexed writes, pointer and buffer operations, and fallback
append with an integer array or a non-text value. Profile 25 retains
read-only storage and earlier indexed-storage profiles keep their
integer append contract. Preserve the original binary identity,
authored main intent, and caller's service ceiling.

## Acceptance

Compare the compiler-authored Matrix fixture and the wire fixture with
the pinned VM at zero grants. Exercise empty, singleton, and odd
fragment counts, Unicode and escaped bytes, writes through aliases
across helper calls, and existing typed read defaults. Check exact
capacity and refusal after one additional cell, and replay earlier
indexed-storage and binary profiles. Native interpreter deployment
continues to follow
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
