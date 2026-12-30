# ADR 0348 — Asking again

- Status: Accepted; an unanswered question is asked again
- Date: 2026-12-29
- Follows: [ADR 0347](0347-asking-who-holds-an-address.md)

## Context

[ADR 0347](0347-asking-who-holds-an-address.md) gave this host a way to ask who
holds an address. One question went out per packet, and if nothing answered it,
the packet waited out its welcome in silence and
[ADR 0344](0344-giving-up-on-what-waited-too-long.md) gave up on it. A lost
question cost a packet its whole life.

## Decision

The table keeps **when** a question was asked and **how many times**. Asking
about the same address again keeps the count; asking about somewhere else
starts it over; being answered clears all of it.

`asked_at` is an `Option`. A question asked when no clock could be read has no
measurable age and is **never re-asked on a schedule** — there is no schedule to
put it on. It is still outstanding and an answer to it is still believed. The
same rule as [ADR 0345](0345-a-reading-that-can-say-no.md)'s held packet.

The idle loop asks again, **before** sweeping. Order matters: a question
re-asked now may be answered before the next round, and the packet waiting on
it sent rather than dropped. Sweeping first would throw away packets the same
round could still have saved.

### Two numbers that have to agree

`ask_again_after` is 25 ticks and `asks_at_most` is 4, and
`25 × 4 = 100 = waits_for`. A question is asked four times across exactly the
span its packet waits, so nothing is given up on before its question has had
every chance. There is a test asserting that identity, because the retry is
decoration if the two drift apart.

**The attention interval had to change to make this real.** It was half the
span. Attention can only act when it runs, so the interval is a ceiling on how
often anything can be retried: a quarter-span retry under a half-span interval
is a fiction. The interval is now a quarter. There is a guard refusing a retry
rate finer than the interval, for exactly that reason.

## What happened

```
"passes":150,"rounds":6,"declined":144,"given_up_on":1,"interval":25,
"waiting_now":1,"asked_again":3,"asked_times":4,"ask_again_after":25,
"asks_at_most":4
```

The question was asked three more times by the idle loop — four in all,
stopping exactly at the cap — across the span its packet waited, and only then
was the packet given up on. `waiting_now: 1` is still the packet held before
the timer was armed, untouched.

## The controls

| control | result |
|---|---|
| the retry removed | `asked_again:0, asked_times:1` — asked once, exactly the old behaviour |
| the cap removed | `asked_again:5, asked_times:6` against a cap of 4 |

The first reproduces the behaviour this record exists to end. The second shows
the cap is what stops this host asking about an address nobody holds, rather
than the run simply ending first.

## The boundary, a second time

The probe's watch length sat **exactly on** the expiry boundary again. At an
interval of half the span, round three landed on it; when the interval became a
quarter, round five landed on it. Both times the loop ran perfectly on time and
swept nothing, and both times every guard about rates and intervals passed.

So the number is no longer chosen. It is computed from the two constants that
decide it — the span and the interval — plus one round to clear the boundary
and one for margin. A later change to either cannot put it back on the edge.

## What this does not do

One question is outstanding at a time, so one address is resolved at a time.
That limit is [ADR 0342](0342-a-first-word-to-a-stranger.md)'s and is not
widened here.

The DHCP lease is still not renewed. It is now the only thing left on the list
that the clock and the idle loop were built for.

`cargo test --package kernel --lib` passes 1128 (up 8) and
`cargo test --package xtask` passes 831 (up 4). fmt clean, all four clippy runs
silent, no warnings in any of the three kernel builds and none added to the test
build, pins verify, all six djinn suites pass, all three images build, virtio
probe ×3, plain ×6 and idle ×6 pass.
