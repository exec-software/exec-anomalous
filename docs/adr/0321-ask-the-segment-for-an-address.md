# ADR 0321 — Ask the segment for an address

- Status: Accepted; a server offers an address and the datagram's checksum is
  validated by something that did not compute it
- Date: 2026-12-29
- Follows: [ADR 0320](0320-ask-a-host-to-echo.md)

## Context

ADR 0320 ended by naming what was missing: the addresses were constants chosen
to match what a user-mode backend happens to hand out. That works until it does
not, and it is not how a host joins a network.

There was also a weakness in the evidence, which this record exists partly to
close. ICMP's checksum covers only bytes the packet carries, so a host test can
establish it. UDP's does not.

## Decision

Obtain an address by asking, over UDP.

**UDP's checksum covers a pseudo-header that is never transmitted** — the
source and destination addresses, the protocol number, and the datagram's
length. A receiver rebuilds it from the IPv4 header it already has. The effect
is that a datagram delivered to the wrong address or under the wrong protocol
fails its own checksum, so UDP borrows an integrity check on fields it does not
carry.

**The checksum is accumulated in pieces, and every piece but the last must
have an even length.** The words are 16-bit, so an odd-length piece ends
mid-word and the next piece's first byte belongs in that word's low half.
Nothing in the accumulator can detect a bad split, because a piece does not
know whether it is last, so the condition is stated where it is relied on and
demonstrated by a test that splits at an odd boundary and gets a different sum.

**A computed sum of zero is transmitted as all ones.** Zero is reserved to mean
"no checksum was computed", so a datagram that honestly sums to zero must say
so the other way. The two are equal in one's-complement arithmetic, which makes
the substitution sound rather than a fudge. A test searches payloads until it
finds one that produces the reserved value, so the path is exercised rather
than merely written.

**A zero checksum on arrival is accepted.** IPv4 permits a sender to compute
none. Refusing such a datagram would discard valid traffic, and nothing here
depends on an integrity check that IPv4's own header sum does not already
cover.

**The address is asked for from nowhere.** A host without an address may use
only `0.0.0.0` and the broadcast address, and must ask the server to broadcast
its reply, because it has no address at which to receive one. The reply is
matched to the request by transaction identifier *and* by this interface's
hardware address: on a shared segment, other hosts' offers arrive too.

**The options are walked, not strided.** Two option codes carry neither a
length nor a value, so a fixed stride reads a pad as a code. A code with no
length byte after it, or a length longer than what remains, is refused rather
than read past.

## Consequences

This kernel can be given an address rather than assuming one. It still does not
*use* the offered address — the echo exchange was already in flight with a
constant, and rewiring it to depend on the offer is the next step rather than
this one. It also does not complete the protocol: an offer is accepted without
the request and acknowledgement that would claim it, which is enough to prove
the datagram path and not enough to be a well-behaved client on a segment with
other hosts.

`internet_echo` carries its own copy of the IPv4 header handling that
`internet_header` now provides. Collapsing the two is follow-up work, left out
here so that the echo path's tests stay untouched.

## Evidence

Seven host tests cover the datagram, including that the sum catches addresses
the datagram does not carry — read under a different address, nothing else
changed, and it fails.

**The finding this record is for.** Six mutations of the UDP module were
introduced and **two survived**: a wrong protocol number in the pseudo-header,
and the length omitted from it. Both survived for the same reason — `write` and
`read` share one `pseudo` function, so a wrong pseudo-header is wrong
identically in both directions and every host test still passes. **The tests
check this implementation against itself and cannot establish that the layout
is the one the world uses.**

Both were then run against the live backend. A wrong protocol number produced
**no offer at all**; the length omitted produced **no offer at all**. The
server rebuilt the pseudo-header, got a different sum, and discarded the
datagram in silence. So the layout is confirmed by something that did not
compute it, which is the only thing that could confirm it, and the gap in the
host tests is recorded rather than papered over.

Live: a server offered `10.0.2.15`, asked for from `0.0.0.0` and matched by
transaction. The verification checks the offer is *an* address rather than a
particular one — pinning the value would put a constant back in the place this
exchange exists to remove one from — and refuses nowhere, everywhere and
loopback, the last because an offer there would look like success while
reaching nothing.

Six tests cover the message, including an option list walked past pads and past
an earlier option's value, and two kinds of truncation. Three cover the shared
IPv4 header.

`cargo test --package kernel --lib` passes 967 and `cargo test --package xtask`
passes 701, with 32 transcript tests. `cargo fmt --all --check` is clean, all
three clippy runs are silent, `tools/source_units.py verify` passes and the
djinn suites pass.
