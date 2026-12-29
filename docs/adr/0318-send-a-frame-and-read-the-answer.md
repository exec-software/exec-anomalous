# ADR 0318 — Send a frame and read the answer

- Status: Accepted; a frame is transmitted, the device reports it, and the
  reply is read back
- Date: 2026-12-29
- Follows: [ADR 0316](0316-offer-a-device-somewhere-to-put-a-packet.md),
  [ADR 0317](0317-declare-the-driver-ready.md)

## Context

ADR 0317 left the device live with four receive buffers it was permitted to
fill, and a problem: nothing could make it fill them. The probe's backend
carries no traffic of its own, so the receive path could not be exercised, and
a clean status proved nothing — ADR 0317 recorded measuring exactly that.

A device also has a second queue. Queue one of a network device is its
transmit queue, and sending on it is the only way this kernel can cause traffic
rather than wait for it.

## Decision

Install the transmit queue, send one ARP request, and read what comes back.

**ARP, because it is the smallest well-formed thing a host can say.** It needs
no prior exchange, it asks for nothing this kernel would have to understand the
answer to, and a segment that answers it answers immediately. The frame names
this interface as its sender, using the address the device published for
itself, because a frame whose source is not the interface is one a receiver may
discard and one this kernel has no business sending. That address is read only
when `VIRTIO_NET_F_MAC` was agreed: without the feature those six bytes are
whatever the device felt like, so the feature is checked rather than the
structure's mere presence, and a device that cannot say who it is does not get
a frame sent from it.

**A transmit descriptor carries no write flag.** This is the first place the
distinction matters. A receive buffer is writable because the device fills it;
a transmit buffer holds bytes this kernel wrote and the device is only to read
them. Marking it writable would invite the device to overwrite the frame it was
asked to send. Neither direction is a safe default, so every buffer now states
which it is, and a device reporting bytes written into a read-only buffer is
refused.

**The device is told the frame's length, not the buffer's.** A device told to
read the whole frame would transmit whatever followed the request in memory.

**The queues are set up before `DRIVER_OK`.** Both are installed and filled
first, because the specification has a device read a queue only after that bit
is set and there is nothing to gain by announcing a queue that is not finished.
Each queue is then announced at its own doorbell: its own offset times the
shared multiplier.

**The wait is bounded and reports its own length.** A completion is the
device's doing and takes as long as it takes, so the used ring is read until
the index moves or the attempts run out, and the count is recorded either way.
A wait that reports how long it took cannot be mistaken for an instant answer.

**What arrived is read, not assumed.** The used ring and the received frame
were written by the device and by whatever is on the other end of the segment,
which makes them the first input in this sequence an outside party chose. A
descriptor index past the table and a length past the buffer are both things a
device can report, so both are refused rather than carried into arithmetic.

## Consequences

The datapath works in both directions. The device reads descriptors this
kernel writes, transmits the bytes they name, accepts a reply, writes it into a
buffer this kernel offered, and reports both through the used rings. That is
the foundation Atoma needs; what is missing above it is a stack, not a
transport.

Two things are deliberately left undone. Nothing refills a queue: `fill` sets
the available index rather than advancing it, which suits a queue published
once and would have to change for a driver that reuses buffers the device has
returned. And nothing acts on what arrives — the reply's fields are recorded
and dropped, because acting on them is a stack's job.

## Evidence

Four host tests cover the frame: the returned length is the frame's and not the
buffer's, with everything past it left untouched; every header field is zero,
so the device is asked to do nothing to the frame; the sender is named
identically at both layers, which a receiver is entitled to require; and every
buffer shorter than the frame is refused whole, with nothing written.

Six tests cover the used ring, including a device naming a descriptor one past
the table, a device claiming to have written one byte more than the buffer
holds, and a ring the window does not reach, which is refused rather than read
from whatever lies past it. One further test pins the read-only direction: the
same buffer sent and received differs only in the write flag, read back from
the specification's own offset.

**The round trip, measured.** The device accepted the frame and reported
descriptor 0 complete with zero bytes written into it, which is what a buffer
it only read should report. A 76-byte frame arrived in descriptor 0, addressed
to this interface, carrying ethertype 0x0806 with ARP operation 2 — a reply.
Repeated three times with identical results, except `transmit_polls`, which was
1037 on one run and 1 on the others. That variation is the argument for the
bounded wait: the completion is not instant, and a check that assumed it was
would have been wrong one run in three.

**A bug the record exposed.** The first live run reported the receive queue's
doorbell as offset 1 written at 4, which is the transmit queue's. The
notification-offset register answers for whichever queue is selected, and the
transmit setup leaves queue one selected, so reading it without selecting
reported the wrong queue. Queue zero is now selected before its offset is read.
Nothing failed as a result — the announcement reached a real doorbell — but the
queue it named was not the queue it meant, and only the record showed it.

**A previous assertion retired.** ADR 0317's verification refused any receive
completion, on the grounds that nothing could have arrived. That is no longer
true, and it was this change that made it false: the check now bounds the count
and defers to the transmit record, where the frame's fields are. The same goes
for the first buffer reading as cleared, which is no longer evidence either
way, because a received frame begins with twelve zero bytes of device header.

Twenty-two transcript tests now cover the verification. `cargo test --package
kernel --lib` passes 932 and `cargo test --package xtask` passes 691. `cargo
fmt --all --check` is clean, all three clippy runs are silent,
`tools/source_units.py verify` passes, the djinn suites pass, and both images
build.
