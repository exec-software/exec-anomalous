# ADR 0343 — A moment in which to read a clock

- Status: Accepted; the network stack can read the clock
- Date: 2026-12-29
- Follows: [ADR 0342](0342-a-first-word-to-a-stranger.md)

## Context

Two things are now owed a clock, and neither can be built without one: the
DHCP lease that is never renewed, and [ADR 0342](0342-a-first-word-to-a-stranger.md)'s
held packet that never expires.

## What was already there, and what I had said

I have written twice that this kernel has no usable clock at this point.
**That was half right and worth correcting precisely.**

There is a real coarse monotonic clock. The timer interrupt advances it at
`interrupts.rs:1329` through `time::advance_from_interrupt`, and a dozen places
read it. What is true is narrower: it reads zero during network bring-up at
`lib.rs:234`, because it does not start until interrupts are armed at
`lib.rs:681`. Measured — the first tick this run observes is **0**.

The real obstacle is different, and is not about when:

> `now_if_disabled` — *"This may be called only with maskable interrupts
> disabled on the boot CPU."*

**Every reader of this clock until now ran inside an interrupt gate**, where
that contract is already met. The network stack is the first caller that does
not: it now runs after `enable_external_interrupts`, with interrupts on.

Calling it anyway is not a stale read, which the contract allows. The clock is
a multi-word value behind an `UnsafeCell` with no synchronisation of its own —
that is what the unsafe accessors are saying. A reader preempted by the timer
mid-read takes one word from before the tick and one from after, and the value
that comes back **is a time that never existed**.

## Decision

A moment in which the timer cannot run: read the flags, mask, read the clock,
and **restore** — not enable.

Restoring rather than enabling is the point. A caller already running with
interrupts disabled, inside a handler, must not come out with them on;
enabling unconditionally would be a one-line way to make an interrupt handler
re-entrant.

`tick()` on `monotonic_instant` was gated to the features that had a test
reader. It is ungated: a lease that must be renewed and a packet that must
expire cannot be written against a value they cannot see.

### What it does not make safe

It closes a window; it is not a lock. The work must be short and **must not
fault** — an exception inside it reaches a handler that may itself read the
clock, and nothing here excludes that. Nothing that can block, wait or borrow
belongs inside it.

## What happened

```
"interrupts_were_on":true,"before":0,"after":1,"advanced":true,"reads":71100,
"enabled_inside":false,"enabled_after":true,"ticks_a_second":99
```

A clock runs and the network stack can read it. `enabled_inside` and
`enabled_after` are **asked from inside the moment and after it**: the assembly
either masks interrupts or it does not, and reading the flag is the only way to
tell from here.

`ticks_a_second` is 99 by integer division of the divisor this kernel already
programmed (1193182 / 11932 ≈ 100). **A tick is about 10 ms and nothing can be
timed finer** — enough for a lease measured in hours and for a held packet
measured in seconds, which is all that is owed.

## The controls

| control | result |
|---|---|
| the mask removed | `enabled_inside:true` — **and the tick still advanced** |
| the restore removed | `enabled_after:false`, `advanced:false`, `reads` at the full 4,194,304 budget |

The first says something the guard depends on: **an advancing tick is no
evidence that the read was sound.** Remove the mask and the clock still ticks;
only the flag read from inside the moment shows the difference.

The second was stronger than expected. Without the restore the clock **stops
dead** — the first read masks the timer and nothing puts it back, so no tick
ever arrives again. Restoring is not hygiene; it is what keeps the clock
running.

## A fixture collision worth recording

Adding this record broke an unrelated guard. A test rewrote `"after":1` to
provoke a signal failure, and the new clock record carries an `after` too, so
the replacement hit both and failed the wrong guard. It is now qualified by its
neighbour. **Two records sharing a field name is exactly how a fixture edit
lands somewhere it was not aimed.**

## What this does not do

Nothing is timed yet. The lease is still never renewed and the held packet
still never expires — this is the instrument they need, measured and
controlled, and not the use of it.

`cargo test --package kernel --lib` passes 1101 (up 1) and
`cargo test --package xtask` passes 801 (up 7). fmt clean, all three clippy
runs silent, no warnings in either kernel build and none added to the test
build, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×8 pass.
