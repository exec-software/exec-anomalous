# ADR 0292 — Lay out a split virtqueue

- Status: Accepted for the layout and the size query; nothing is allocated and
  no queue is configured
- Date: 2026-12-29
- Follows: [ADR 0291](0291-agree-a-feature-set-with-a-real-device.md)

## Context

A device that has agreed a feature set still has no queue, and a queue is where
a driver and a device exchange buffers. It is three separate structures: a
table of descriptors, a ring the driver writes and the device reads, and a ring
the device writes and the driver reads. Each has a size that follows from the
number of descriptors and an alignment the specification fixes.

A queue is also the point at which the device reads and writes host memory,
which it cannot do until bus mastering is granted. That grant is a decision in
its own right and it is deliberately not taken here.

## Decision

Add `virtqueue`, which decides the arithmetic and nothing else, and have the
probe read the device's own queue size and report the layout that size implies.

**The layout is decided away from any allocation.** The sizes and offsets can
then be checked against the specification rather than against whatever happened
to be allocated. Nothing here allocates, maps, or tells a device anything.

**A size that is not a power of two is refused.** A ring index wraps by
masking, which only works on a power of two, so a size that is not one does not
describe a queue that works. Sizes past what a sixteen-bit index can address
are refused for the same reason.

**Zero needs no clause of its own.** `is_power_of_two` is false for zero, so an
explicit check for it is unreachable. The first draft had one; mutation
testing showed that removing it changed nothing, which is how a redundant guard
announces itself rather than a missing test. It was removed, with a comment so
it is not added back.

**The structures are laid out in specification order, each raised to its own
alignment.** The descriptor table is first and strictest, so a caller that
satisfies that one alignment satisfies all three.

**`fits` checks alignment against the address, not the offset**, for the reason
ADR 0291 gives: offsets are relative, so the base decides whether a structure
lands where the device requires.

**The probe reads the device's size and reports what a queue would need.** This
gives the arithmetic a real consumer and proves the queue registers can be
reached, while allocating nothing and configuring nothing. The device is told
only which queue is selected, which is a read of its own configuration and not
a change to its behaviour.

## Tradeoffs

Reporting what a queue would occupy is not having one. Nothing is allocated,
the three structures do not exist, their addresses are not written to the
device, and `queue_enable` is untouched. The next step needs memory the device
can reach and the bus mastering to reach it, and the probe currently runs
before the frame allocator is ready, so it will also have to move to a later
point in the boot. All of that belongs to the record that grants bus
mastering, which should be reviewed on its own rather than arriving alongside a
ring buffer.

## Verification

`cargo test --package kernel --lib virtqueue` runs eight tests. The sizes for a
queue of 256 are asserted against values worked out by hand from the
specification rather than from this implementation: 4096 bytes of descriptors,
518 for the driver's ring, 2054 for the device's, and the device's ring
starting at 4616 because 4096 + 518 is not a multiple of four. The smallest and
largest queues are checked the same way. Two tests sweep every power of two
from one to the largest and assert that no two structures overlap and that each
lands on its own alignment.

Booted with `virtio-net-pci`, the device reported 256 descriptors and the
kernel derived 6670 bytes. The smoke test recomputes that figure from the
specification independently of the kernel, so the number is agreed by three
derivations: the hand-written test, the kernel, and the verification.

Nine mutations were introduced and all nine caught, including an unaligned
device ring, a dropped ring overhead, wrong entry sizes, a total that excludes
the last ring, and a `fits` that ignores either length or alignment.

That the smoke test can fail was established by giving the device's ring entry
the wrong size in the kernel. The record then said 5646 and the verification
refused it: *reported queue_total_length 5646 for a queue of 256; the
specification gives 6670*.

`cargo test --package kernel --lib` passes 877 tests. `cargo fmt --all
--check`, both clippy runs are clean, the target builds warning-free with and
without the feature, and the four djinn suites pass.
