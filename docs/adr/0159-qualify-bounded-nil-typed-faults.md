# ADR 0159 — Qualify bounded NIL typed faults

- Status — Accepted for experimental host qualification
- Date — 2026-12-14
- Builds on — ADRs 0104, 0131 and 0137

## Context

Three unchanged Matrix corpus roots exercise nominal fault payloads,
ordered handlers and cleanup across calls. The pinned SDK returns zero
and writes the same 65 bytes for each root. These inputs are textual NIL.
The earlier interpreter profile refuses the fault operations.

## Decision

Select host profile 41 explicitly through `typed_faults`. The profile
accepts textual NIL and binary v5. It admits exact nominal record
payloads, scoped fault regions, saved slots, matching, binding, drop,
resume and rethrow. Its edition and execution budgets follow the
bounded v5 policy. Console authority and authored intent use the
existing admission rules.

Validation resolves each landing label inside its owning function.
It checks protected operand prefixes, matching region leaves and
saved-slot lifetime on the ordinary and exceptional control-flow paths.
The pending payload must be saved at the landing before ordinary
execution continues. Returns require a cleared fault state. Each frame
supports eight active regions and sixteen saved-slot names. Fault-bearing
editions refuse opaque buffer allocation and release. Active regions
refuse indirect and method calls.

Execution retains the raised record identity and source line across
calls. Unwinding discards the task's intervening VM frames and restores
the handler's stack height and saved-slot scope. Resume consumes its
saved slot and rethrow retains it. An unhandled fault terminates with
`unhandled_fault` at the original raise site. Resource and service
failures use their existing executor status paths.

## Acceptance

Compare all three unchanged corpus editions against the pinned SDK
through raw conformance. Use separately authored text and v5 editions
to check packaged admission, ordered guards and replacement during
cleanup. Verify malformed metadata, denied authority and unhandled
faults. Keep the complete corpus evidence and native execution gates
under [ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
