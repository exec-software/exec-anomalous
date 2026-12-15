# Pinned Linux anonymous mapping — 2026-11-26

## Observed loader boundary

The isolated checkout started at `efaaa09e4f7ef14933128a52069afd76441e17b3`.
The pinned `true`, glibc interpreter, and libc inputs were reused byte
for byte. The existing eleven Linux lifetimes are followed by a
twelfth that answers the interpreter's request 15.
[ADR 0125](../../docs/adr/0125-return-the-pinned-linux-anonymous-mapping.md)
records the native completion and userspace policy.

The loader issues `mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)`
from `0x60025d2a`. The kernel returns `0x100206000` with only RAX
changed. The unchanged interpreter resumes and issues `close(3)`
from `0x60025a29` as sequence 16. The veil records that invocation with all
six register values and retires with the descriptor still open at offset
832 and the file transaction watermark at 10. The caller receives fifteen
replies and leaves sequence 16 pending. Main `true` entry and exit remain open.

## Ownership and transport

Native operation 34 copies and validates a distinct 96-byte request.
Seven stage attempts include six refusals for malformed metadata, stale
sequence, bad copy ranges, and duplicate staging. The three rejected
completion attempts check an absent stage, a mismatched base, and a replay
after the successful reply. The veil verifies and clears its scratch.

The requested 52,624 bytes round to 53,248 bytes. The thirteen fresh RW/NX
pages replace two original RO/NX leaves and populate eleven absent entries.
The native owner verifies every fresh byte including the last 624 bytes
of the rounded extent. It compares the exact 24,576-byte snapshot of the
six prior initialized writable pages before publication and again before
return admission. It also retains and checks the immutable file source,
old destination backing, and prior executable mapping.

The original destination's FNV-64 remains `11346032916654299908` across the
reply. At the next invocation it is `14959870087182530597`, after further
caller writes to the earlier writable interval. The owner checks the
immutable intervals exactly through retirement. It withdraws and invalidates
the installed edge before scrubbing candidate tables and reclaiming both
new data leases. The surviving peer and the allocator, task, circle, CPU,
and TLS checks complete.

## Build and stack evidence

The first release link exceeded the veil's 32 KiB executable limit.
The first linker map measured 35,929 bytes. Sharing mapping staging and
repeated report checks brought the measured payload to 31,425 bytes. The
eight-page RX, writable data, and stack layout stay fixed. The exact emitted
native maximum stack depth is 5,160 of 8,192 bytes. The selected kernel
paths, including the sealed completion, fit their assigned stack budgets.
The kernel audit covers resolved paths and records the unresolved formatter
and stack-domain edges.

The run directory is
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-zero-reply-2026-11-26`.
It retains the initial link failure, packaged fixtures, source manifest,
exact emitted review, and emulator transcripts.

All 477 xtask tests, 150 protocol tests, focused host zero-backed tests,
and strict lint checks passed. A later host-only lint correction changes
one verifier loop. The three boot images, three kernel ELFs, and all
packaged proof inputs rebuild byte for byte after that correction.

The controlled zero and writable kernels have identical executable
sections and load layouts to the prior checkpoint. The loaded byte
differences are panic source-line metadata, and the corresponding boot
checksums change. The captures use the rebuilt images.

## Guest qualification

All twelve independent guest boots completed across the Linux loader,
controlled writable, and controlled zero-backed profiles, each at 96
and 320 MiB under TCG and KVM. All four loader captures record the same
unanswered `close(3)`, and all twelve captures pass the repository
transcript verifiers. The preceding eleven loader lifetimes remain part of
every Linux boot.

The VirtualBox device refused access for the current account. The guest
matrix uses QEMU with TCG and KVM.

## Checkpoint

All 22 repository checks passed, including the required smoke targets,
the normal-profile exclusion check, and `make linux-loader-entry-smoke`.
The direct loader target booted and verified both RAM sizes. The final
audit checks the 816-file source freeze, fixture hashes, twelve guest
captures, emitted stack evidence, and the original checkout's state.
The local result is `qualification/committed-local-checkpoint.json`
in the run directory.
