# ADR 0344 — Giving up on what waited too long

- Status: Accepted; a held packet now expires
- Date: 2026-12-29
- Follows: [ADR 0343](0343-a-moment-in-which-to-read-a-clock.md)

## Context

[ADR 0342](0342-a-first-word-to-a-stranger.md) holds a packet until the answer
naming its destination arrives, and named what it could not do:

> **Nothing expires.** A held packet waits until its answer arrives or its slot
> is taken, and an address that never answers holds its slot forever.

[ADR 0343](0343-a-moment-in-which-to-read-a-clock.md) built the clock that
needed. This is the first use of it, and the reason it was built.

## Decision

A slot records the tick it was held at. **Held, not computed**: a slot cannot
age itself, and nothing in the table reads a clock. Every caller passes the
time in, so the table can be tested against a clock that does exactly what a
test says — all twenty-two of its host tests name their own times.

`waits_for` is 100 ticks, about a second. Long enough for an answer from
anything on the same segment, short enough that one silent host does not hold a
slot through a whole boot. It is in ticks and not in seconds because **a tick
is what this kernel can count**.

### Where the sweep happens

A full table expires before refusing, then tries once more. **This is the only
sweep there is.** Nothing runs in the background, so a slot is reclaimed when
the pressure for it appears and not a moment before; a table that is never full
is never swept. That is the right trade while there is nothing to run a sweep
from, and it is a limitation rather than a design: when something does run
periodically, it should sweep.

A slot freed this way reports `waiting_after_expiry`, separately from an
ordinary hold, because somebody else's packet was dropped to make room — even
if it was already lost.

### Two things written down deliberately

Age **saturates**. A `now` earlier than a slot's own tick reads as no age at
all rather than an enormous one, so a clock that reads oddly empties nothing
instead of everything.

A replaced packet waits **from when it replaced**. Otherwise a destination
being written to repeatedly would be given up on at the age of its first
packet, however fresh the latest is.

The boundary is `>` and not `>=`, and there is a test saying so: at ten
milliseconds a tick, the two differ by a whole tick.

## What happened

```
"waiting_before":1,"longest_wait_before":1,"swept_early":0,"waited_ticks":101,
"reads":8589500,"swept":1,"waiting_after":0,"waits_for":100
```

One packet was left waiting by the stranger run. A sweep taken while it was one
tick old gave up on nothing; after 101 ticks had passed — about a second, 8.59
million reads, which agrees with the 99 ticks a second
[ADR 0343](0343-a-moment-in-which-to-read-a-clock.md) measured — a second sweep
gave up on it.

**`swept_early` is a control carried inside the record.** The run does not
merely pass; it shows the same sweep declining to act and then acting, with
nothing changed but the clock.

## The controls

| control | result |
|---|---|
| the clock taken out of the comparison | `swept_early:1` — the packet is dropped at **one tick old** against a budget of 100 |
| the clock frozen at the sweep | `swept:0`, `waiting_after:1` — **101 ticks passed in the world and nothing was freed** |

The second is the decisive one. The sweep is driven by the clock reading, not
by having been called a second time — freeze what it reads and the packet keeps
its slot for the whole of boot, which is exactly the behaviour
[ADR 0342](0342-a-first-word-to-a-stranger.md) described.

The first says what `swept_early:0` is worth: without a clock in the
comparison this is a **drop wearing an expiry's name**, and it looks like
working code.

## What this does not do

The DHCP lease is still never renewed. That is the other thing owed a clock,
and it needs more than a timestamp: it needs something that runs again later,
which this kernel still does not have.

Nothing retries an unanswered neighbour question either. A packet is now given
up on rather than held forever, which is better than it was and is not the same
as asking twice.

`cargo test --package kernel --lib` passes 1110 (up 9) and
`cargo test --package xtask` passes 808 (up 7). fmt clean, all three clippy
runs silent, no warnings in either kernel build and none added to the test
build, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×8 pass.
