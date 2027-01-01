# 0402 Read PCIe resources without resizing

## Problem

ADR 0390 sizes non-display functions with mechanism one. That mechanism stops
at 256 bytes. A Radeon may already have an aperture large enough for all
visible memory, but the kernel cannot observe its Resizable BAR capability
there. A conventional MSI-X list entry alone also says nothing about where
the table and pending array end.

## Decision

Borrow a read-only supervisor UC page for one type-zero function during the
exclusive bus-zero scan. Require a single complete MCFG description, the q35
host identity and the enabled 256 MiB PCIEXBAR at the same base. Compare
the identity and capability links with the conventional scan. Take two
matching observations and recheck decode and identity after withdrawal.

Walk at most 64 PCIe headers, stopping on cycles, malformed offsets and
unknown ReBAR formats. Check the entire capability against the nearest
following header, including in an unordered list. For each BAR report the
28-bit supported bitmap, current size encoding and independent measured
length. Bit n represents 2^(20+n) bytes. A display has no sizing write and
therefore zero measured bytes even with a valid programming observation.
This alone cannot approve the Vesper Radeon resource plan.

For MSI-X compare both extents against assigned BARs. Include the last pending
bit array word, reject aliases and report enable and mask state. An unmeasured
display table remains unavailable independently of ReBAR. No vector is
programmed. No application receives a selector, mapping or resize command.
The existing Rust image runner owns the QEMU transcript checks. This extends
its discovery contract without adding a second privileged test launcher.

## Tradeoffs

Only the emulated q35 root aperture is admitted. Firmware ownership, bridge
windows, a device stop protocol, reallocation, rollback, readback and
independent access to every scanout consumer are still required for a
live resize. The q35 fixtures contain no Radeon. A tested register decoder
does not qualify an AMD host bridge.

## Verification

Run `cargo test -p kernel --lib pcie::`, `cargo test -p xtask pcie_smoke`
and `make platform-probe-smoke`. The E1000e has five vectors and two extended
headers. Modern Virtio functions have separate vector counts. An absent PAT
must refuse ECAM, and the virtual display must never supply a sized table.

Register references include the [q35 host bridge](https://github.com/qemu/qemu/blob/v8.2.2/include/hw/pci-host/q35.h)
and the [PCI register definitions](https://github.com/torvalds/linux/blob/master/include/uapi/linux/pci_regs.h).
