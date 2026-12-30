# ADR 0346 — The loop that was already there

- Status: Accepted; the kernel does periodic work
- Date: 2026-12-29
- Follows: [ADR 0345](0345-a-reading-that-can-say-no.md)

## Context

Three things wanted something that runs again later: the DHCP lease nobody
renews, [ADR 0344](0344-giving-up-on-what-waited-too-long.md)'s sweep that only
happened when a table was full, and the neighbour question nobody retries. I
said twice that this kernel had no such thing.

**It does, and it always did.** `shell::run` → `run_session`
(`kernel/src/shell/mod.rs:79`) is a forever loop that calls
`wait_for_interrupt_if_idle`, which is `sti; hlt`, and is woken by every timer
tick. The plain boot path ends there. `halt_forever`, which does `cli; hlt` and
genuinely stops the machine, is the **failure** path, not the steady state.

### Why nobody had seen it

Every smoke image calls `arch::qemu_exit_success()` at `lib.rs:968`, which is
**before** `shell::run`. So no smoke run has ever reached the kernel's idle
loop, and anything put there would have been invisible to every check in the
repository — written, gated, built, and never once observed. That is the shape
of [ADR 0337](0337-the-capability-that-was-always-there.md), and the reason
this record adds a probe before it adds the work.

## Decision

A `network_idle_probe` feature: the one smoke image that does not stop at
`qemu_exit_success`, so boot runs on into `shell::run`. The loop it watches is
the loop the shipped image runs; only where the machine stops is different.

Periodic attention is one call at the top of that loop. **Not in the handler**:
[ADR 0339](0339-the-first-thing-we-did-not-ask-for.md) established that the
interrupt handler must never take a packet table's borrow flag, because the
outer loop of that deadlock is the interrupt controller and cannot be broken by
waiting. The idle loop has no such problem — it runs with interrupts on,
outside any handler.

The interval is **half** the span a packet is given to wait, so nothing waits
more than half an interval past its welcome; any longer and the interval, not
the budget, would decide when a packet goes. The loop wakes about a hundred
times a second and this has nothing to do that often, so a pass costs one clock
reading and usually declines.

`last_ran` starts at `u64::MAX`, not `0`, because **`0` is a real tick this
clock reads** — the first one after the timer is armed. The same mistake
[ADR 0345](0345-a-reading-that-can-say-no.md) is about, in miniature.

The counting is unconditional; only the reporting is gated. The shipped image
and the probe image run the same loop doing the same work.

## What happened

```
"passes":250,"rounds":5,"declined":245,"unreadable":0,"given_up_on":1,
"interval":50,"waiting_now":1,"held_for_the_loop":true
```

Two hundred and fifty passes through `shell::run_session`, five rounds of
attention, 245 declined, and **one packet given up on** — by the idle loop,
on a clock, in the kernel's actual steady state. The transcript carries
`bootstrap_shell.ready` ahead of it, which is the first time any check in this
repository has seen that line.

`waiting_now: 1` is the packet held before the timer was armed.
[ADR 0345](0345-a-reading-that-can-say-no.md)'s rule holds through this second
way into `expire` too: nothing is dropped for an age nobody read.

## A demonstration that nearly wasn't one

At three rounds the probe reported a loop running exactly on time that **gave
up on nothing**: `given_up_on: 0`. The interval is half the wait, so the third
round lands exactly *on* the boundary — and the boundary is `>`, not `>=`. It
would have passed every guard about rates and intervals while proving the
sweep did nothing at all.

Two things came of it. The probe now runs five rounds, clearing the boundary by
a whole interval. And a packet is held for the loop on purpose, because the
boot-time sweep takes the only one with a measurable age and the one left has
none by design — **a periodic sweep with nothing to sweep is not a
demonstration.**

## The controls

| control | result |
|---|---|
| the call removed from the shell's loop | **no attention record at all**; the run ends at the prompt and times out |
| the interval check removed | `rounds:250, declined:0` — attention on every single wake |

The first is the one that matters. It is the difference between work that is
*in* the idle loop and work that merely happens somewhere during boot, and
without it this record would be a claim rather than a measurement.

## What this does not do

The lease is still not renewed and the unanswered question is still not
retried. Both now have somewhere to live, which they did not before, and
neither is written.

`cargo test --package kernel --lib` passes 1115 and
`cargo test --package xtask` passes 822 (up 10). fmt clean, all four clippy
runs silent, no warnings in any of the three kernel builds and none added to the
test build, pins verify, all six djinn suites pass, all three images build,
virtio probe ×3, plain ×6 and the new idle smoke ×6 pass.
