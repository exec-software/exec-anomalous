# ADR 0334 — An address of its own

- Status: Accepted; the address is granted, not assumed
- Date: 2026-12-29
- Follows: [ADR 0333](0333-send-to-an-address-not-a-wire.md)

## Context

Every protocol address in this work was the constant `10.0.2.15`. Nobody
granted it. It was written into the source because it is what this backend
hands out first and therefore what the segment answered to — which works
exactly as long as nothing else wants it and the segment never changes its
mind.

A host that assumes an address is one that will collide with the address it
was actually given. The machinery to ask already existed — `dynamic_address`,
`internet_udp`, `internet_header`, `internet_checksum`, all written and
host-tested for the probe build. **None of it was in the plain kernel.**

## Decision

Un-gate those four modules and have the plain kernel ask.

Four messages: a broadcast asking for anything, an offer, a request naming the
offer being accepted, and an acknowledgement. The third matters for
correctness — **an offer is not a grant**, and a host that starts using an
offered address has taken one that was never given it.

`own_address` keeps the result. It keeps the address and the server that
granted it, and **not the lease**: a lease has a duration, and this layer has
no clock to measure one against ([ADR 0332](0332-only-what-was-asked-for.md)
has the measurement). An address held with no notion of when it expires is an
address held too long, and saying so beats storing a number nothing counts
down.

When nothing has been granted, a packet goes out from all zeroes — what a host
with no address honestly is. Deliberately **not** a fallback to the constant
this work removes: a fallback would bring the assumed address back the moment
anything went wrong, which is the case where it does the most harm.

`broadcast_datagram` is the one send in this kernel that does not go through
[`send_to_neighbour`](0333-send-to-an-address-not-a-wire.md), and cannot —
there is nothing to look up when a host has no address and neither does the
server it is looking for.

## Evidence

```
"held_before":false,"discovered":true,"offered":"10.0.2.15","claimed":true,
"granted":"10.0.2.15","granted_by":"10.0.2.2","held_after":true,"polls":2
```

Nothing held before asking, an address offered, that same address requested by
name, acknowledged by 10.0.2.2, and held afterwards — both replies on the first
read of the queue.

**The granted address is the same `10.0.2.15` the constant named.** That is the
honest observation and the reason this went unnoticed: the assumption happened
to be right. It is now right because the segment said so.

The grant is load-bearing, not decorative: the ARP burst and the addressed send
both take their sender address from `own_address`, so dropping the grant sends
them from all zeroes.

Two controls:

- **The grant is never kept** → `held_after:false`. Worth noting what did
  *not* change: `learned` and `answered` stayed true, because this backend
  answers an ARP request whatever address it claims to come from. The fourth
  property this segment makes unmeasurable.
- **Claim an address that was never offered** → `claim_refusal:"refused"`,
  `granted:"0.0.0.0"`. The server's refusal is read and nothing is kept.

Seven transcript guards, each tested by mutation, including a grant for an
address other than the one offered and a grant with no grantor — a renewal has
to go back to the server that granted it.

## Two mistakes worth recording

**A panic in a send path, from a length.** `internet_header::write` returns the
length of the **header**, not of the packet — the same convention `ethernet`
uses. Read as the whole, the subtraction underflowed and the kernel panicked
on a slice index of 18446744073709551382. The fix is the checked copy that
[ADR 0333](0333-send-to-an-address-not-a-wire.md)'s `frame_to` already
documents as the reason not to index: *"a panic in a send path is a frame
length deciding whether this kernel keeps running."* That comment was written
one brick earlier, by this same hand, and then not applied here.

**A budget waited out rather than reached.** The first poll budget was
`1 << 22`, twice over, and the run died with no transcript at all: not because
the budget refused anything but because waiting it out took longer than the
fifteen seconds QEMU is given. A budget can fail a run by being too large, and
it looks like a hang rather than a refusal. Now `1 << 17`, which is some seven
times the slowest answer this backend has given.

**And an edit that silently did nothing**, for the second time in this series:
`cargo fmt` had reflowed the call before the replacement ran, so the pattern
missed and the same panic reappeared from an unchanged file. Every edit in this
brick now asserts the file changed.

`cargo test --package kernel --lib` passes 1032 and `cargo test --package
xtask` passes 750 (up 7). fmt clean, all three clippy runs silent, pins verify,
all six djinn suites pass, all three images build, probe live ×3 and plain live
×6 pass.
