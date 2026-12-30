# ADR 0320 — Ask a host to echo

- Status: Accepted; the gateway answers an ICMP echo request and the answer is
  checked against what was asked
- Date: 2026-12-29
- Follows: [ADR 0318](0318-send-a-frame-and-read-the-answer.md),
  [ADR 0319](0319-give-the-buffer-back.md)

## Context

Everything up to ADR 0319 was about a device. A virtio queue carries bytes and
reports what it did with them, and the ARP exchange that proved it works needs
nothing above the segment: ARP is a question only a neighbour can answer.

This is the first decision where the bytes mean something. An echo request is
addressed to a host, carried by IPv4, and a host that answers one has parsed a
header, checked two separate sums, and routed a reply back. That is a great
deal of a stack exercised by one exchange, and none of it is this project's to
define — the meaning is fixed by the internet protocols.

## Decision

Send an ICMP echo request to the gateway and read the answer.

**The gateway's hardware address is learned, not assumed.** The ARP reply from
ADR 0318 names the sender's hardware address, which is the whole reason for
having asked; it is taken from the ARP body rather than the Ethernet header,
because the protocol intends it there and the two can legitimately differ when
one host answers on another's behalf. A hard-coded address would have made the
earlier exchange decorative.

**The checksum is its own module.** IPv4 and ICMP protect themselves with the
same arithmetic, and it has exactly two subtleties, both easy to get wrong and
invisible when wrong: the carry must be folded back repeatedly, not once, and
an odd-length input is padded with a byte that is not counted in its length. A
header with a bad sum is discarded by the receiver *without complaint*, so the
failure is silence.

**The two sums cover different things,** which is the next easiest thing to get
wrong. IPv4's covers its own header alone; ICMP's covers its header and its
payload together. Changing a payload byte must break one and leave the other
alone, and that is asserted in both directions rather than assumed.

**The answer is matched, not merely recognised.** A reply carrying another
host's identifier is a reply and not an answer, and on a shared segment both
exist. The identifier and sequence are checked against what was asked, and
anything that is not an answer to *this* question is passed over rather than
refused — arriving at all is not a fault.

**The payload is checked for having come back unchanged.** That is what echo
means, and a reply with correct headers and a mangled payload is the one
failure that would otherwise read as success. Each payload byte differs from
its neighbours, so a reply returning the wrong part of it does not look intact.

## Consequences

This kernel can address a host rather than a neighbour. What it still cannot do
is anything with a packet it did not ask for: nothing listens, nothing answers
an ARP request directed at it, and the addresses are constants rather than
configured.

The echo reuses the transmit buffer the ARP request used, changing the
descriptor's length because the packet is longer. The receive side passes over
frames that are not the answer and gives their buffers back, which is the first
time this kernel has had to ignore something correctly.

## Evidence

Six host tests cover the checksum, including a **published IPv4 header and its
published sum**, which makes that one a check against the world rather than
against this implementation. Every single bit of a complete header is flipped
in turn and each flip must fail to verify. Five mutations were introduced and
all five caught: a single fold instead of a loop, the odd byte padded into the
wrong half, the odd byte dropped, little-endian words, and the complement
omitted.

Seven tests cover the packet, including every way a reply can be wrong — each
refusal reached through a deliberately repaired checksum where needed, so that
no test passes for an earlier check's reason.

**Live: the gateway at `52:55:0a:00:02:02`, learned by asking, answered
identifier `0x4558` sequence 1 with all sixteen payload bytes unchanged, 70
bytes back.** Three runs identical; `echo_polls` ranged from 1 to 133.

**Two controls, and they are the point of this record.** Flipping one bit of
the IPv4 header's checksum, changing nothing else, produced **no answer at
all** — `never_answered`, and the verification caught it. Flipping one bit of
the ICMP checksum did the same, independently. The gateway validates both
sums, which means they are correct rather than ignored, and it demonstrates
the silent-discard failure this module's header warns about. Without these two
controls, a checksum that happened to be wrong in a way QEMU tolerated would
have looked exactly like success.

Twenty-nine transcript tests, including a gateway reported as this interface's
own address — which would make the whole exchange a loopback wearing a round
trip's clothes.

`cargo test --package kernel --lib` passes 949 and `cargo test --package xtask`
passes 698. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, the djinn suites pass, and both
images build.
