# ADR 0164 — Qualify bounded NIL bundled contracts

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0163

## Context

The unchanged `contracts.matrix` edition contains 222,875 bytes. Its
core library catalogue and application declarations use different
parts of the compiler's type and instruction vocabulary. Its active
application reads and mutates nominal records, then calls a compiler
specialization whose receiver uses the generic base name in the
serialized signature.

## Decision

Select host profile 46 through `bundled_contracts`. Set a 224 KiB ceiling
for the exact supported compiler core catalogue in textual NIL. Verify
five ordered catalogue ranges against their pinned byte identities.
Retain the complete edition in its manifest, digest and execution
witness. Keep the verified catalogue declarations outside the callable
plan and refuse references to their reserved symbols in application
declarations and instructions, including dead bodies. Validate other
declarations through the bounded Flow parser. Earlier-size editions
retain the preceding textual NIL and v5 path.

Bind the exact compiler specialization for `Envelope<Meter>` to its
concrete nominal record when the declaration, receiver and layout agree.
Keep the existing execution limits, authored main intent and explicit
service ceiling. The contract edition exercises the console grant.

## Acceptance

Compare untouched `contracts.matrix` with the pinned SDK and compare a
separately compiled, authored textual bundle through raw and packaged
admission. Refuse catalogue mutations, application references into the
catalogue, mismatched receiver declarations, denied console authority
and oversized editions. Guest execution remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
