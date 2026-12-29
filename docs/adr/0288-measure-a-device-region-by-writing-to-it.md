# ADR 0288 — Measure a device region by writing to it

- Status: Accepted for the measurement; no region is mapped and no device is
  granted anything
- Date: 2026-12-29
- Follows: [ADR 0285](0285-read-device-base-addresses-and-capabilities.md),
  [ADR 0286](0286-decode-virtio-configuration-structures.md)

## Context

[ADR 0285](0285-read-device-base-addresses-and-capabilities.md) reports where a
region starts. It cannot report how far the region goes, because the extent is
not stored anywhere readable. It is only observable by writing all ones to the
base address register and reading back which bits the device left clear.

[ADR 0286](0286-decode-virtio-configuration-structures.md) stated the
consequence plainly: a virtio device describes its structures as an offset and
a length within a register, nothing checks that claim, and a device can
describe a region extending past its own. That check was deferred to whichever
step learned the extent. This is that step.

So this is the first of these records whose subject writes to configuration
space, and that is a change in kind rather than degree. ADR 0285's value is
that it has no writes at all.

## Decision

Add `device_region`, a separate module rather than an addition to
`device_pci`, so the boundary between reading and writing stays legible in the
source and not only in a record.

**Decoding is switched off before any base is disturbed, and restored after
the base is back.** This is the whole hazard. While a device is decoding, its
base register says which addresses it answers for. Replacing that base with all
ones moves the device's window to the top of the address space, where it can
answer for addresses belonging to another device or to memory. A probe that
skipped this would be writing a different device's memory from a module whose
stated job is measurement.

**The probe is arranged as read, restore, then decide.** Every access happens
before any validation, so nothing returns between disturbing the device and
putting it back. A refusal leaves the device exactly as a success does. The
alternative — validating as it goes — leaves a device undecoding with a base of
all ones on any path that rejects, which is the worst state of the three.

**Bus mastering is never set.** It is the bit that lets a device read and write
host memory, and nothing here needs it. A device that could not reach memory
before this ran cannot reach it after.

**An unimplemented register is not a four-gigabyte region.** A register the
device does not implement answers the probe with every address bit clear. The
zero check therefore happens against what the device actually reported, before
a 32-bit register's absent upper half is accounted for: padding first makes an
absent register indistinguishable from one spanning the whole address space.
This was a real defect in the first draft of this module, found by reasoning
about the narrow path before testing it.

**An extent that is not a power of two is refused.** A region's size is one
more than the complement of the bits the device held, which for any real device
is a power of two. Anything else means the register did not answer the probe,
and a size derived from it would be fiction.

`contains` is included here because this is where a region's extent becomes
known, so it is where a device's claim about a sub-range can finally be
checked. An empty range is refused: it names nothing a driver can reach.

## Tradeoffs

The caller must hold the constraint this module cannot express: the probe is
only safe on the single bootstrap processor with interrupts masked, matching
the convention already stated in `display_pci`. Nothing in the type system
enforces that, and a caller that probes concurrently with another access to the
same function will see a torn result. Encoding it would mean a lock this
kernel's boot path does not yet have.

Switching decoding off is itself visible to a device that was already running.
Firmware may have set up a display or a disk controller that stops answering
for the duration of the probe. The window is a handful of configuration
accesses, and the alternative is not probing at all, but it is a real
disturbance rather than a passive read.

Nothing selects the module into a built kernel. It compiles for its host tests
only, so the boot artifact is unchanged.

## Verification

`cargo test --package kernel --lib device_region` runs twelve tests against a
function that records the order of every access, which is what makes the
ordering checkable rather than merely intended. Two tests exist only for
ordering and absence: that decoding is off before the base is written and
restored only after the base is back, and that bus mastering is never granted
to a device that started without it.

The rest cover a 32-bit memory region, a 64-bit region spanning both halves, a
prefetchable region, a port region measured in its own bits, an unimplemented
register, an extent that is not a power of two, a reserved type, a wide
register with no room for its upper half, an index past the header, and the
containment check including a range that wraps.

Three tests assert the device is put back: after a success, after an extent
that is refused, and after an unimplemented register.

That the tests can fail was established by mutation. Fourteen mutations were
introduced in turn and all fourteen were caught, the two that matter most being
never disabling decoding and disabling it after the probe rather than before.
The others: not restoring the command register, the base, or the upper half;
granting bus mastering; removing the zero check, the power-of-two check, the
reserved-type refusal, the wide-register bound and the index bound; sizing a
narrow register as a wide one; and letting `contains` accept an overrun or an
empty range.

`cargo test --package kernel --lib` passes 844 tests, `cargo fmt --all --check`
is clean, and `cargo clippy --package kernel --lib` reports nothing.
