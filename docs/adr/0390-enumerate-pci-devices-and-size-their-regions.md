# ADR 0390 — Enumerate PCI devices and size their regions

Accepted on 2026-12-30 for QEMU q35. Real hardware is unqualified; see the
limits at the end.

## Context

Anomalous has no driver framework. The
[driver inventory](../../notebook/Development/2026-12-30%20Driver%20Inventory.md)
records the audit. Every device path in the tree is a feature-private proof.
[`display_pci.rs`](../../kernel/src/arch/x86_64/display_pci.rs) reads five
fixed offsets of class-03 functions and deliberately exposes no base address
register, per [ADR 0231](0231-separate-display-discovery-from-composition.md).
[ADR 0063](0063-prove-native-durable-document-storage.md) scopes general PCI
discovery out of the storage proof by name.

A driver for any PCI device needs three things this tree cannot supply: the
device's registers, which live behind a base address register; the device's
feature negotiation surface, which for virtio lives entirely in the PCI
capability list; and a bounded description of both that a privileged grant can
later carry to an unprivileged familiar.

This record establishes the first of those as a general mechanism. It is the
enumeration and measurement half only. Mapping, device-initiated memory access
and interrupt routing are separate boundaries with their own records.

## Decision

Add `kernel::arch::x86_64::pci`, a bounded enumerator over segment zero that
produces, for each present function, a fixed-size description containing its
address, identity, class, header type, each implemented base address region's
base and length, and the offsets of its capabilities.

The enumerator performs **configuration writes**, which no existing code does.
Sizing a base address register requires writing all ones and reading back the
implemented bits. This is the reason the mechanism needs a record of its own:
it is the first code permitted to modify PCI configuration state.

### Sizing protocol

For each base address register, with interrupts masked and the command
register's memory and I/O decode bits cleared for the duration:

1. Save the original value.
2. Write `0xffffffff`.
3. Read back. The length is the complement of the masked value plus one.
4. Restore the original value.
5. Restore the command register.

Decode must be disabled across the write. A device whose decode is left
enabled while its base address register reads all ones responds at an
arbitrary address, which on a device the firmware is still using — the boot
framebuffer above all — can remove the console. The enumerator therefore
declines to size **the whole display class**. That is deliberately wider than
the inherited framebuffer's own function: the tree cannot yet establish which
adapter drives scanout, as ADR 0231 records, so the conservative class rule is
the only one checkable by inspection. A declined function reports the
firmware's bases with zero lengths, distinguished by an explicit state rather
than by an absent region.

Only the low half of the command dword is written. Its upper half is the
status register, whose error bits are write-1-to-clear, so disabling decode
must not write the value it just read back or it silently clears a bit the
firmware set.

A 64-bit memory region consumes the following register and is sized as one
64-bit quantity. A region is recorded as unimplemented when it is an I/O
region, when every writable bit reads back zero, when its length is zero or
not a power of two, when its base is not naturally aligned to its length, or
when its base is at or above the 52-bit architectural ceiling on an x86-64
physical address. The last two rules are what reject a device that stopped
responding mid-measurement and returned all ones for the upper register; such
a base can still be aligned to the length it claims, so the alignment rule
alone does not cover it.

### Capability traversal

A function whose status register reports the capability list walks the chain
from offset `0x34`. Traversal rejects an offset below `0x40`, rejects an
unaligned offset, rejects a repeated offset, and is bounded to 48 entries, so
a malformed or hostile chain terminates. Each capability's identifier and
offset are recorded; capability contents are not interpreted here.

The count bound is defensive rather than load-bearing. Dword-aligned offsets
from `0x40` to `0xfc` are exactly 48 in number, so a chain with a forty-ninth
entry must repeat an offset and the loop guard fires first. The bound is kept
because it is what preserves termination if the alignment rule or the
addressed space ever widens. The implementation reports why a chain stopped,
so a caller never mistakes a truncated list for a complete one — which matters
for virtio, where a missing capability and an unreadable one differ.

### Boundaries

The enumerator is a kernel-private mechanism. It publishes no rite, no
Dimension declaration and no grant. It does not bind a driver to a device, map
a region, enable bus mastering, write a command register except to disable and
restore decode while sizing, touch an expansion ROM, enumerate a segment other
than zero, or run on more than the boot processor.

Configuration access uses the `0xcf8` and `0xcfc` port pair with interrupts
masked, matching the existing display probe. ADR 0231 notes that this
mechanism requires exclusive access to the selector and must be revisited
before a second user or a second processor. This record adds that second user.
The two are serialized by a single kernel-wide claim taken for the whole of
enumeration, which runs once during boot before any other processor starts.
Memory-mapped configuration access through the ACPI MCFG table is the correct
long-term answer and belongs to ADR 0391.

