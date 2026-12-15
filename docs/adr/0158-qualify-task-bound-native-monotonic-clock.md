# ADR 0158 — Qualify a task-bound native monotonic clock read

- Status — Accepted for the bounded native program delivery profile
- Date — 2026-12-14
- Builds on — ADRs 0094, 0100, 0101 and 0157

## Context

The bounded host NIL executor can bind a clock provider to Antimatter's
monotonic read. Native program startup already describes a clock grant.
The kernel owns a coarse monotonic timebase advanced by PIT interrupts.
The supervised program gate needs an explicit request to connect those pieces.

## Decision

Add operation 3 to the experimental `int 0xf4` native program delivery
profile. Use the existing ANPG startup encoding. The supervisor binds the
selected `clock_read` grant to the retained live task before publishing
it. The gate authenticates the current task, saved frame and execution owner
before consulting the binding. Writing the startup descriptor cannot change
this retained authority.

| Register | Request | Reply |
| --- | --- | --- |
| RAX | Operation 3 | Program status |
| RCX | Next sequence, starting at one | Committed sequence, or zero on rejection |
| RDX | Reserved, zero | Boot-relative milliseconds, or zero on rejection |
| RDI, RSI, R8 | Reserved, zero | Preserved |

The clock is a scalar read. It takes no address, length or handle and
uses no allocation or user-memory copy. The supervisor rejects malformed
requests, gaps, replays and sequence exhaustion before reading the clock.
Only successful replies consume a sequence. The existing native status
vocabulary reports denied, closed, invalid and unavailable readings.

Read the boot timebase within the authenticated BSP dispatch interval
with interrupts disabled. Convert ticks to whole milliseconds using the
configured PIT divisor and input frequency. Reject an unavailable sample,
wrong timebase, overflow, saturation or backwards reading before committing
a reply. Equal readings are valid. Revoke the binding before completing the
task. This operation is selected by the native program delivery profile.
Source delivery and manifest admission retain their qualified contracts.

## Acceptance

In the granted run, check two sequenced readings, seven malformed or
out-of-order requests and the full saved frame before publishing each reply.
In the ungranted run, check three denials, including a request after forging
the writable startup grant. Require restored resources after both exits.
Verify the assumed timebase and conversion with host tests, and validate
the exact native program image at 96 and 320 MiB with the TCG and KVM
transcript oracles.

Binding this service to NIL execution follows the
[native interpreter gate](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
