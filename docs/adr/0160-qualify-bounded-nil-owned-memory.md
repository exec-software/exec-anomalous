# ADR 0160 — Qualify bounded NIL owned memory

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0159

## Context

The unchanged `memory.matrix` edition uses scoped ownership, element
offsets, explicit byte storage and a reference to a nominal record. The
pinned SDK returns zero and writes 21 bytes. The compiler emits owned
pointer views as ordinary local copies. Their encoded forms carry the
allocation identity through a move without encoding source borrow modes.

## Decision

Explicitly select host profile 42 through `owned_memory`. Its textual NIL
and binary v5 paths bind admission to the original edition and derive
authority against the existing authored-intent requirement and service
ceiling. Editions without the new memory operations keep the prior
format rules. The new operations are incompatible with typed fault
instructions and legacy opaque `i64` buffers within the same edition.

Each frame may have one active owned scope, one owned `i64` allocation
and one explicitly released `u8` allocation. Validation checks that an
allocation or move stores and binds the same owner local in sequence.
Branches must agree on live ownership at their join. Buffer handles stay
in their frame and cannot enter signatures or aggregates. Direct calls
can run with a live allocation in the caller. Indirect calls and method
dispatch require an idle memory state.

Operations use descriptor identities and checked element offsets inside
an executor-owned arena. A run charges up to 128 allocations and 1,024
cells cumulatively. Release clears the cells and retires the descriptor.
Pointer arithmetic permits one past the end. Dereferencing that offset
or moving outside the allocation reports `array_bounds`. Byte-buffer
reads outside bounds yield zero and writes to those indices leave the
buffer unchanged. In either buffer class, an integer count below one
allocates one element. A reference to a declared non-class record keeps
its exact nominal identity and sees mutations through the existing
record handle.

## Acceptance

Compare the unchanged corpus edition and a separately authored text and
v5 pair with the pinned SDK. Verify moved and retired handles, buffer
bounds, allocation exhaustion, and workspace reuse after interruption.
Keep the native interpreter gate under
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
