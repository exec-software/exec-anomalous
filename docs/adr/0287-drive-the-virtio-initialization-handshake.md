# ADR 0287 — Drive the virtio initialization handshake

- Status: Accepted for the sequence; no device is addressed or granted anything
- Date: 2026-12-29
- Follows: [ADR 0286](0286-decode-virtio-configuration-structures.md)

## Context

[ADR 0286](0286-decode-virtio-configuration-structures.md) can say where a
virtio device keeps its common configuration structure. Using the device then
requires a fixed sequence: reset it, declare the driver, agree a feature set,
and have the device confirm that set. Every step is observable, and the
specification allows the device to refuse at several of them.

The sequence is logic, not hardware. Whether it is driven correctly can be
decided against a device that records what it was asked to do, so it is worth
settling before any device exists in the image.

## Decision

Add `virtio_device`, which drives the sequence over a `common_configuration`
trait and checks what comes back at each step rather than assuming the device
followed along.

Four decisions are deliberate.

**A reset is complete when the device says so.** The status is read back until
it reads zero, bounded, so a device that never clears fails the handshake
instead of hanging the boot. The specification makes this the device's
acknowledgement, not something to take on trust.

**A feature the device did not offer is never claimed.** The agreed set is the
intersection of what the driver wants with what the device offered, so asking
for something absent narrows the set rather than lying about it. A feature the
driver *cannot work without* is separate: `required` is checked against the
offer and stops the handshake when it is missing, because continuing would
produce a working handshake for a device that cannot do the job.

**Feature bit 32 is kept whether or not the driver asks for it.** It is how
both sides agree they are speaking the current specification rather than the
legacy layout. A negotiation that dropped it would leave a driver built for one
layout talking to a device using the other, which is worse than failing.

**The handshake stops short of DRIVER_OK.** The device may not be used until
its virtqueues are in place, and DRIVER_OK is the driver's statement that it
is ready. Setting it at the end of feature negotiation would be a lie to the
device, so `ready` is a separate call that re-reads the status and refuses a
device that has since reported failure or asked for a reset.

When the handshake stops, the FAILED bit is set, so a device is not left
mid-sequence looking like a driver is still arriving.

## Tradeoffs

The trait is a seam that hardware has not yet crossed. A real implementation
will perform memory-mapped reads and writes against the region ADR 0286
describes, and mapping that region is where the unchecked length from that
record has to be resolved. Until then the sequence is proven against a recorded
device, which establishes the order and the refusals but not the access.

The bounded reset wait is a poll count, not a duration. The kernel has a clock,
but tying this to it would make the sequence depend on timer initialization for
no benefit a count does not give: either the device clears or it does not.

Nothing selects the module into a built kernel. It compiles for its host tests
only, so the boot artifact is unchanged.

## Verification

`cargo test --package kernel --lib virtio_device` runs eleven tests against a
device that records every register touch, so the *order* is checked and not
only the outcome: reset, acknowledge, driver, then features, each write adding
to the last, with both halves of the feature set read and agreed and no extra
status write.

The refusals are covered separately: a device without feature bit 32, a missing
required feature, a device that drops FEATURES_OK, one that asks for a reset,
one that reports failure, a status that never clears, a reset that takes almost
the whole budget and still completes, and `ready` refusing a device that
stopped agreeing or never agreed at all. Two tests assert what must *not*
happen — that DRIVER_OK is never set by the handshake, and that an unoffered
feature is never written.

That the tests can fail was established by mutation. Ten mutations were
introduced in turn and all ten were caught: not re-reading FEATURES_OK, not
requiring feature bit 32, not checking required features, claiming unoffered
features, dropping bit 32 from the agreed set, setting DRIVER_OK in the
handshake, unbounding the reset wait, not writing the upper feature half,
letting `ready` ignore a failed device, and not marking a device on failure.

`cargo test --package kernel --lib` passes 832 tests, `cargo fmt --all --check`
is clean, and `cargo clippy --package kernel --lib` reports nothing.
