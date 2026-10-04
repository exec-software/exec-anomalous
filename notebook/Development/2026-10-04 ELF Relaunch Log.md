# ELF editor replacement — 2026-10-04

## Scope and starting point

Work starts from `b79e9c6de9cdc2f037ef744097979c47ddf5d5ea`, the qualified
native editor replacement checkpoint. The next comparison keeps the same
native client, document protocol, `ANDS` startup descriptor and `int 0xf4`
personality while admitting its spans through the existing userspace ELF
loader. ELF describes the executable container; this does not add Linux
compatibility or a full Antimatter/Electron port.

The selected three cases preserve the same RAM document service across an
editor's clean exit, a fault before a queued save is delivered, and a fault
after a save commits but before its reply is consumed. Both loading routes
must independently match the native expected bytes, versions, document packets,
surfaces, lifecycle checks and final pixels. Persistence remains limited to the
same live service.

## Implementation and qualification in progress

The profile uses the existing narrow zero-tail representation: preserve the
full inspected client, compact only the verified zero RW file tail, and compare
the entire reconstructed virtual image. Loader bounds, ELF parser and inert
96-byte plan remain unchanged. Loader owners retire before application owners
are allocated. Route-specific spans must also populate every failed, cancelled
and successful replacement attempt.

The planned oracle has 222 records, with 48 surface checkpoints and 138
document packets. Each scenario runs first through native spans and then ELF
spans. Agreement between the routes alone does not establish correctness.

All eight focused jobs passed: the fourteen new artifact/oracle/selection tests,
the preceding native oracle tests, tooling lint and inspection, 491 kernel host
tests, feature/workspace lint and the linked image build. The full client ELF
is byte-identical to the qualified native client. This is a focused checkpoint;
the first TCG/Intel and KVM/AMD runs also passed at 96/320 MiB with separate
matching captures. Final qualification is pending. It will include the preceding 50-job matrix,
new TCG and KVM comparisons at 96 MiB and 320 MiB with captures, exact emitted
artifact reviews, source freeze verification and two development-image
restorations. Counts and outcomes below will be recorded only after the final
unchanged source has passed.

## Resource limits and evidence

The initial host had approximately 21.52 GiB available memory and no recorded
OOM kills. The parent serializes all builds and VM runs, using two compiler
jobs, one test thread and `make -j1`. Each scope uses `MemoryHigh=4G`,
`MemoryMax=6G` and `MemorySwapMax=512M`. A two-second monitor stops work on a
new OOM event or less than 4 GiB host available memory; host-wide swap and scope
swap measurements remain separate.

VirtualBox 7.2.6 is installed, but `/dev/vboxdrv` is root-owned with mode `0600`
and this account lacks read/write access. No VirtualBox run is claimed.

Evidence is retained under
`/home/nathan/Documents/Codex/2026-10-03/let/work/elf-relaunch/`, including the
initial Git source snapshot, environment and development image hashes.
