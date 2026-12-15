---
title: "Anomalous — NIL Fault Ownership"
date: 2026-12-15
tags: [nil, matrix, memory, faults, conformance]
status: active
---

# NIL ownership during faults

The unchanged textual `faults-and-ownership.matrix` edition returns zero
and matches the pinned SDK's 17 output lines and 117 bytes in 280 Anomalous
instructions. It exercises a retained empty scope, typed fault handlers,
owned byte pointer aliases, a map and the existing read–sleep–read sequence.
Raw matches rise from 34 to 35 across 45 invocations and from 27 to 28 across
38 roots. All 45 unchanged editions refuse packaged admission. The other
44 raw and packaged receipts match the previous corpus ledger.
The frozen probes also reproduce 1,725 earlier receipts.

Both authored formats return 114 and emit the same 50 bytes as the SDK.
One fault retires a live allocation in its handling frame, where a fresh
allocation reads as zero. A callee raises from a different live allocation
and the relay rethrows. The caller's live buffer and interior aliases
survive. The SDK allocation profiles show four releases and zero live
buffer bytes at completion in both formats.

The executor tests check retirement of descriptor identities, clearing of
cells and retention of the survivor's current owner. The proof also checks
that a retained scope cannot be explicitly left, retired aliases cannot be
loaded, raw buffers cannot be mixed into a typed fault edition, and byte
pointer offset and dereference errors stay bounded.

The initial host dependency archive predated the wall-clock and sleep
service identifiers. Rebuilding the manifest dependency invalidated
the stale metadata without changing its source.

All 18 repository and VM checks passed on the first attempt against the
same 987 inventoried source files. Both native boot images and the Ny
boot transcript match the previous checkpoint byte for byte. Linux loader
checks used the retained, hash-pinned inputs.

The next pinned editions are `context-and-interop.matrix` and
`context-interop.matrix`. The SDK executes only their console path.
The unused registration and native-only bodies need an inert declaration
contract before the unchanged editions can be admitted for raw execution.

The pinned inputs and receipts are indexed in
`work/program-fault-ownership-2026-12-15`.
[ADR 0162](../../docs/adr/0162-qualify-bounded-nil-fault-ownership.md)
