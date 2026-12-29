# ADR 0317 — Declare the driver ready

- Status: Accepted; the device is live, holds DRIVER_OK and has been told the
  queue has entries
- Date: 2026-12-29
- Follows: [ADR 0315](0315-grant-a-device-the-means-to-reach-memory.md),
  [ADR 0316](0316-offer-a-device-somewhere-to-put-a-packet.md)

## Context

ADR 0316 left four buffers described and published and the driver deliberately
not ready, because until `DRIVER_OK` is set the specification forbids the
device from looking at the queue. That was the last step in which this kernel
could say anything about those buffers with certainty.

Setting it is the handover. After it the device may read the descriptors, take
the buffers and write into them whenever it likes, and none of that is
announced. The queue also has to be announced: a device is not obliged to
notice entries it was never told about.

`ready` was written and host-tested in ADR 0287 and has never run against a
device. Two further records were built on top of it without it once being
called, which is the pattern this project keeps finding: supported in code is
not present in the running system.

## Decision

Call `ready`, then announce the queue at the doorbell the device published.

**The doorbell is arithmetic on the device's own numbers.** A modern device has
no single notification register: it publishes a per-queue offset and a
multiplier, and their product is where the announcement goes. Both come from
the device, so the product is computed with a checked multiply and bounded
against the notification region before anything is written. A product landing
past the region would be a write to whatever follows it, which is why this is
its own module rather than two lines at the call site.

**Readiness is the device's claim, not this kernel's.** The record carries the
status read back from the device after the bit was set, separately from
whether the kernel set it. A kernel that wrote `DRIVER_OK` to a device that
did not keep it would otherwise read as success.

**What the device did is reported, not asserted.** The used ring's index and
the first buffer's head are read once afterwards and recorded. This is the
first moment either is the device's to change, so the kernel states what it
found rather than what it expected.

## Consequences

The device is live. It holds `DRIVER_OK`, it has been told queue zero has
entries, and it has four frames it may write into at any time. Nothing yet
reads the used ring, so an arriving packet would be taken and never looked at;
the probe's backend carries no traffic, which is what makes that acceptable for
now rather than a leak.

## Evidence

Four host tests cover the doorbell arithmetic: the multiplier QEMU publishes, a
multiplier of zero (legal, and it puts every queue at one address so the index
written is what distinguishes them), a product that does not fit in its type, a
product past the end of the region, and an odd product, which the window
refuses because a 16-bit write to an odd address is two bus operations a device
may read as two registers. All three refusals are reachable from input; none is
carried unreachable.

Live, the device reports status `0xf` — acknowledge, driver, features_ok and
driver_ok, with neither failure bit — and the doorbell was written at offset 0,
which is the device's own offset of 0 times its multiplier of 4. The device had
taken none of the four buffers and the first buffer still read as cleared.

**A negative result worth recording.** The record also carries the status after
the announcement, on the theory that a device rejecting a malformed queue
raises `NEEDS_RESET` or `FAILED`. That theory was tested by publishing an
available index 300 past the end of the queue and running it against the
device: **the status stayed at `0xf` and nothing was rejected.** A device with
no traffic never examines the available ring, so it never sees the fault. The
field is kept as a tripwire — a device that does complain will be caught — but
it establishes nothing by its absence, and both the field's documentation and
the verification say so. What the descriptors are is established by the host
tests and by the verification recomputing every offset, not by the device's
silence.

Sixteen transcript tests now cover the verification. Each status bit the
specification names is dropped in turn and refused, both failure bits are
refused alongside an otherwise-ready status, the doorbell is recomputed from
the multiplier in one record and the offset in another, and a device reporting
more used entries than it was given buffers is refused separately from one
reporting any consumption at all. The verification was also confirmed to fire
against a live run, by making the kernel misreport where it wrote the doorbell.

`cargo test --package kernel --lib` passes 921 tests and `cargo test --package
xtask` passes 685. `cargo fmt --all --check` is clean, all three clippy runs
are silent, `tools/source_units.py verify` passes and the djinn suites pass.
