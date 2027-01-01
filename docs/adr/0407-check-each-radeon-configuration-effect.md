# 0407 Check each Radeon configuration effect

## Status

Proposed for the x86-64 PCI owner. The only endpoint implementation is
a register image in host tests and the opt-in q35 proof. A physical device
cannot enter this path.

## Problem

The [bridge ledger](0406-hold-radeon-apertures-through-recovery.md) and
Ny policy agree on the desired BAR0 assignment. Getting there involves
distinct command, address, size and resource updates. Even a single
address may require two writes. A device can ignore a write or lose
a reply after accepting it. An unchecked command dword can also clear
unrelated PCI status bits.

## Decision

Keep [the configuration adapter](../../kernel/src/arch/x86_64/pci/aperture/configuration.rs)
inside the privileged PCI owner. It implements the existing device owner
contract. Neither the Ny entry nor Dimension receives a raw write interface.

1. Consume the endpoint's own pending authorization. Require the same
   parent, function, incarnation, generation, request, exclusion guards,
   assigned span and seal state at each comparison. The parent retains
   both reservations until the receipt and final sample agree.
2. Drain earlier effects. Compare two bounded configuration samples and
   recheck the independent resource owner. Match the 8060S binding and
   its 64-bit prefetchable BAR0. This transaction profile requires an
   Express capability version 2 endpoint of type 0 on the first sample
   and binds the whole Express header on every subsequent sample.
   Reject stable but unsupported versions and bridge types before any
   effect. Apply the [discovery rules](0402-read-pcie-resources-without-resizing.md)
   for aligned links, nearest following header and version-one size
   encodings. The narrower transaction profile admits BAR0 and an
   optional BAR2 in either order. Pin the links, other BARs, support
   masks, sibling control and BAR0 control offset throughout the lease.
   Only the current size field of the BAR0 control may change.
3. Compare the complete expected snapshot under the same exclusion
   immediately before each effect, including a command change. Toggle
   only memory decode through a 16-bit command access. With decode off,
   move the address at the smaller alignment. For growth, change the
   necessary address halves before increasing size. For restoration,
   shrink first. Read back each effect before advancing. Update the
   independent assignment only after exact hardware readback. Require
   matching address, encoding and assignment to re-enable decode.
4. Stop on a lost acknowledgement. A fresh drained observation can
   support recovery under the existing ledger rules. A known no-op
   also permits recovery. A missing fence, unstable sample, contradictory
   completed write or changed binding retires the adapter. A torn
   address outside the two recognized states, a lost recovery result or
   an uncertain seal leaves both reservations held. No retry can turn a
   quarantined claim into a new transaction.

## Tradeoffs

Repeated configuration reads and a fixed-size snapshot add cost during
a rare, exclusive operation. This adapter assumes the caller owns an
independently verified complete resource map. The programmed encoding
cannot establish the assigned length. The bridge must still supply
collision checks for all other devices and resources.

The simulated order exercises recovery between individual effects.
Physical use still requires qualified device-specific sequencing, a
serialized configuration mechanism, bounded completion fences, verified
display and DMA quiescence, exclusion of clients, independent recovery
scanout and an owner that retains quarantine across resets. The standard
boot path has no physical write implementation or new application capability.

## Verification

Run `cargo test -p kernel --lib --features radeon_owner_test pci::aperture::configuration`.
The [register tests](../../kernel/src/arch/x86_64/pci/aperture/configuration/tests.rs)
cover status preservation, both entry orders, two-half relocation, growth
in place, malformed links and controls, stale grants, faults between
writes, lost results during rollback and contradictory readback. Even
after apparent restoration, a missing or contradictory receipt, seal,
generation or final resource sample keeps both reservations charged.
For growth in place only the extension becomes available after a verified
rollback. A repeated receipt cannot clear quarantine.

Run `NIL_SDK=/absolute/sdk make radeon-owner-smoke` with the prerequisites
in ADR 0406. Require the seven existing policy scenarios plus three
register scenarios in the same ten-case simulated event. Relocation
commits after six effects. Loss of the size acknowledgement restores the
original assignment after seven. An unavailable drain following the
second effect quarantines both spans and leaves a fresh approval untouched.
The event must report `hardware_access: false`.
