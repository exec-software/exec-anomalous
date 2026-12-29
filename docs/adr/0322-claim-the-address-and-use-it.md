# ADR 0322 — Claim the address, and use it

- Status: Accepted; the address is granted by a server and is the one the
  kernel sends from
- Date: 2026-12-29
- Follows: [ADR 0321](0321-ask-the-segment-for-an-address.md)

## Context

ADR 0321 obtained an offer and then did nothing with it. Three things were
left undone and named there: the offer was never claimed, the offered address
was never used, and `internet_echo` carried its own copy of the IPv4 header
handling that `internet_header` provides. This record closes all three,
because the first two together are what make the previous one more than
decorative.

The objection is the same one that had the gateway's hardware address learned
by asking rather than written down as a constant. An address obtained and then
ignored is a constant with extra steps.

## Decision

**An offer is a reservation, not a grant.** Until a client asks for what it
was offered and is acknowledged, a server is free to give that address to
somebody else. So the exchange is completed: a request naming the address, and
an acknowledgement granting it.

**The request still comes from no address.** The claim is not settled until the
acknowledgement arrives, so the client may not use the address to send the very
message that claims it. The address being asked for goes in an option; the
client address field stays zero; the reply is still asked for as a broadcast.

**The request names which server's offer it accepts,** from the option in the
offer that names one. The address in the IPv4 header is not it — a relay may
have forwarded the offer — and naming it is what tells any other server that
offered that its own was declined.

**An acknowledgement granting a different address than was claimed is
refused.** A server may do this. A client that assumed otherwise would
configure an address it was never granted, which looks exactly like success
and is a duplicate address on the segment.

**A refusal is told apart from silence.** A server that refuses a claim has
given a real answer, and a different one from a server that did not reply:
asking again for the same address will not help.

**The echo is sent from the granted address, and refuses to send without
one.** This is the part that makes the exchange load-bearing. If the grant
fails, the echo stops with `no_granted_address` rather than falling back to a
constant that would make a broken address exchange look like a working one.

**The header is written and read in one place.** `internet_echo` now calls
`internet_header`, so the twenty bytes exist once rather than in two copies
that could drift apart.

## Consequences

This kernel is a client that joins a segment: it asks, claims, is granted, and
sends from what it was granted. The lease is not renewed and not released, so
it holds the address until something else reclaims it, which is correct for a
kernel that does not yet outlive its lease.

The echo now depends on the address exchange. That is deliberate — it is what
makes the exchange testable — but it means a failure in the address path
presents as a failure to ping, which the records distinguish by naming
`no_granted_address` rather than any echo-side reason.

## Evidence

Live, and stable over three runs: offered `10.0.2.15` by a server that named
itself `10.0.2.2`, claimed, granted, and `echo_from_granted` true with the echo
answered. The gateway replied to a packet whose source address a server had
handed out, which is the only thing that establishes the address is usable
rather than merely received.

**A control, because a passing result has to be able to fail.** Claiming
`10.0.2.99` — an address that was never offered — produced
`address_acknowledged: false` and then `no_granted_address` from the echo. The
dependency chain propagates a broken claim instead of absorbing it.

The refactor of `internet_echo` onto `internet_header` left all seven of its
tests passing unchanged, which is what makes it a deduplication rather than a
rewrite.

Eleven tests cover the message, including an offer that names its server and
one that does not (both legal), a claim's option layout and its zero client
address, a grant of the wrong address, a refusal, and a grant answering
somebody else's transaction.

The verification refuses: an unclaimed offer, an unacknowledged claim, a server
that never named itself, a server at no address, a server equal to the address
it offered (which would mean one was read from the other's field), and an
address obtained and not used.

`cargo test --package kernel --lib` passes 972 and `cargo test --package xtask`
passes 703, with 34 transcript tests. `cargo fmt --all --check` is clean, all
three clippy runs are silent, `tools/source_units.py verify` passes, the djinn
suites pass and both images build.
