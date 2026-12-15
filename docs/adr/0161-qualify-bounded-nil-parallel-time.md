# ADR 0161 — Qualify bounded NIL maps and time services

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0157 and 0160

## Context

The unchanged parallel-time Matrix editions use ordered integer maps, an
empty map, epoch millisecond reads and a positive sleep. The pinned SDK
prints the same six lines for both editions. The compiler emits the time
operations directly and retains two intrinsic declarations in the edition.

## Decision

Select host profile 43 explicitly through `parallel_time` in textual NIL
and binary v5. Validate each map worker as an exact unary `i64` function
returning `i64`. Check its complete direct call graph for scalar-only
instructions, including dead rows. Run workers serially in input order
under the existing instruction, frame and array budgets. Publish a
result only after the whole map succeeds. Empty inputs produce an empty
array without dispatching a worker.

Treat the two exact compiler time declarations as inert metadata. Check
their annotation, signature and complete body. Refuse references to the
declarations across the entire edition. They count toward binary v5's
serialized function and row limits, and textual validation handles them
outside the executable plan. Executable time instructions derive
wall-clock read and sleep grants independently even in dead code.
Existing intent checks and the caller's ceiling still apply.

An explicit provider receives the edition digest and a shared one-based
request sequence for each effect. Wall-clock reads return signed epoch
milliseconds that can move backward. Positive sleep requests consume
up to 1,000 ms cumulatively per execution. Nonpositive durations are
granted no-ops. Missing or refusing providers stop execution with a
service error. The executor issues each request once. Profile 40 retains
its own monotonic clock and grant.

## Acceptance

Run the two unchanged editions against the pinned SDK. Compare authored
text and binary v5 in both admission paths. Check worker purity,
interruption, exact request order, backward epoch samples, denied grants
and sleep limits. Guest interpreter qualification remains subject to
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
