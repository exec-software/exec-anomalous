# ADR 0349 — Keeping an address

- Status: Accepted; the lease is read, timed and renewed
- Date: 2026-12-29
- Follows: [ADR 0348](0348-asking-again.md)

## Context

This host took an address from a DHCP server and held it as though it were its
own for ever. **The lease option was never read.** The server believes
otherwise: when the lease runs out it is free to give the address to somebody
else, and this host would go on using one that belongs to another machine.

This was the last item owed to the clock [ADR 0343](0343-a-moment-in-which-to-read-a-clock.md)
found and the loop [ADR 0346](0346-the-loop-that-was-already-there.md) found.

## Decision

Option 51 is read from the offer and the acknowledgement, and kept. It is an
`Option`: **a server that names no lease has not granted one of no length**, it
has left the question open, and nothing can be scheduled against that.

`the_lease` converts seconds to ticks in one place, saturating, and puts the
moment at **half the lease** — what every DHCP client does, leaving the whole
second half to keep trying in. `due` is false when no lease was named and when
no clock could be read when the lease was taken, so **a lease nobody can time
is never renewed on a schedule**. The same rule as
[ADR 0345](0345-a-reading-that-can-say-no.md)'s held packet and
[ADR 0348](0348-asking-again.md)'s question, for the same reason.

The idle loop checks it each round and sends a renewal without waiting for the
answer: waiting there would stop the loop everything else depends on for as
long as the server stayed quiet, and the lease being due is enough to ask again
next round.

### A renewal is not a claim

Four differences, and they are the whole point:

- the client address field carries the address, where a claim leaves it zero;
- no requested-address option — that means "give me this one", and a renewal is
  about the one already held;
- no server-identifier option — that declines every other server's offer, and a
  renewal is not choosing between offers;
- not broadcast, and sent from this host's own address, which it may now do.

`broadcast_datagram` became a special case of `datagram_to` with the hardware
destination as a parameter, since a renewal and a first datagram differ in that
field and nothing else.

## What happened

```
"lease_seconds":86400,"lease_named":true,"granted_by":"10.0.2.2"
"asked":true,"to_a_known_server":true,"acknowledged":true,
"granted_again_for":86400,"polls":1268,"renewals":1
```

**The segment grants a day.** The renewal went out to the server this host
already knew, and the server acknowledged it and granted another day.

`moment_is_known` is **false** at that point, and that is the honest answer: the
address is taken before the timer is armed, so there is no reading to time the
lease from. In the idle report it is `true` — the acknowledged renewal
re-recorded the lease at a tick that *could* be read. **A renewal is what makes
the moment knowable in the first place.**

## The controls

### The one that undermines the claim

Zeroing the client address field — the single field that makes the message a
renewal rather than a claim — and the server **acknowledged it just the same**.

So the live acknowledgement is evidence that the request *went out and was
accepted*, and it is **not** evidence that the request was shaped like a
renewal. This server answers either shape. The shape is held only by the host
tests in `dynamic_address`, and **nothing a run in this repository can see
would notice if it broke**. The verifier says so where it checks.

That is worth stating plainly rather than letting a green run imply more than
it earned.

### The one that reaches the unreachable

The lease is 86,400 seconds, so the moment is **4,276,800 ticks** away and a
smoke run lives for about 150. **No run here can reach a scheduled renewal.**
Clamping the granted lease to two seconds puts the moment inside the run:

| control | `renewals_sent` |
|---|---|
| the lease as granted (86,400 s) | 0 |
| the lease clamped to 2 s | **2** |

The idle loop does renew from the schedule when the schedule is reachable. That
is the only way to see that path, and it varies the *producer* of the lease
rather than the consumer of it.

## What this does not do

A renewal that is never answered is not escalated: a real client rebroadcasts
as a rebinding client at seven eighths of the lease, and gives the address up
at the end. This host asks again each round and nothing more.

Nothing reads the acknowledgement to a loop-sent renewal — there is still no
dispatcher for arrivals, which is the next real gap, and the receive path that
*waits* on the interrupt behind it.

`cargo test --package kernel --lib` passes 1142 (up 14) and
`cargo test --package xtask` passes 839 (up 8). fmt clean; all four clippy runs
and all three kernel builds silent **under explicit invocation** — the shell
loop used for these in earlier records does not word-split, so feature-gated
runs it reported were argument errors counted as findings, and every gated check
here was re-run one command at a time. Pins verify, all six djinn suites pass,
all three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
