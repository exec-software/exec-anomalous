# 0400 Fence DMA ownership through AHCI recovery

## Status

Proposed for the x86-64 q35 diagnostic. Revises [0394](0394-admit-device-initiated-memory-access.md)
and uses the PCI and memory type checks from [0397](0397-probe-storage-and-virtio-without-activation.md).

## Problem

The original allocator accepted a clearing callback that always returned
success and derived a virtual address without installing a corresponding
mapping. It could select frames outside the window and abandon the lease.
Its mutable slices could outlive a device handoff. Returning a frame on a
timeout could then let a controller write into a different owner's memory.

A q35 boot also leaves nonzero firmware buffer addresses on empty ports.
An empty link, a stop write and an idle receive engine are three distinct
observations. None by itself proves a page is ready for reuse.

## Decision

Use the physical ledger for every transition. Search only whole pages inside
the requested range with absolute alignment. Skip address zero. The proof
uses coherent, identity-mapped WB RAM from 1 MiB up to 128 MiB, subject to
the existing boot reservations. Clear and verify every word before issuing a
grant and before returning it. An unbound grant permits checked CPU operations.
Binding it blocks CPU access and release, including through another allocator.
The grant has no slice conversion. Only the controller owner can justify the
unsafe unbind after detachment. A failed scrub leaves the lease owned.

Run the experiment in a separate feature image. The BSP masks interrupts
for the whole report. Require a unique bounded QEMU
[fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html) item
`opt/anomalous/dma-recovery` with the exact value `ich9-empty-v1`.
This selects a trusted test setup. It does not authenticate firmware or
grant a program access to a device.

1. Require the six-function q35 fixture, the measured second ICH9 at
   `00:05.0`, and a distinct onboard controller at `00:1f.2`. Recheck
   identity, decoded BAR and existing PCI command bits. Never enable bus
   mastering. Borrow a supervisor-only, NX, uncached ABAR page.
2. Confirm AHCI mode, revision, port mask, no pending work or interrupts,
   and six empty, stopped ports. Keep every command list and receive address.
   Decline a grant overlapping any of them. Bind one page before replacing
   the port-zero receive address. Check the write and then set only FRE.
   Require a readback of FR with ST and CR clear.
3. Verify the ledger refuses release while running. Clear FRE and deliberately
   omit the first stop observation. Check again that the exact lease remains
   bound and charged. This is a lost confirmation test. An emulator can have
   stopped synchronously.
4. Retry against the same device and address. Allow at most 4,096 polls
   per transition. Require FRE, FR, ST and CR clear, recheck the complete
   layout, restore the inert firmware address and verify detachment before
   CPU access. Write a nonzero pattern, verify it, then release with a
   verified zero scrub. Require exact ledger accounting and withdraw the
   temporary MMIO leaf on every mapped return path.

If the stop or restoration remains uncertain, keep the lease bound for the
rest of this boot. The diagnostic is one-shot. A fresh owner must never
infer completion from a timeout. It issues no commands, resets no controllers
and never programs the boot disk. The persistent intermediate page tables
are outside the grant accounting baseline as described in ADR 0397.

The register sequence follows [AHCI 1.3.1 §10.3.2](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/serial-ata-ahci-spec-rev1-3-1.pdf)
and targets the [QEMU 8.2.2 receive engine](https://github.com/qemu/qemu/blob/v8.2.2/hw/ide/ahci.c).
The existing Rust image runner owns QEMU lifetime, boot transcript and
normal-image exclusion. No new service or application interface is involved.

## Tradeoffs

A software allocation window limits the frames the kernel offers. Without
IOMMU translation it cannot confine a misbehaving bus master. This fixture
assumes a trusted emulator, no hotplug, a sole executing BSP and no competing
driver. It accepts a narrow firmware layout. It does not qualify physical
hardware, the arrival of a FIS, command completion, disk reads, disk writes,
controller reset or recovery from a failed machine. The poll limit bounds
work without claiming a hardware timeout in milliseconds.

Virtio PCI discovery stays available. Its dormant ring allocator refuses
publication until a transport owner implements binding, completion and
acknowledged reset. No Ny application can request a physical address.

## Verification

Run `cargo test -p kernel --lib --features dma_recovery_test`,
`cargo test -p xtask dma_recovery_smoke`, `make dma-recovery-smoke` and
`make platform-probe-smoke`. The first boot must observe the complete recovery
record. An empty optical drive with a live link, missing controller, missing
PAT and absent opt-in must each give their own refusal. All five boots must
preserve the ordinary boot-controller observations and finish normally.

Host tests cover bounded search, foreign grants, failed clears, stale handles,
firmware selector aliases, delayed or lost transitions, unsolicited changes to
the command engine and replacement addresses. An unconfirmed final stop must
exclude the old page from subsequent allocations.
