# ADR 0199 — Stream the Threshold kernel through a fixed BIOS buffer

- Status — Accepted for the x86-64 BIOS frontend
- Date — 2026-12-21
- Extends — [ADR 0002](0002-threshold-owned-modular-boot.md), [ADR 0012](0012-prove-bounded-bootstrap-memory-ownership.md) and [ADR 0043](0043-prove-resident-mapping-activation.md)

## Context

The Antimatter continuation build filled the 384 KiB conventional-memory
staging area. Every additional page of file content required another
page below the EBDA, even though the kernel executes at 1 MiB and the
BIOS already reads at most 32 KiB per transfer. The native application
profiles also depend on a separate low supervisor mapping.

## Decision

Keep Threshold manifest version 1 and boot_omen version 2. The staging
field continues to name physical address 0x30000. Reuse the same 32 KiB
at that address for every BIOS transfer. Bound the kernel file at 4 MiB,
or 128 full transfers, within the existing 16 MiB disk. Retain the 64 MiB
linked-memory bound and all profile-specific mapping checks.

Complete E820 enumeration before the first high-memory write. Validate
the entire page-rounded destination under the kernel's usable-frame
rules. Require enabled volatile RAM for each frame, reject any
overlapping enabled reservation and stop on arithmetic overflow or a
gap. Leave allocation and final memory-map validation with the kernel.

After each successful read, check the sector count and A20. Use a
short protected-mode interval to copy only file bytes, restoring
real-mode segments before the next firmware call. Mask interrupts
during each transition. On the last transfer compute FNV-1a over the
assembled file at its execution address. A failed check stops before
display setup and entry. Zero the kernel's BSS separately after the
last firmware call.

The image builder and Antimatter preview also reject a native manifest
kernel whose file and BSS extend past the owned mapping at 0x200000.
Growing that mapping needs separate design and activation evidence.

## Consequences

The firmware transfer footprint is constant. A failed read can leave
an incomplete image in the validated destination. Threshold halts on
that path and never branches into the image. The checksum provides
accidental-corruption detection only. The machine still needs a
truthful BIOS memory map and functioning A20 control.

Each disk contains its own loader. Existing disks keep their original
limits. Rebuilding the disk together with its kernel selects the new
loader without changing the application ABI, guest storage or ELF
comparison workload. The [boot contract](../../specs/system/boot.md#bios-kernel-transfer)
describes the automated boundary check.
