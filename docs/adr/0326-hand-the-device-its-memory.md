# ADR 0326 — Hand the device its memory

- Status: Accepted; a plain kernel build holds the whole device
- Date: 2026-12-29
- Follows: [ADR 0325](0325-open-the-device.md)

## Context

[ADR 0325](0325-open-the-device.md) gave the device an `open`, and said at the
end that nothing in a plain kernel build calls it. The reason turned out not to
be that there was nothing to serve. It was that a plain build **cannot compile
it**.

Bringing a device up takes frames, and it took them by calling
`with_frame_allocator`, whose own comment reads *"Temporarily lend the
published allocator to one feature-only proof."* It exists under a list of test
features and under nothing else. A plain kernel has no such accessor at all.
So bring-up could only ever be compiled inside whichever proof was holding the
allocator — and the probe's feature was one. Eleven modules were gated on that
feature, not because any of them is a test, but because one function in one of
them reached for memory.

## Decision

**A device asks for frames; it does not go and take them.** `open` takes a
`frame_source`, and the one implementation that calls the published allocator
is the only thing left behind the probe's feature.

That is the whole of the change, and everything else follows from it:

- The device's modules are **no longer gated** on the probe's feature. A plain
  `cargo build --package kernel` now compiles the queue, the rings, the
  doorbell, the frame, the handshake's mapped structure and the device itself.
- `bring_up` is the one call a caller makes: find the function, agree a feature
  set, read the queue's size, open the device. Everything it needs was already
  here; what was missing was somebody to put the three together.
- It returns a **record, not a `Result`**, for the reason `open` does — and
  because the first version put the record inside an error variant, which
  clippy pointed out had made the error thirty-three fields wide. A caller
  could only have read the record by first establishing that nothing worked.

**Two refusals and not one** when frames are not handed over: a refusal is an
answer about memory, and unavailability is an answer about the allocator, and
a record that collapsed them would send a reader looking in the wrong place.

### Bringing a device up no longer composes a packet

Found on the way in, and worth its own paragraph. `open` built an **ARP
request** — from two hardcoded addresses, `10.0.2.15` asking after `10.0.2.2` —
and published it, so the probe would have something ready to send.

Those are the same constants [three](0321-ask-the-segment-for-an-address.md)
[later](0322-claim-the-address-and-use-it.md)
[bricks](0323-read-a-file-from-a-server.md) worked to get rid of, sitting in
the one place nothing had looked at. A device being opened has no business
knowing an address, let alone asking after one.

So the frame is now **described and not offered**. `fill` describes buffers and
publishes them, which is what a receive queue wants: a buffer the device may
write into is useful the moment it is offered. A transmit queue is the other
way round — offering a descriptor means "send this", and at bring-up there is
nothing to send. `place` is the half of `fill` that only describes, `fill` is
written in terms of it so the two cannot disagree, and the exchange composes
its own question and sends it through `send`.

## Consequences

The probe is **151 lines lighter again** and no longer publishes, republishes
or rings a doorbell anywhere: every frame it sends goes through the interface.
`virtio_network_frame::build` writes **42 bytes and not 54**, because the
device's twelve-byte header is written by whoever sends the frame.

## Evidence

**All three live runs pass unchanged**: 8 of 8 exchanges over 4 buffers with 4
reuses, the echo answered, `10.0.2.15` granted, 1500 bytes read in 3 blocks
summing to 51660. The device is handed its memory, composes no packet of its
own, and the segment cannot tell the difference — which is what says the change
is a change of structure and not of behaviour.

**Both builds, with the modules un-gated**: `cargo build --package kernel`
and the same with the probe's feature, each with no error and no warning.

`bring_up` is exercised by three host tests, which was impossible before: a
source is something a test can be, where an allocator was not.

- A bus with no device on it is refused by name, and **nothing was asked for
  memory** — the source counts being asked, and the count is zero.
- A device missing a structure is refused with **the same word `prepare` uses**
  for it, checked by calling both. The word now lives in the module that owns
  the error and the probe's richer pair delegates to it, so a refusal cannot be
  called one thing in one place and another elsewhere.
- A device whose region sits above the identity map is refused by the window,
  after discovery has admitted it. **Controlled**: with that guard replaced by
  a fallback the test fails.

### Three findings this brick turned up

**A test that asked only for *a* refusal passed for the wrong reason.** The
third test above first asserted `!refusal.is_empty()`, and passed — on
`outside_region`, a *discovery* refusal, with the window guard never reached at
all. Printing the actual word is what found it. A guard that no input reaches
is one this tree treats as a defect, and this one nearly shipped as exactly
that while looking tested.

**The fixture's own device sits above the identity map.** Its 64-bit region is
at `0x1_0000_0000` and the identity map stops at 4 GiB. `prepare` admits it,
because it checks that a structure fits inside its region, not where the region
is. That is what makes the guard reachable from a plain `function::new()`.

**Bring-up still cannot be run against host memory, and the allocator was only
half the reason.** Measured: a host allocation's address is above
`identity_map_limit`, so `device_window::new` refuses it, and `open` builds
every one of its windows through `new`. `device_window::over` exists as the
host tests' way round that, which means a host-exercisable `open` would have to
be handed windows rather than admit its own regions. Whether that is right is a
separate question and not settled here. What is settled is that the allocator
is no longer the obstacle.

### What this does not do

A plain kernel can now **hold** a device. It still cannot **open** one, because
it has no frame source to hand it: the published allocator's accessor is still
lent to proofs only. Giving the kernel proper a source is the next brick, and
it is a change to this tree's memory policy rather than to its network code,
so it is not smuggled in with this one.

`cargo test --package kernel --lib` passes 988 and `cargo test --package xtask`
passes 707. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, all six djinn suites pass, and
both images build.
