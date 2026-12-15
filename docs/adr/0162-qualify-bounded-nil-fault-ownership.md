# ADR 0162 — Qualify bounded NIL ownership during typed faults

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0159, 0160 and 0161

## Context

The unchanged `faults-and-ownership.matrix` edition uses typed fault
handling, scoped byte storage, an integer map and time requests. It
retains an empty owned scope through its fault handlers and allocates
owned bytes afterward. Qualification also needs compiler-produced
editions that raise while allocations are live.

## Decision

Select host profile 44 explicitly through `fault_ownership` for textual
NIL and binary v5. Admit owned `u8` alongside owned `i64` within the
existing one-scope-per-frame policy and shared allocation budget. Byte
pointers use checked element offsets. Reads widen bytes to `i64` and
writes require an exact byte value. An edition with typed faults
refuses explicit raw buffers.

Each fault checkpoint records the current lexical owned scope alongside
the existing protected operand height and saved fault slots. Reject
an explicit leave while any active region retains the scope. On fault
propagation, discard the unwound operand suffix, retire the managed
storage of discarded frames, and retire any scope opened after entry in
the handling frame. Revoke aliases and clear retired cells. A retained
scope keeps its current owner and aliases.

At exceptional joins require the same scope, owner local and operand
contract across incoming paths. A retained scope may consequently
require a stable owner binding across the protected body. The edition's
existing service ceiling and authored intent requirements apply. Host
time and map behavior follow profile 43.

## Acceptance

Compare the unchanged mixed edition with the pinned SDK. Exercise a
live allocation raised from the handler's frame and from an intervening
frame, with an outer allocation surviving rethrow. Verify exact alias
liveness, scope release and descriptor retirement. Guest execution
remains subject to
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
