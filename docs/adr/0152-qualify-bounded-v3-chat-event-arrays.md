# ADR 0152: Qualify bounded v3 chat event arrays

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104, 0149 and 0151

## Context

Antimatter stores chat output events in `Chat_turn.events`. Its
`accept-packet` helper appends records, and
`acknowledge-events` copies the unread events into a replacement
array. The compiler names the element type
`antimatter::local_chat::Chat_event` in the field declaration and
array constructor.

## Decision

Use host tag 35 through `binary_v3::chat_event_arrays` and
`conformance::validate_binary_v3_chat_event_arrays`. Inherit the
profile 34 execution bounds and service accounting.

Admit the exact `Chat_turn.events` field with its qualified
`array<Chat_event>` type and the array literal for that element
name. Resolve the name to the current edition's declared record
layout. Array construction, append, indexed reads and field
assignment preserve that nominal layout.

Store the array's existing descriptor handle in the record field.
Reads and assignments check the handle's element layout against
the field type. An unset field reports `record_uninitialized`.
An invalid element index reports `array_bounds`. Aliases keep
their backing when the array grows or the field receives a
replacement handle. The 128-descriptor and 1,024-cell arena
limits still apply.

The added forms derive zero service grants. Exact edition identity,
authored intent and the caller's ceiling govern admission.

## Acceptance

Compare the retained acknowledgement body and append operations
with the pinned compiler. Run both host paths and the pinned VM
through array initialization, append, indexed read, field
replacement, and byte accounting. Check live aliases, nominal
layout mismatches, capacity exhaustion and uninitialized reads.
Replay earlier profiles and boot continuity. Native interpreter
deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
