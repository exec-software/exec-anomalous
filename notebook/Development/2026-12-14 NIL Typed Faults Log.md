---
title: "Anomalous — NIL Typed Faults"
date: 2026-12-14
tags: [nil, matrix, ny, execution, conformance]
status: active
---

# NIL typed faults

Host profile 41 runs the unchanged `fault-handling.matrix`,
`faults-twin.ny` and `faults.matrix` editions. Each returns zero
and emits the same 65 bytes as the pinned SDK in 153 Anomalous
instructions. This covers a guarded read fault, cleanup, rethrow
across calls and the cleanup path that replaces an earlier return.

The raw corpus rose from 28 to 31 matches across 45 invocations
and from 21 to 24 matching roots across 38. All 45 unchanged
editions refuse packaged admission. The mixed fault-and-ownership
edition continues to refuse raw validation. Its profile 41 packaging
attempt reports missing authored intent first.

The separately authored text and binary v5 fixtures run through both
host paths. Both formats exercise source-ordered guards and an
`always` paragraph that replaces a read fault with a write fault.
The uncaught fixture preserves its earlier console output and
terminates after cleanup. The matching test also rejects binding a
different nominal record with identical fields. A protected-stack
witness retains the caller's operand over a cross-frame rethrow and
reuses the workspace after execution limits.

All 18 repository checks passed on their first attempt against the same
971 inventoried source files. The native manifest and Ny vessel boot
images and the Ny boot transcript match the previous checkpoint byte
for byte. Linux loader checks used the retained, hash-pinned inputs.

The pinned SDK run of unchanged `memory.matrix` produced 21 output
bytes. Its owned allocation, checked offsets, indexed storage and
nominal record alias provide the next corpus target.

The source pins, corpus comparisons and runtime receipts are indexed
in `work/program-binary-v5-typed-faults-2026-12-14`.
[ADR 0159](../../docs/adr/0159-qualify-bounded-nil-typed-faults.md)
