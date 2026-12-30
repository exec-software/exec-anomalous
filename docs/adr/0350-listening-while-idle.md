# ADR 0350 — Listening while idle

- Status: Accepted; the idle loop reads what arrives, and more than one question may be outstanding
- Date: 2026-12-29
- Follows: [ADR 0349](0349-keeping-an-address.md)

## Context

`resolution_arrived` — which learns an address, releases any packet waiting for
it, and answers a question put to this host — was registered **only into the
table that `deliver_what_arrives` builds on its own stack**. That probe runs
once at boot and returns. **Nothing read a frame after it.**

So once this host settled into the shell it answered nothing. A question about
its address went unanswered, which is to say **the host was not reachable**: a
station that cannot say "I hold this address" cannot be sent anything. The
retry built in [ADR 0348](0348-asking-again.md) asked four times into a silence
nothing was listening to, and the acknowledgement to a renewal was never read.

## Decision

Attention takes **at most eight frames** off the wire each round and dispatches
them through a table of the same two handlers the boot probe registers. Read
under the device's borrow, dispatch outside it.

Bounded, and small, on purpose. The idle loop is what wakes the shell and runs
everything else periodic; a round that drained until the wire went quiet would
hand a busy segment the power to stop it. Eight is what the boot probe reads,
so a round can clear a burst without promising to clear all of one. An empty
read returns rather than polls: the next round is 250 ms away and the loop has
other work.

Reading comes **before** asking. An answer already on the wire makes the
question unnecessary and releases the packet waiting on it; asking first would
put a question out for an address the same round is about to learn.

### The single question slot had to go

It did not survive the loop reading answers. Releasing a packet on an answer
re-sends it, a re-send asks, and **that ask stole the slot from an unrelated
question**, which then went un-retried. The two demonstrations in the idle
probe could not both run, and the reason was neither of them.

`neighbours` now keeps **four** outstanding questions, matching the packets that
can wait — a question exists to free a waiting packet, so fewer questions than
packets would make a packet wait for a question nothing could hold. A full table
drops the question asked most often, because it is closest to being given up on
anyway, and ties break towards dropping one asked when no clock could be read,
since that one is never re-asked on a schedule.

`learn` now clears **only the question it answers**. Clearing all of them is
what the single slot amounted to, and it meant an answer about one address
cancelled the retry of every other.

This **reverses a limitation pinned as a test** in [ADR 0342](0342-a-first-word-to-a-stranger.md)
and left alone by [ADR 0348](0348-asking-again.md). It was pinned so that
changing it would be a decision rather than an accident, and this is the
decision.

## What happened

```
"frames_read":1,"frames_acted_on":1,"answers_heard":11,"sent_after_waiting":2,
"asked_again":6,"asked_times":4,"questions_outstanding":3,"given_up_on":1
```

The loop took a frame off the wire, a handler acted on it, and **the packet
held for that address went out instead of being given up on**. The retry still
runs — six re-asks now, across several questions — and the stranger's packet is
still given up on at the end of its span.

The probe holds two packets: one for `10.0.2.202`, which nobody answers and
which must stay unanswerable for the giving-up path, and one for `10.0.2.3`,
which the segment does answer. **The order they are held in is load-bearing**
and is commented where it is written.

## The controls

| control | result |
|---|---|
| the drain removed | `frames_read:0, answers_heard:10, sent_after_waiting:1` — the loop hears nothing, and the extra answer and extra send were both its doing |
| `learn` clearing every question (what one slot amounted to) | `asked_again:1, asked_times:0` — the retry collapses |

The second is the defect this record exists to fix, reproduced by varying the
producer rather than the consumer.

## What this does not do

The handlers act on ARP. A UDP datagram is read and counted and nothing is done
with it, so **the acknowledgement to a renewal sent from the loop is still not
read** — [ADR 0349](0349-keeping-an-address.md)'s renewal is confirmed only by
the boot probe that waits for it.

The receive path still polls. Nothing waits on the device's interrupt, and the
local APIC that gates MSI-X still does not exist.

`cargo test --package kernel --lib` passes 1146 (up 4, with five single-slot
tests replaced by nine) and `cargo test --package xtask` passes 844 (up 5). fmt
clean; three kernel builds and four clippy runs silent, each run as its own
command; **two fewer** warnings in the test build than the baseline and none
added. Pins verify, all six djinn suites pass, all three images build, virtio
probe ×3, plain ×6 and idle ×6 pass.
