# ADR 0351 — The gate an arrival passes

- Status: Accepted; one place accepts or refuses an arrival, and the seat a firewall will take
- Date: 2026-12-29
- Follows: [ADR 0350](0350-listening-while-idle.md)

## Context

[ADR 0350](0350-listening-while-idle.md) left a UDP arrival read, counted and
dropped, so the acknowledgement to a renewal sent from the idle loop was never
read. And a firewall was asked for.

Those turn out to be one piece of work. A firewall needs **one place** where an
arrival is accepted or refused; adding UDP delivery without one would mean
retrofitting that place under it later.

Before this, every consumer decided for itself. `answer_echo` checked that the
packet was addressed to this host, the resolution handler checked nothing of
the sort because ARP has no such field, and nothing looked at a datagram at
all. There was no single answer to "is this for us, and do we want it", and **no
count of what was turned away** — so a packet this host ignored and a packet it
never received looked exactly alike.

## Decision

`arrival_gate::judge` is that place. Every internet arrival passes it before
any consumer. It returns what the packet is allowed to be, or a named reason it
is not, and counts both.

**The default is refuse.** A packet is accepted because something here handles
it, not because nothing objected. The difference matters the first time a
protocol is added and its arrivals are quietly accepted before anything reads
them.

The destination check `answer_echo` made for itself is now made once for
everything. The protocol must be one with a consumer. A datagram's port must be
one this host answers — which is the DHCP client port and nothing else, because
there is no socket surface and no other port anything could deliver to.

A datagram the gate allows on that port is read as an address reply, and the
lease re-recorded from it. **That is 0350's gap closed**: the loop now hears the
answer to a renewal it sent.

## What a run found, that reasoning had not

The first live run of the gate turned exactly one packet away as addressed
elsewhere, and it was **the acknowledgement to a renewal**.

The address server broadcasts: a client just granted an address may not be
reachable at it yet, so the reply goes to everybody. **A destination check that
knows nothing of broadcast throws away the very message that makes an address
real.** The gate now accepts `255.255.255.255` as well as this host's own
address — and broadcast widens *who* a packet may be addressed to and nothing
else, with tests pinning that a broadcast on an unhandled port or protocol is
still refused.

Fixing that exposed a second one directly beneath it: the datagram passed the
gate and the lease still was not re-recorded, because the checksum was summed
over a pseudo-header built from **this host's address** rather than the address
the sender actually sent to. A broadcast reply fails that sum every time. The
reader now uses `head.to`.

Neither was reasoned out. Both were a counter reading a number I did not expect.

## What happened

```
"gate_accepted":2,"gate_turned_away":0,"datagrams":1,"leases_reread":1
```

## The controls

| control | result |
|---|---|
| the DHCP port taken off the answered list | `turned_away_port:1, datagrams:0, leases_reread:0` |
| broadcast refused again (the bug above) | `turned_away_elsewhere:1, datagrams:0, leases_reread:0` |
| **a gate that always says yes** | **identical to the real run in every field** |

The first two exercise the refusal paths live, which host tests alone could not.

## The third control is the finding, and it is about the firewall

A gate that accepts everything produces a run indistinguishable from this one,
field for field. On this restricted segment **nothing refusable ever arrives**:
the only refusal ever seen live was the broadcast bug, and the fix removed it.
A deliberate invitation — a query sent from a port nothing here answers, so any
reply would be refused — produced no reply at all, because `restrict=on` blocks
the forwarding that would have answered it. That attempt was removed rather
than left in to send pointless traffic.

So the honest position is:

- The gate is **placed** and **acts**, proved by the two controls that made it
  act.
- The gate is **not a firewall**. A firewall is a policy: rules someone sets,
  in an order, with a default. This has a fixed verdict and a one-entry port
  list, and a test pins that, so calling it a firewall becomes a decision
  rather than a drift.
- **The next thing a firewall needs is not more rules. It is a way to make an
  arrival happen.** Rules written against a segment that never presents a
  packet worth refusing would be tested only by their own unit tests, and the
  control above shows exactly what that is worth: nothing a run can see.

That is the shape of the next record, and it is a tool, not a feature.

## What this does not do

TCP has no consumer, so the gate refuses it by protocol — correctly, and that
is not the same as supporting it.

The gate sees internet arrivals. ARP does not pass it, because ARP has no
destination address to check and its handler is its own filter.

`cargo test --package kernel --lib` passes 1160 (up 14) and
`cargo test --package xtask` passes 848 (up 4). fmt clean; three kernel builds
and four clippy runs silent, each run as its own command; **one fewer** warning
in the test build than the baseline and none added. Pins verify, all six djinn
suites pass, all three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
