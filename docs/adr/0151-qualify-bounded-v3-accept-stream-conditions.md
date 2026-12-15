# ADR 0151: Qualify bounded v3 accept-stream conditions

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104 and 0150

## Context

Antimatter's `accept-stream` compares SSE data, protocols and turn
phases. The pinned compiler uses `CMP_NE` for text inequality. It
also stores a boolean on one path and integer zero on the other
path of a short-circuit condition. The join reloads the temporary
and immediately branches on it.

## Decision

Use host tag 34 through `binary_v3::accept_stream_conditions` and
`conformance::validate_binary_v3_accept_stream_conditions`. Keep
the profile 33 capacity limits and service accounting.

Specialize `CMP_NE` on two text operands using the existing
bytewise text comparator. Invert its equality result and return
integer 0 or 1. Integer comparisons keep their existing rules.

Allow the boolean/integer local join to feed `JMP_IF_NOT` when
`LOAD_LOCAL` names a canonical `$ny.temp.logical_and.<counter>`
temporary and the branch immediately follows in the same basic
block. The runtime's existing truth test consumes either value
kind. The verifier continues to require an initialized local and
exact operand stack joins. Other mixed local uses follow the
existing rule for an adjacent boolean cast.

Both additions derive zero service grants. Exact edition identity,
authored intent and the caller's ceiling govern admission.

## Acceptance

Compare the three retained predicate windows with output from
the pinned compiler. Run exact text and computed byte comparisons,
both mixed branch routes and the prior-profile control. Verify
pre-execution refusals for invalid comparison types, uninitialized
locals and loads that let the mixed value escape. Replay earlier
profiles and boot continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
