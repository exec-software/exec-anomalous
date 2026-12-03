# ADR 0139: Qualify bounded binary NIL v3 execution

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0100, 0104, 0131, 0137 and 0138

## Context

The qualified v3 inspector measures the compiled Antimatter Next editions.
A small compiler-authored Matrix or Ny program can use the same v3 format
with closed functions, ordinary records and the existing console service.
This provides a bounded execution checkpoint for the encoding the package
uses.

## Decision

Use host derivation tag 22 through `binary_v3::encode` and
`binary_v3::admit`. Use `conformance::validate_binary_v3` for the
separate raw validation witness. Share the binary v3 and v5 executable
decoder, requiring the selected wire version and its full section set.
For v3, decode the common contents of its five sections and preserve
instruction source lines. V5 provides the additional class and
source-debug sections under its existing profile.

The production envelope binds the original binary edition, its SHA-256,
and the authored main intent. Validate the full edition and derive its
console authority before admission. A trusted console ceiling governs
both execution paths. Text, v3 and v5 retain distinct admission tags.
Type-annotated schemas and dynamic interop remain outside the executable
subset. Each binary edition and its decoded representation have a
64 KiB cap, with the same function, parameter and instruction limits as
profile 21. The v3 inspector has a separate 3 MiB cap for package review.

## Acceptance

Use the pinned compiler to produce authentic v3 Matrix and Ny editions
and their textual twins. Match signed results and console bytes against
the pinned VM. Verify denial at a zero console ceiling, refusal of an
unannotated production edition, and version and profile separation.
Exercise the two retained Antimatter editions against the execution cap.
Replay the existing v5 and textual corpus and run repository regressions.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
