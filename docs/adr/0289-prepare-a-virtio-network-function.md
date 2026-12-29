# ADR 0289 — Prepare a virtio network function

- Status: Accepted for the preparation; nothing is mapped and no handshake runs
- Date: 2026-12-29
- Follows: [ADR 0285](0285-read-device-base-addresses-and-capabilities.md),
  [ADR 0286](0286-decode-virtio-configuration-structures.md),
  [ADR 0288](0288-measure-a-device-region-by-writing-to-it.md)

## Context

Four records now describe pieces that do not touch each other. ADR 0285 finds a
function. ADR 0286 reads where the device *says* its configuration structures
are. ADR 0288 measures how large the named regions actually are. Separately,
none of them answers the question a driver has to ask: what address is this
structure at, and is the device's claim about it true?

ADR 0286 recorded that gap as the cost of having no writes, and ADR 0288 said
the check belonged to whichever step mapped a region. Neither placed it. This
record places it, and `contains` acquires its first caller.

## Decision

Add `virtio_network`, whose `prepare` locates a virtio network function and
accounts for the two structures a driver cannot work without, returning a
description or the reason it refused.

**A device's claim is checked against its own measured region.** This is the
whole point of the module. A device describes an offset and a length within one
of its registers; until that register has been measured there is nothing to
compare it to. A structure that does not fit is refused rather than reported,
and the error names the kind, because "this device is wrong" is not as useful
as "this device is wrong about notify".

**Only the common and notify structures are required.** A device may describe
others. This neither reports nor refuses them, because they are not needed to
decide whether the device can be driven at all, and refusing a device for
describing something extra would be inventing a requirement.

**A structure in a port region is refused however large that region measures.**
A port region cannot hold a configuration structure, so its size is beside the
point.

**Failure order is fixed.** The common structure is checked before notify, so
a device wrong about both reports common every time. An implementation that
reported whichever it reached first would give a different answer after an
unrelated reordering, and a diagnostic that moves is worse than a blunt one.

**Ambiguity is refused, not resolved.** A kind described twice is an error,
carrying forward ADR 0286's decision not to guess which description a device
prefers.

## Tradeoffs

`prepare` returns a description and nothing else happens to the device: it is
not mapped, its handshake has not run, and decoding has not been enabled. The
description is therefore a fact about the device at the moment it was read, and
nothing stops that changing before a caller acts on it. ADR 0285 already
reports `unstable` for a function that changes while being read, which narrows
this but does not close it.

The module calls `measure`, so it inherits every constraint of ADR 0288: the
bootstrap processor, interrupts masked, and a device that stops decoding for
the length of the probe.

One branch cannot be reached and no test covers it. `prepare` refuses a notify
structure that carries no multiplier, but `virtio_pci` sets a multiplier
whenever the kind is notify and refuses a notify capability too short to carry
one, so the case cannot arise. Mutation confirms it: replacing that refusal
with a default of zero leaves every test passing. The guard is kept rather than
removed because the invariant it depends on lives in another module and nothing
here would notice if it changed, but it is a guard, not a tested path, and this
record says so rather than letting a coverage count imply otherwise.

Nothing selects the module into a built kernel. It compiles for its host tests
only, so the boot artifact is unchanged.

## Verification

`cargo test --package kernel --lib virtio_network` runs nine tests over a
synthetic function laid out as QEMU presents `virtio-net-pci`: a 64-bit memory
register holding the common structure at offset zero and notify at 0x3000 with
a multiplier of four.

The prepared case asserts both placements as absolute addresses, the
multiplier, and that the device was handed back with its command register and
both halves of its base unchanged. The refusals cover a device claiming more
than its region holds, a structure ending exactly at the region boundary being
kept, an absent function, a missing kind, a kind described twice, a structure
in a port region, a register that cannot be measured, and the fixed order of
the two checks.

The first run of these tests failed on the fixture rather than the module: the
status half did not advertise a capability list, so the capability walk
correctly refused to read one. The fixture was wrong and was corrected.

Of eight mutations, seven were caught: removing the containment check,
accepting a port region, choosing a second description, not adding the offset
to the base, swapping the order of the two checks, treating an absent function
as ambiguous, and substituting an unbounded region for one that cannot be
measured. The eighth survives and is the unreachable branch described above.

`cargo test --package kernel --lib` passes 853 tests, `cargo fmt --all --check`
is clean, and `cargo clippy --package kernel --lib` reports nothing.
