# ADR 0157 — Qualify a bounded NIL monotonic clock read

- Status — Accepted for experimental host qualification
- Date — 2026-12-14
- Builds on — ADRs 0104, 0131 and 0156

## Context

Antimatter's retained `settle-turn` records a completion timestamp using
`std_time.monotonic_milliseconds`. The release SDK implements this call
from a steady clock with an unspecified epoch. The native startup descriptor
already names a clock grant, and the bounded NIL interpreter needs its own
admission rule and an explicit provider.

## Decision

Select host binary v3 profile 40 through `binary_v3::monotonic_clock` or
`conformance::validate_binary_v3_monotonic_clock`. Admit the exact
`INTEROP_CALL std_time monotonic_milliseconds 0 i64` form and its verified
SDK wrapper. Each call site contributes the `monotonic_clock_read`
service bit to the whole-edition authority union. The caller's ceiling
must cover the derived requirements. The profile retains the profile 39
edition, validation and execution bounds. Earlier profiles retain their
original authority masks.

The host caller supplies a provider through `execute_with_clock`. Each
authorized request carries the held edition digest and a one-based
sequence within the execution. The executor accepts signed millisecond
readings with an unspecified epoch and permits equal readings. An absent
provider, a refusal or a backwards reading terminates execution with a
service fault. The executor issues each read once. Instruction fuel
bounds the number of calls.

## Acceptance

Compare the unchanged two-read fixture with the release SDK in both
formats. Run raw validation and packaged admission with an injected
clock, then exercise denied authority and provider failure. Verify
request identity and sequence and keep earlier profile receipts.
A native clock provider requires task-bound mediation under the
[native execution gate](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
