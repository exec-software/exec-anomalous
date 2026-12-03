# ADR 0138: Inspect Antimatter binary NIL v3

- Status: Accepted for bounded host inspection
- Date: 2026-12-03
- Builds on: ADRs 0104, 0131 and 0137

## Context

The retained Antimatter Next desktop and server editions use binary NIL v3.
They contain 502 and 1,165 functions, respectively. Both exceed the
execution bounds qualified for v5. Inspecting the shipped editions gives
the native ABI work an exact view of their type records, instruction forms,
and serialized service calls.

## Decision

Use the shared framing reader to walk the five v3 sections with an explicit
caller size limit up to 3 MiB. The host inspector checks record boundaries,
count limits, function signatures, type and operand spelling, and supported
opcode shapes. It retains borrowed names and visits one instruction at a
time. Keep original section bytes and identify the edition by SHA-256.

Preserve byte-identical repeated enum declarations in the inventory. Reject
conflicting repetitions and duplicate member names. Recognize flagged type
annotations and check that an `@nil_tuple` record preserves ordinal field
names and the corresponding types from its tuple spelling. Retain
function annotations verbatim as descriptive data. Direct interop records
carry a namespace, target, arity and result type, and can carry the explicit
FFI parameter list. Preserve these operands in the report.

Expose a host observer and a deterministic command-line inventory. Observer
rows remain provisional until inspection succeeds. Publish the completed
report after the last section passes, with section and byte information in
refusal diagnostics. Static targets describe encoded sites. Native service
binding still requires ABI contracts, policy, and runtime evidence.

## Acceptance

Compare both exact package editions with the pinned SDK's structured and
flat readers. Match declaration rows, annotations, opcode counts, direct
interop targets and signatures, and calls outside the function table.
Confirm that malformed records and a byte budget below the edition size
refuse without publishing a report. Run the repository regressions.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
