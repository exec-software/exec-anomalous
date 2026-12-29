# ADR 0324 — A device a stack can speak to

- Status: Accepted; the probe's exchanges run through an interface, and the
  interface is what Atoma can call
- Date: 2026-12-29
- Follows: [ADR 0323](0323-read-a-file-from-a-server.md)

## Context

Eight bricks established that this kernel can bring a device up, offer it
buffers, send a frame, read a reply, refill the queue, obtain an address, ping
a gateway and read a file. Every one of those works and **none of it is
reachable**. The queues, the doorbells, the device header and the descriptor
bookkeeping were private to one function tree, whose only entry point is
`probe() -> virtio_network_report`. There is no call that sends a frame and no
call that reads one, so a network stack has no way in.

That is the thing in the way of the milestone. The protocols are not the
missing foundation any more; the way to call them is.

A different brick was considered first and rejected on a measurement.
Answering unsolicited traffic — replying to a neighbour's request for this
interface's hardware address — would be the next thing a host needs. A count
of what arrives over a whole run says **nothing ever asks**: zero requests for
this address, zero for anyone else's. A responder built now would be a guard
with no live control, which [ADR 0323](0323-read-a-file-from-a-server.md)
already names as a thing to know about rather than accumulate. It waits for a
peer that asks.

## Decision

A `network_device` with three calls: `mac`, `send`, `receive`.

**The device header does not appear in the interface.** Every frame on these
queues is preceded by twelve bytes the device reads and writes for its own
purposes. `send` writes them and `receive` skips them, so what crosses the
boundary is an Ethernet frame — which is what a stack above deals in. A caller
that had to know about those twelve bytes would not be using an interface.

**`receive` returning `Ok(None)` is not a failure.** Nothing having arrived yet
is the ordinary case; a caller polls, and the probe's loops are that polling.

**A frame the caller had no room for is still handed back to the device.** The
buffer is republished whatever happened, because keeping it would shrink the
queue by one every time a caller refused a frame.

**`envelope` is written in terms of a new `ethernet`.** The frame builder used
to write the device header too, which a caller handing its frame to `send`
must not do. Rather than a second copy of those fourteen bytes, the one that
writes the device header now calls the one that does not, and a test asserts
the two produce identical bytes at different offsets.

**What this is not.** It does not bring the device up. That is the first five
bricks' work and it still lives in the probe, which builds a device from what
it produced. Taking bring-up over is the next step; until then this is half an
interface and says so, because a reader who assumed otherwise would look for
an `open` that is not there.

## Consequences

The probe is **189 lines shorter** while gaining the interface: 135 inserted,
324 deleted. The receive loop body — read the used index, take the entry,
check it, copy out, republish, ring the doorbell — appeared four times and now
appears once. That is the honest measure of whether this was an abstraction or
a layer: it removed more than it added.

The three protocol phases now take one argument where they took six or seven.

## Evidence

**Every live check still passes, unchanged**, which is the whole of the
argument: the interface is sufficient for everything eight bricks established,
because everything eight bricks established now runs through it and still
reports the same numbers. 8 of 8 exchanges over 4 buffers, the echo answered by
a gateway learned from an ARP body, the address offered and granted, 1500 bytes
of a file read in 3 blocks summing to 51660. Three runs, exit 0 each.

**A control, because the port has to be load-bearing.** Making `send` refuse
collapses everything downstream — the address is never obtained and the echo
reports `no_granted_address`. The phases genuinely go through the interface
rather than retaining a path around it.

**A control that is silent, recorded as such.** The interface tracks its own
position in the used ring, and the probe tells it where the ring stands after
the exchange phase, which consumed completions without going through it.
Starting it at zero instead — which is wrong, and would re-read frames already
taken — changes nothing live: the readers pass over anything they do not
recognise, so re-reading eight old ARP replies costs some polls and no
correctness. So that initialisation is right by argument and not by
measurement, in the same way as the block-ordering guard in ADR 0323.

`cargo test --package kernel --lib` passes 984 and `cargo test --package xtask`
passes 707. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, the djinn suites pass and both
images build.
