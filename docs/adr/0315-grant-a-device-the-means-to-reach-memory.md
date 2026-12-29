# ADR 0315 — Grant a device the means to reach memory

- Status: Accepted; one queue is installed and bus mastering is granted
- Date: 2026-12-29
- Follows: [ADR 0291](0291-agree-a-feature-set-with-a-real-device.md),
  [ADR 0292](0292-lay-out-a-virtqueue.md)

## Context

Every step so far could be undone by putting a register back. ADR 0285 read
configuration space, ADR 0288 measured regions and restored what it wrote,
ADR 0291 agreed a feature set, and ADR 0292 worked out what a queue of a given
size would occupy without allocating anything. The probe has been, throughout,
a thing that looks.

This step is different in kind. To receive a packet a device must be told where
in host memory to write it, and must be permitted to write there. The first is
a queue; the second is bus mastering. Once both are done the device may write
to those addresses at a time of its own choosing, and no later register write
retracts what it has already written. The addresses being correct stops being a
matter of correctness and becomes a matter of safety.

## Decision

Install one queue and grant bus mastering, in that order, with every step
confirmed by the device before the next begins.

**The order is the decision.** Frames are taken and cleared before the device
knows they exist. The three addresses are written and each is read back. The
queue is enabled and the enable is read back. Only then is bus mastering
granted. Nothing before the final step lets the device write anywhere, so a
refusal at any point leaves a device that cannot reach host memory at all. The
grant is deliberately not inside `virtqueue_install`: it sits in the probe,
after the call returns, so that the order is visible at the call site rather
than buried in a function whose name does not mention it.

**Every address is read back before anything is enabled.** A device that did
not take an address will, once permitted to write, write wherever its registers
actually point. That is the single failure this module exists to prevent, and
it cannot be caught after the fact. `write64` writes the low half first, so a
device that latches between the halves holds either the old address or a low
half with the old high half, never a high half pointing somewhere new; and a
refused half refuses the whole write, so a bounds failure never leaves half an
address in a live register.

**Zero is refused as an address.** Zero is how a virtio device reports that a
queue is absent, so handing one over would be indistinguishable from handing
over nothing. The frame allocator should never return the zero frame; if it
ever does, the device is not told.

**The frames are never released.** `frame_lease` has no `Drop` and release is
explicit, so letting the lease fall out of scope leaves the frames owned for
the life of the kernel. This is deliberate. From the grant onwards the device
may write to them whenever it likes, so they must never be handed to anything
else. Freeing them would be the bug; the leak is the correct behaviour, and it
is bounded at two frames.

**The probe moves after the allocator.** It ran before `kernel.memory.ready`
when it allocated nothing. Installing a queue needs frames, so it now runs just
after. Interrupts are still masked and this is still the only processor:
ordinary interrupt initialization has not begun, so the device cannot interrupt
anything it is about to be allowed to write to.

**The driver is still not ready.** `DRIVER_OK` remains unset. The queue exists
and the device may reach it, but nothing has yet put a descriptor in it or read
one out. Claiming readiness is a later decision with its own record.

## Consequences

A device can now write to two frames of this kernel's memory. That is a real
increase in what a fault or a hostile device could do, and it is the smallest
increase that makes a receive queue possible. It is bounded by three things:
the frames are cleared before the device sees them, they are never reused for
anything else, and the device has exactly one queue whose extent the
verification recomputes from the specification rather than reading back.

The refusals are named rather than silent — eleven of them, each distinct in
the record — so a device that declines at any point says which step it
declined. A queue enabled without bus mastering is inert, which is the failure
this ordering is chosen to leave behind.

## Evidence

The host tests cover every one of the eleven refusals, which required the
register access to be a trait rather than a window: over host memory every
write reads back, so a device that ignores a write cannot be expressed. Four
mutations were introduced and all four caught — removing the address readback,
removing the enable readback, removing the zero check, and removing the size
agreement. Removing the partial-write guard from `write64` is also caught, by
the test that asserts a straddling write leaves neither half behind.

Booted with `virtio-net-pci`, the kernel took 2 frames for 6670 bytes and
reported the descriptor table at a frame-aligned address, the available ring
4096 bytes on, and the used ring 4616 bytes on. The smoke test recomputes all
three offsets and the frame count from the queue size the device reported, so
none of the numbers is trusted from the kernel. Across runs the base moved
between `0x182000` and `0x183000`, which the verification is indifferent to.

That the verification can fail was established twice. First by the old
assertion, which refused the very first run: *reports the device bus mastering,
which this probe must never enable* — that assertion stated the previous
contract and this record replaces it. Then by seven host tests over the
transcript, each mutation pinned to the reason it must be refused rather than
to failure alone: a moved ring, a zero address, a descriptor table aligned to
sixteen bytes but not to a frame, a frame count one too low and one too high, a
missing or duplicated record, and bus mastering reported both with no enabled
queue and granted without one.

Those transcript tests did not exist before this record. The probe's
verification had no host tests at all, so its assertions had never themselves
been tested; a vacuous check would have passed unnoticed. They exist now.

`cargo test --package kernel --lib` passes 898 tests and `cargo test --package
xtask` passes 664. `cargo fmt --all --check` is clean, and both clippy runs are
silent — including two collapsible-`if` warnings in `virtio_pci` and the probe
that earlier records had missed, because clippy had been run without the
feature that compiles them.
