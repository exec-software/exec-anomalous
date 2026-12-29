# ADR 0291 — Agree a feature set with a real device

- Status: Accepted; the device is agreed with and not put to use
- Date: 2026-12-29
- Follows: [ADR 0287](0287-drive-the-virtio-initialization-handshake.md),
  [ADR 0290](0290-probe-a-virtio-network-function-in-a-booted-kernel.md)

## Context

ADR 0287 decided the handshake against a device that records what it was asked
to do. ADR 0290 found a real device and described it. Between them sits the
thing neither did: reading and writing the device's own registers, which needs
a pointer to a physical address and a decision about what that pointer is
allowed to be.

## Decision

Add `device_memory`, which admits a region only when every byte of it is
identity-mapped, and reach the common configuration structure through it to run
the handshake.

**Reachability is decided once, when a window is made.** A measured region is a
physical address, and the only addresses this kernel can form a pointer to
without building a mapping are those the boot loader identity-mapped. A region
extending past that limit is refused rather than truncated, because half a
structure is not a structure. A 64-bit base register can name an address above
the limit, so this is a real case and not a formality.

**Every access is bounded and aligned.** The bound is the region's own length.
The alignment is checked against the *address*, not the offset, because it is
the address the processor splits: a four-byte access that is not four-byte
aligned becomes two bus operations, which a device is entitled to treat as two
accesses to different registers.

**Every access is volatile.** The whole purpose of a read or write here is its
effect on a device, so the compiler must not merge, reorder or drop one.

**Memory decoding is switched on when the firmware left it off.** A device that
does not answer for its own registers cannot be driven at all: every read
returns all ones. That is the entire escalation — decoding lets the processor
reach the device, and nothing else.

**Bus mastering is never set, and is reported.** It is the bit that would let
the device reach host memory, and nothing here needs it while no queue exists.
Reporting it in the record makes the claim checkable from a transcript instead
of resting on a comment, and the smoke test refuses a record that says it is on.

**The handshake stops short of DRIVER_OK**, as ADR 0287 decided, so the device
is left agreed with rather than in use.

## Tradeoffs

**This kernel cannot choose a caching attribute.** Its page tables carry no
cache-control bits at all: no PCD, no PWT, no PAT use, and nothing sets memory
type ranges. A device region is therefore reached through whatever attribute
the firmware's ranges give it. On a PC those mark the region that PCI decodes
into as uncacheable, and an uncacheable range wins over a cacheable page table
entry, so the accesses reach the device. **That is a property of the platform,
not of anything decided here.** It holds on the machine this was verified on and
on any firmware that follows the same convention; it is not a guarantee this
kernel makes, and a platform that left the range cacheable would break these
accesses in a way no test here would detect. Giving the kernel its own
attribute control is the work this record defers, and it is the right fix.

Only one device is brought up, and it is brought up during boot, in a probe
selected by a feature. Nothing retains the window, so nothing can use the
device afterwards. That is deliberate while the queues do not exist, but it
means this proves the sequence rather than delivering a driver.

The window may be made over host memory in test builds, which is the only thing
permitted to bypass the reachability check. It exists so the register offsets
can be checked against the layout the specification fixes, which is worth more
than keeping the bypass out.

## Verification

Booted with `virtio-net-pci`, the kernel reported:

```
"handshake_refusal":"","agreed_features":4294967328,"status":11,
"bus_master_on":false,"decode_enabled_here":false
```

`4294967328` is `0x1_0000_0020`: feature bit 32 and the MAC feature. Agreeing
one bit from each half is what shows both halves of the feature register were
selected, read and written, rather than one half being read twice. `11` is
`0xb`: acknowledge, driver and features_ok, with DRIVER_OK clear and FAILED
clear. The firmware had already enabled decoding, so the probe did not have to.

The host tests check what the smoke test cannot: that the register offsets
match the specification, written against a structure in host memory and
asserting that writing the one-byte status does not disturb its neighbours;
that an access which cannot be performed reports the device as failed rather
than returning a status that was never read; that reachability refuses a region
above the identity map, one ending past it, an empty one and one that wraps;
and that alignment is measured from the address, with a case that would be
decided the wrong way round by checking the offset instead.

That the smoke test can fail was established on its most important assertion.
Making the probe call `ready` after negotiating left the device at status
`0xf`, and the verification refused it: *set driver_ok at status 0xf, claiming
the driver was ready before any queue existed*. Removing the device entirely was
already shown to be refused in ADR 0290.

`cargo test --package kernel --lib` passes 869 tests. `cargo fmt --all
--check`, `cargo clippy --package kernel --lib` and `cargo clippy --package
xtask` are clean, the target builds warning-free with and without the feature,
and the four djinn suites pass.
