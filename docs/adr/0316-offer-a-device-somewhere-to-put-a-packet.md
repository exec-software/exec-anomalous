# ADR 0316 — Offer a device somewhere to put a packet

- Status: Accepted; four receive buffers are described and offered, unread
- Date: 2026-12-29
- Follows: [ADR 0292](0292-lay-out-a-virtqueue.md),
  [ADR 0315](0315-grant-a-device-the-means-to-reach-memory.md)

## Context

ADR 0315 installed a queue and granted bus mastering. The three structures sit
at addresses the device has confirmed and hold nothing. For a packet to arrive
the device needs somewhere to put it, which means a descriptor naming a buffer
and an entry in the available ring offering that descriptor.

This is the first step that puts *data* where a device will read it. Every
earlier step wrote a register, and the device's own answer was available
immediately: a status to read, an address to read back. A descriptor table is
not like that. The device reads it when it chooses, and nothing in it can be
confirmed by asking the device anything.

## Decision

Fill the descriptor table with buffers the device may write into, and publish
them in the available ring.

**The index is the publication, not the writes.** A descriptor is not offered
because it was written; it is offered when the available ring's index counts
it. So every descriptor and every ring entry is written, the writes are fenced,
and only then does the index move. A device reading the index at any moment
sees either what was there before or all of the new entries, never a ring that
is half filled.

**The buffers are described as device-writable and nothing else.** A receive
buffer exists for the device to write into, so each descriptor carries the
write flag. Each is a single extent with no continuation: a chain would mean
the device could follow `next` into a descriptor this kernel has not written.
The flag and the absent chain are the whole difference between memory the
device may change and memory it may only read, and both are asserted against
the specification's byte offsets rather than against this implementation.

**Nothing is read back.** The earlier steps read every register back because a
device may keep a value other than the one it was given. These three structures
are this kernel's own identity-mapped memory: a write the window admits always
lands. A readback here would be a refusal no input can reach, so the two error
variants that an earlier draft carried for it were removed rather than shipped
unreachable.

**Four buffers of one frame each.** Nothing yet consumes what arrives, so a
deep ring would only be more memory a device may write into for no more
evidence. One frame per buffer is more than a packet needs and is the smallest
extent the allocator hands out, so the record's claim about the extent needs no
arithmetic to check.

**The driver is still not ready.** `DRIVER_OK` remains unset, and the record
says so. Until it is set the specification forbids the device from looking at
the queue, and that is what makes the claim that these buffers are untouched
something that can be checked rather than hoped for.

## Consequences

The device now has four frames it will be permitted to write into the moment
the driver declares itself ready, which is the next decision. The buffers are
cleared before they are described, they are separate frames from the queue, and
they are never released, for the same reason ADR 0315 gave.

The failure this arrangement is built against is a buffer overlapping the
queue: a device writing packets over the descriptor table that directs it. The
verification recomputes the queue's extent and the buffers' extent and refuses
any overlap, in both directions.

## Evidence

Six host tests cover the table and the ring, reading both back through the
specification's own byte offsets. Six mutations were introduced and all six
caught: the write flag dropped, the write flag changed to the continuation
flag, a continuation set on an unchained descriptor, the queue-size bound
removed, and each of the two strides changed.

**The first live run refused, and was right to.** `offer_refusal` came back
`ring_refused` because the device's configuration window had been passed where
the queue's memory belonged, which aimed the descriptor writes at the device's
own feature-select registers. Four bytes of descriptor reached those registers
before the window's bounds check stopped the ring write at the end of the
region. The bound is the only reason that went no further, and it is the
clearest argument so far for every access through these windows being bounded
by the region it belongs to.

With the window corrected, the device was offered four buffers of 4096 bytes at
`0x185000..0x189000`, clear of the queue at `0x183000..0x185000` — adjacent, and
checked for overlap in both directions by a verification that recomputes both
extents rather than reading either from the kernel.

Twelve transcript tests now cover the verification, each mutation pinned to the
reason it must be refused: a buffer at the queue's base, buffers running into
the queue from below, an index counting more or fewer entries than were
described, frames taken but not offered, an unaligned first buffer, a refusal
reported alongside a successful offer, and a driver claiming to be ready.
Abutting the queue exactly is asserted to be allowed, because that is what the
allocator actually does.

`cargo test --package kernel --lib` passes 904 tests and `cargo test --package
xtask` passes 669. `cargo fmt --all --check` is clean, all three clippy runs
are silent, `tools/source_units.py verify` passes, the djinn suites pass, and
the ordinary image still builds.
