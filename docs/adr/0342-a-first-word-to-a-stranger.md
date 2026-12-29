# ADR 0342 — A first word to a stranger

- Status: Accepted; a packet waits for an address instead of being dropped
- Date: 2026-12-29
- Follows: [ADR 0341](0341-being-pinged.md)

## Context

[ADR 0341](0341-being-pinged.md) named this gap while answering a ping: a
packet addressed to a host whose hardware address is unknown was **built and
then dropped**. `send_to` asked who holds the address and returned
`address_unknown`, and by the time the answer arrived there was nothing left to
send.

The consequence is larger than one lost packet. **This kernel could only ever
talk to a host it had already heard from.** Every first word to a stranger was
lost, and the stack worked only because everything it spoke to had spoken
first.

## Decision

Hold the packet, send it when the answer comes.

**What is held is the payload, not a half-built frame.** The destination
hardware address is precisely what is missing, so a frame cannot be finished;
holding one with a placeholder and patching it later would mean two places that
know how a frame is laid out.

**One packet per destination.** A second packet to an address already waiting
replaces the first and says so (`held::replaced`). Holding a queue per
destination would turn one unanswered question into an unbounded hold — but
replacing is still losing a packet, and a caller that could not see it happen
would read the loss as the network dropping something.

**A full table refuses rather than evicting a stranger.** Dropping somebody
else's packet to make room turns one unanswered question into another host's
lost packet.

**A packet is taken once.** `take_for` copies the payload out and frees the
slot, so a caller that took one and failed to send it has lost it — the honest
outcome, against the alternative of sending it twice when a second answer
arrives. And a buffer too small to copy into leaves the packet waiting rather
than taking it out into nowhere.

`None` marks a free slot, not a zero address: `0.0.0.0` is a value a caller can
pass, and treating it as emptiness would lose the packet.

### Why there is no third lock to order

`send_to` takes the neighbour table, releases it, then borrows the device. A
third lock held across that sequence would be a second ordering to get right —
and [ADR 0339](0339-the-first-thing-we-did-not-ask-for.md) showed what a bad
ordering costs here. Because `take_for` copies out and frees, **every caller
releases this table before it sends**.

## What happened

```
"held_for_a_stranger":true,"waiting_now":2,"answer_put_to_us":true,
"waited_for_an_address":1,"sent_after_waiting":1,"unsent_after_waiting":0
```

Held, answered, taken back out, sent.

`waiting_now` is 2 because [ADR 0333](0333-send-to-an-address-not-a-wire.md)'s
own refusal now holds a packet too — the same path, exercised earlier in the
same run.

### Holding and releasing are separate halves

The first measurement had the hold working and **`waited_for_an_address` at
0**: nothing on this segment answers for an address nobody holds, so no held
packet was ever taken out, and the release path would have shipped reading as
though it worked. An answer naming the stranger is built and handed to the
same dispatcher, as 0340's question and 0341's ping are.

## The control

| control | result |
|---|---|
| refuse as before, holding nothing | `held_for_a_stranger:false, waiting_now:0, waited_for_an_address:0, sent_after_waiting:0` |

The answer still arrives (`answer_put_to_us:true`) and there is nothing to
send. That is precisely the behaviour this replaces.

## A guard that fired, correctly

Teaching the kernel the stranger's address broke `verify_recall`, which
asserted exactly one host is ever known: *"more than one means something was
believed that was never asked about."* Delivery runs before recall, so the
stranger was a second known host.

The guard was **made exact rather than loosened** — two, named, with the reason
for each. `learn` refuses an answer about an address nothing asked after, so
the table can only hold hosts this kernel asked about, and a count above two
would mean that refusal stopped working. That is the fault the guard was
written for, and it still catches it.

## What this does not do

**Nothing expires.** A held packet waits until its answer arrives or its slot is
taken, and an address that never answers holds its slot forever. A timeout
needs a clock, and at this point in boot the monotonic clock reads zero. A full
table refuses, which is at least a refusal somebody can see. This is the second
place a clock is now owed, after the DHCP lease that is never renewed.

Nothing retries the question either: the question is asked once, when the
packet is held.

`cargo test --package kernel --lib` passes 1100 (up 13) and
`cargo test --package xtask` passes 794 (up 5). fmt clean, all three clippy
runs silent, no warnings in either kernel build and none added to the test
build, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×8 pass.