## Consequences

The existing display probe keeps its contract unchanged. Its six-word output
and its state encoding are consumed by Vesper Radeon and by the Uniscreen
image builder, and are not disturbed. The probe becomes a narrow consumer of
the general enumerator in a later change, once the enumerator is qualified; it
is not rewritten here.

This record does not make any new device usable. It produces a description and
nothing more. A driver still cannot reach a device until the mapping authority,
the DMA authority and APIC-routed interrupts exist. Those are ADRs 0392
through 0394. Treating an enumerated device as an available device would be a
compatibility claim without measurement, which this project does not accept.

Device descriptions are information, never authority, on the same principle
ADR 0063 applies to descriptor bytes and disk metadata. A later grant must
bind a region to an admitted task and generation, and must be revocable.

The sizing protocol is the one genuinely dangerous operation added here. The
framebuffer exclusion is a correctness requirement, not a precaution, and is
the first thing to verify on a change to this code.

## Verification

Twenty-one host fixtures drive the enumerator through a mock configuration
space that models the sizing protocol: writing all ones to a register makes it
read back that register's implemented-bit mask. `kernel` sets
`[lib] test = false`, so these compile only under `cargo test -p kernel --lib`;
neither `cargo check --tests` nor `cargo check --all-targets` builds them, and
a green run of either is not coverage on this crate.

Covered: an absent bus read once per slot; a single-function header hiding the
other seven; a multifunction header describing only its present functions; a
32-bit region; a 64-bit region spanning two registers, with the upper register
not reported as a region of its own; a bridge exposing two regions and an
unknown header type exposing none; an I/O region, an unimplemented register, a
non-power-of-two length, an unaligned base and a base past the physical
ceiling, each absent; a declined display function keeping its firmware bases
with no register and no command write; a capability chain that terminates; one
filling every legal offset; one that loops; one that points at itself; an
offset inside the predefined header; an unaligned offset; a function with the
pointer set but the status bit clear; and a function that changes identity
mid-read, discarded with decode restored and no register left all ones.

Two of these assert the properties that make the mechanism safe rather than
merely correct, and are the first things to re-check on any change: that a
display function is never written to at all, and that every path — including
the discard path for an unstable function — restores both the original
register and the low half of the original command register.

In QEMU, enumeration must find the q35 host bridge, the ICH9 AHCI controller
and the VGA device, and must report the AHCI controller's ABAR with the length
QEMU assigns. With `-device virtio-blk-pci`, it must report that device's
virtio capabilities, which is the result that matters for ADR 0395. The
existing `make uniscreen-smoke` single-adapter and dual-adapter runs must
still report the same adapter name and keep the inherited framebuffer.

### The consumer

`arch::x86_64::platform_probe`, behind the `platform_probe` feature, runs this
enumerator and ADR 0391's reader once after interrupts are up and writes what
they found as structured events. It is a diagnostic, not a driver: it enables
nothing, routes nothing and retains nothing. It is feature-gated because
sizing writes configuration state, which no ordinary boot should do, so the
normal image carries none of it. `make platform-probe-smoke` builds that image
and checks the transcript.

### Measured on QEMU q35

Under QEMU 8.2.2 with `-machine q35 -smp 2` and two standalone virtio devices,
the pass reported 8 functions: 7 measured, 1 declined, no malformed chain and
nothing unstable. Confirmed in full:

| Function | Reported |
| --- | --- |
| `8086:29c0` q35 host bridge | class 6, measured |
| `1234:1111` QEMU VGA | class 3, **declined**, regions reporting the firmware's bases at `0xfd000000` and `0xfeb90000` with no length and no register written |
| `8086:2922` ICH9 AHCI | class 1, ABAR sized at region 5, `0xfeb02000`, 4096 bytes |
| `1af4:1005`, `1af4:1002` virtio | vendor-specific capability `0x09` at offset `0x84`, chains complete, a 64-bit prefetchable 16 KiB region each |
| `8086:2918` LPC, `8086:2930` SMBus | measured, header type `0x80` |

The ABAR length is the sizing protocol's own result, not an assumption, and
the virtio capability is the one ADR 0395 reads. The declined VGA function is
the safety property: the inherited framebuffer was never written to and the
console survived the pass, which `platform.probe.end` with `completed:true`
and the subsequent boot events confirm. The runner pins each of these values.

### Limits

Only QEMU. No physical machine has run this, and physical firmware is where a
non-power-of-two length, an unaligned base or a device that stops responding
mid-measurement would actually appear. The 64-bit sizing path ran against two
virtio devices; a device with a 64-bit BAR in the last register slot, which
this code refuses, has no live coverage. Bus mastering, expansion ROMs,
segments other than zero and configuration access from a second processor
remain out of scope and untouched.
