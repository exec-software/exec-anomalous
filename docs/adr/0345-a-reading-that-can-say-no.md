# ADR 0345 — A reading that can say no

- Status: Accepted; corrects ADR 0343 and ADR 0344
- Date: 2026-12-29
- Corrects: [ADR 0343](0343-a-moment-in-which-to-read-a-clock.md), [ADR 0344](0344-giving-up-on-what-waited-too-long.md)

## Context

Looking for somewhere to run periodic work, I read the kernel's steady state
and found two things wrong with the two records before this one.

### The kernel already had this bridge

[ADR 0343](0343-a-moment-in-which-to-read-a-clock.md) wrote a
flags-read-`cli`-restore bracket. The kernel already had
`interrupts::with_external_interrupts_disabled`, documented as

> the safe bridge for consumers of the kernel's interrupt-owned `UnsafeCell`
> state

which is exactly what the clock is. It is re-exported at `arch` level and was
sitting four hundred lines from the clock read.

It is not merely the same thing already written. It is **stricter in the way
that matters**: it refuses unless the interrupt backend is prepared *and*
interrupts were already enabled. The bracket checked neither.

### Which made a packet expire against a time nobody read

`deliver_what_arrives()` runs at `lib.rs:357`. The timer is armed at
`lib.rs:681`. **Every packet the delivery run holds is held before there is a
clock** — and the bracket, asked for a reading there, returned `0`. Not a
reading of a clock standing at zero: a reading of **no clock at all**,
indistinguishable from the real thing.

[ADR 0344](0344-giving-up-on-what-waited-too-long.md) then swept that packet as
a hundred ticks old. Its controls could not catch it, because they tested
whether the clock was *consulted*, never whether the clock had been *readable
when the packet was held*. The run reported a working expiry and was dropping a
packet whose age had never been measured.

Measured, by substituting a zero for a refusal as the old bracket effectively
did:

| | `unknown_time_before` | `swept` | `waiting_after` |
|---|---|---|---|
| the old behaviour | 0 | **2** | 0 |
| with this record | 1 | 1 | 1 |

## Decision

`tick_now` returns `Option<u64>` and goes through the house bridge, keeping no
assembly of its own. **`None` is not zero**, and the type is what stops a
caller substituting one.

A slot's `since` is `Option<u64>`. A packet held with no clock has an
**unknown** age and is never given up on for it. It can still be taken or
replaced, so it is not immortal — it is only never dropped for a reason nobody
can measure. A full table with no reading refuses rather than guessing which
packet to drop.

Refusals and grants are **counted**, so the refusal path is known to be
reachable rather than merely written. This run refuses 2 and grants 54,272.

## What happened

```
"reading_available":true,"refused_before_arming":true,"refusals":2,"grants":54272
"held_with_a_time":true,"waiting_before":2,"unknown_time_before":1,
"swept_early":0,"waited_ticks":101,"swept":1,"waiting_after":1,"waits_for":100
```

The run now **discriminates**. One packet held before the timer was armed and
one held after, in the same table; one sweep, one clock. The measurable one is
given up on and the unmeasurable one is left exactly where it was.

[ADR 0344](0344-giving-up-on-what-waited-too-long.md)'s demonstration could not
show this, because every packet it had was unmeasurable. The expiry probe now
holds one itself through the ordinary `send_to`, after arming, so there is
something with a knowable age to give up on at all.

## A guard that needed a second guard

`swept > measurable` is the obvious check and it is **not sufficient**. If the
reader fabricates a time rather than refusing, `unknown_time_before` and
`swept` move together and the comparison passes — measured: the control sweeps
both packets without tripping it.

What does not move is the ordering. The delivery run holds packets before the
timer is armed, so **at least one waiting packet must have no knowable age**;
if none does, either that ordering changed, which is worth stopping for, or
something handed out a time it never read. That cross-check is what catches the
control, live, by name.

## What this does not change

[ADR 0343](0343-a-moment-in-which-to-read-a-clock.md)'s findings stand: the
clock is real, runs at about 100 Hz, starts when interrupts are armed, and its
contract requires interrupts off. Only the bracket was wrong, and the
measurements of the clock itself were right.

`cargo test --package kernel --lib` passes 1115 and
`cargo test --package xtask` passes 812. fmt clean, all three clippy runs
silent, no warnings in either kernel build and none added to the test build,
pins verify, all six djinn suites pass, all three images build, probe live ×3
and plain live ×8 pass.
