# ADR 0286 — Decode virtio configuration structures

- Status: Accepted for the decode; no device is addressed or granted anything
- Date: 2026-12-29
- Follows: [ADR 0285](0285-read-device-base-addresses-and-capabilities.md)

## Context

[ADR 0285](0285-read-device-base-addresses-and-capabilities.md) can locate a
device function and read its base address registers and capability list. That
is not enough to talk to a virtio device, because a modern virtio device does
not put its registers at a fixed address. It describes them, with one vendor
capability per configuration structure, each naming a base address register, an
offset into it and a length.

So between locating a virtio function and reading anything from it there is a
decode, and that decode is where a device gets to describe its own memory
layout to the kernel. Everything it says has to be treated as a claim.

## Decision

Add `virtio_pci`, which finds the structure of a requested kind among a
function's vendor capabilities, validates it, and reports the register, offset
and length. It reads configuration space only. It never reads a described
region, performs no configuration-data port writes, and grants nothing.

A capability is refused, rather than interpreted as far as it will go, when:

- its type is not one virtio defines;
- it is shorter than the fields it must contain — and a notify capability
  needs four more bytes than any other kind, because it alone carries the
  multiplier, so one sized for a plain structure is not a notify structure;
- it names a base address register a type-zero header does not have;
- its region is empty, which describes nothing;
- its region's last byte does not fit in the offset it is measured in.

Two properties are deliberate and worth stating, because the obvious
implementation of each is wrong.

**An invalid capability does not end the search.** A device that describes one
unusable structure may describe a usable one after it, and stopping at the
first refusal would report absence for a device that is present and working.

**Two descriptions of one kind are counted, not silently resolved.** A device
may describe the same kind twice. Returning the first would be a guess about
which the device prefers, dressed as a fact. `find` reports the first valid one
*and* how many matched, so a caller that cares can refuse the ambiguity, and a
caller that does not has not been lied to.

**The multiplier belongs only to notify.** A common capability long enough to
hold one still reports none, because the field is not defined for it and the
bytes there mean something else or nothing.

## Tradeoffs

The decode cannot confirm that a described region lies inside its base address
register, because ADR 0285 does not size registers and sizing needs a
configuration write. A device can therefore describe a region extending past
its own register, and this module will report it. That is a real gap, and it
belongs to the step that maps the region: the mapping is where a length is
checked against something, and performing a write here to size a register would
put a write in a module whose value is that it has none.

Deciding this before any virtio device exists in the image risks decoding a
layout nothing produces. The layout is fixed by the virtio specification rather
than by our choices, and the fixtures are shaped as QEMU lays it out, so the
risk is that the module is unused for a while, not that it is wrong.

Nothing selects the module into a built kernel. It compiles for its host tests
only, so the boot artifact is unchanged.

## Verification

`cargo test --package kernel --lib virtio_pci` runs nine tests over synthetic
configuration space: the common and notify structures decoding with their
registers and multiplier, an undescribed kind, the multiplier belonging only to
notify, a capability too short for its fields, a notify capability sized as a
plain one, an undefined type, an absent register, an empty region, a region
whose end does not fit, the largest region that does, two descriptions of one
kind, an invalid capability followed by a valid one, and a function describing
nothing.

The region check found a defect in this module rather than confirming it. The
first implementation rejected a region whose final byte is the last addressable
one, because it checked `offset + length` instead of the last byte at
`offset + length - 1`. The test asserting that the largest valid region
survives is what failed, and the implementation was corrected.

That the tests can fail was established by mutation. Eight mutations were
introduced in turn — removing the capability length check, letting notify share
the shorter length, removing the register range check, accepting an empty
region, removing the wrap check, reporting a multiplier for every kind, letting
an invalid capability end the search, and not counting a second match — and all
eight were caught.

`cargo test --package kernel --lib` passes 821 tests, `cargo fmt --all --check`
is clean, and `cargo clippy --package kernel --lib` reports nothing.
