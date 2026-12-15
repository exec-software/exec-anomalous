# ADR 0169 — Qualify bounded NIL telemetry relay

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0163 and 0168

## Context

The unchanged 114,044-byte `telemetry-relay.matrix` edition combines
typed globals, nominal aggregates, class dispatch, scoped and raw
byte storage, typed faults, scalar workers and time operations. It
includes compiler context registrars and an unused native-only
assembly function. The SDK test asserts exit status. One console
value depends on the initial wall-clock reading.

## Decision

Select host profile 51 through `telemetry_relay`. Limit the unbundled
telemetry route to 128 KiB and retain the 416 KiB public envelope for
earlier profiles. Validate the registrar metadata against the
book, routine, line and context it names. Keep the verified
registrars and the exact dormant assembly declaration outside the
execution plan. Validate all application bodies and preserve edition
identity through packaging and execution.

Bind each global name to one wire width. Check signed i32 range
before storing into an i32 slot. Keep the existing integer
representation and preserve the compiler's explicit i32 casts. Check integer enum payload width against the
selected variant. Bind specialized envelope receivers to their
concrete measurement layout. Support integer array fields and a
three-edge class branch with exact inherited field types and checked
method signatures.

Require every raw-byte owner and its full direct-call and worker
closure to stay free of typed faults and virtual or indirect
calls. The existing ownership, release, and unwind guards still
apply. Use the existing console, wall-clock and sleep grants.

## Acceptance

Rebuild the exact edition and an independent witness with the
pinned SDK. Compare every stable output byte and verify the
clock-derived score against both the SDK process clock and the
injected host clock. Check grant ceilings, malformed metadata,
typed layout mismatches and refusals before dispatch. Guest
execution remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
