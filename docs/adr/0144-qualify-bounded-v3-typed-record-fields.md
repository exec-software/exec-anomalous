# ADR 0144: Qualify bounded v3 typed record fields

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0104, 0116, 0138 and 0143

## Context

The retained Antimatter server's SSE decoder has six integer, three
boolean, three text, and two text-array fields. Its constructor, UTF-8
byte transition, fragment join and reset use the existing binary v3
operations. The binary record declaration and bounded runtime need the
additional field kinds.

## Decision

Use host tag 27 through `binary_v3::typed_record_fields` and
`conformance::validate_binary_v3_typed_record_fields`. Accept the exact
field spellings `bool`, `text`, and `array<text>` from the retained
server. Accept `array<String>` as the compiler's equivalent spelling
in a v3 type declaration. The existing `String` field remains a text
field. These additions preserve the profile 26 instruction set and
field kinds. The original edition bytes determine its identity.

Keep nominal record signatures and exact value kinds in the existing
field verifier. Both assignment and lookup use the receiver's declared
layout. A record stores text and array references in its existing
field cells. The array reference retains its descriptor through
relocation. Replacing that field updates the shared record, and
previously read array handles retain their original descriptor. Boolean
cells retain an exact boolean kind.

The existing record arena holds 128 records and 1,024 field cells.
Text and array cells use their existing backing arenas. An unset
text, boolean, or text-array field returns `record_uninitialized`.
Capacity exhaustion returns `record_limit`. Production admission
requires the existing main intent and caller's service ceiling.

## Acceptance

Compile the original SSE record and helpers in a zero-grant Matrix
fixture. Compare construction, UTF-8 byte transitions and reset with
the pinned VM. Qualify each exact declaration spelling, nominal call
and assignment checks, text-array aliases, field replacement, and
runtime faults. Replay prior profiles and boot continuity. Native
interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
