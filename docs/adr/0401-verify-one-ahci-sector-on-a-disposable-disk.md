# 0401 Verify one AHCI sector on a disposable disk

## Status

Proposed for the q35 kernel diagnostic. Extends
[0400](0400-fence-dma-ownership-through-ahci-recovery.md).
The [native durable document](../../specs/system/native-storage-device.md)
continues to use its own ATA PIO path.

## Problem

An empty receive engine proves neither command execution nor the arrival
of data. A SATA link alone cannot identify the intended disk. In the
[QEMU 8.2.2 ICH9 implementation](https://github.com/qemu/qemu/blob/v8.2.2/hw/ide/ahci.c)
clearing ST also clears PxCI. Looking for a free slot after requesting
a stop could turn a lost result into an apparent completion. Reusing a
command page in that state could corrupt its next owner.

## Decision

Keep the command engine inside the existing privileged, one-shot
`dma_recovery_test` image. The [AHCI 1.3.1](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/serial-ata-ahci-spec-rev1-3-1.pdf)
port and command structures belong to the kernel. The existing Rust image
runner holds the emulator lifecycle, temporary disk and transcript checks.
There is no application command or general block API.

The exact fw_cfg item `opt/anomalous/dma-recovery` selects one experiment.
`ich9-empty-v1` remains the original empty-port test.
`ich9-read1-v1` selects a read. `ich9-lost1-v1` deliberately consumes no
completion observations after issuing the read. This host selection is
only for an isolated, trusted emulator.

1. Boot explicitly from the onboard controller. Only for disk fixtures,
   attach a fresh exclusive 2 MiB raw file with a deterministic sector
   at LBA 7 to port zero on the second ICH9 at `00:05.0`. The runner
   accepts no external media argument and uses QEMU snapshot overlays.
2. Require the same isolated q35 profile, BAR, UC mapping and existing
   PCI permissions as 0400. SeaBIOS leaves the idle ATA port running.
   Check the ATA signature, live link, ready task file, clear status,
   empty slots, disabled interrupts, five empty stopped neighbors and
   firmware pointers outside the grant window. Stop ST and wait for CR
   to clear before stopping FRE and waiting for FR to clear.
3. Use a single bound frame for a 1 KiB command list, receive area,
   command table, one PRD and a guarded 512-byte transfer. Checked
   aligned word operations require an unbound, CPU-owned grant.
   No pointer or mutable slice escapes. Program only the stopped
   port. Revalidate all six layouts at each engine handoff.
4. Issue IDENTIFY DEVICE in slot zero. Observe PxCI clear, matching
   completion indications and clean task status **before** stopping.
   Acknowledge only those indications. Stop both engines in order,
   restore and verify both firmware addresses, and leave the engines
   stopped. Only then unbind. Check the byte count, command fields,
   returned D2H FIS and guards. Require the configured serial, DMA and
   LBA48 support, 4,096 sectors and 512-byte geometry as reported by the
   [emulated ATA device](https://github.com/qemu/qemu/blob/v8.2.2/hw/ide/core.c).
5. Clear and verify the whole page, prepare one READ DMA EXT for LBA 7,
   and repeat the protocol. Compare all 512 bytes. Release only after
   verified scrubbing and require exact frame accounting. Unmap the ABAR
   on every mapped exit.

A transition gets up to 4,096 polls and a command gets up to 65,536.
These bound work, without assigning a wall-clock hardware deadline.
An unconfirmed issue permits no stop write, payload access, retry or
release. The kernel checks that the frame remains charged and bound
until this VM exits. An unobserved IDENTIFY has its own reason so it
cannot satisfy the lost-read control. Post-completion data failures are
reported after detachment and scrub.

## Tradeoffs

This deliberately narrow profile permits a real transfer without a write
command or an arbitrary device selector. It assumes coherent x86 RAM,
one executing BSP, no hotplug, a trusted emulator and a precise SeaBIOS
layout. It offers no IOMMU confinement, controller reset, durable writes,
queueing, production filesystem service or physical hardware qualification.
The structural checks establish receipt of these test observations only.
A reported result grants no authority to use a disk.

## Verification

Run `cargo test -p kernel --lib --features dma_recovery_test`,
`cargo test -p xtask dma_recovery_smoke` and `make dma-recovery-smoke`.
The original five boots remain. Four additional boots must produce
exactly one of the following outcomes each, with the original onboard
controller report and successful boot completion.

| Provision | Required observation |
| --- | --- |
| Matching disk and pattern | `platform.dma.read` with the full verified transfer and cleanup |
| Different serial | `disk_identity` before the sector request |
| Last byte changed | `sector_mismatch` |
| Read observation withheld | `outcome_unknown` with the frame retained |

Host models separately check a stuck slot, error indications, a changed
upper address, false completion with no bytes, malformed geometry, altered
command fields and a guard change. Ordinary images must exclude the
diagnostic code, fixture serial and opt-in values.
