---
title: "Pinned Linux Executable Mapping"
date: 2026-11-21
tags: [linux, elf, loader, retained-source, mapping]
status: verified
domain: foundations
---

# Pinned Linux Executable Mapping

[ADR 0120](../../docs/adr/0120-return-the-pinned-linux-executable-mapping.md)
reintegrates the retained-source execute adapter, the controlled caller,
and the ninth loader lifetime from the retained Linux branch through
`9fa8e2cabf1e57898633107552e18ee22e98b5a2`. The current native program
and manifest arena geometry, file source, and interpreter plans are
preserved. The userspace recognizer and host oracle use the current
393-page RX extent. The generic native decoder independently validates
contained aligned extents against initialized immutable backing.

The input remains the retained Ubuntu coreutils `/usr/bin/true`, glibc
interpreter, and `libc.so.6` from the previous regression. Libc is
2,129,424 bytes with SHA-256
`3a15d66867d83762c7f2f1e37359cb8f6c5743edb369c65285cb0b1c4f7498bf`.
The RX segment is backed by file page 40 through page 432. The first
read-only reservation spans 531 pages. A direct host trace using the
retained files exits zero and provides a reference for the mapping order.

In the new ninth lifetime, the guest loader makes request 12,
`mmap(0x100028000, 0x189000, 5, 0x812, 3, 0x28000)`.
The result equals the requested address. Only RAX changes in the saved
frame. All 393 selected leaves become read-only executable and retain
their original physical backing. The sampled pages before and after
the interval remain read-only and non-executable. The runtime verifies
the complete tree and the unchanged source bytes before admission and
before teardown. Six invalid execute attempts and a wrong completion
are refused before the valid reply.

The unchanged interpreter resumes to request 13,
`mmap(0x1001b1000, 0x4f000, 1, 0x812, 3, 0x1b1000)`. Both syscalls
execute at `0x60025d2a`, with return RIP `0x60025d2c`, in the
interpreter. Request 13 receives no reply. The file service remains at
watermark 10 and descriptor offset 832. All tasks and retained owners
retire with their resources restored. This Linux observation covers
interpreter resumption. The controlled caller supplies the separate
physical evidence for instruction fetch from RX, write faults, and NX
faults on both neighbours.

Evidence is retained under
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-executable-mapping-2026-11-21`.

## Guest qualification

The loader and controlled executable-source images each pass QEMU TCG
and KVM at 96 and 320 MiB. Each profile uses one byte-identical image
across its four runs. The loader proof verifies nine lifetimes and the
controlled proof verifies four per run. The independent audit checks
1,232 serial records and rejects 72 evidence mutations. Its SHA-256 is
`fa8851571639813309e20561a68d5aeda9cefe17a3885621b01cfa58bf3eb509`.

The emitted loader veil uses at most 3,552 bytes of its 8,192-byte stack
in the reviewed reachable control flow. The kernel review resolves
the ordinary formatting callbacks and the entry and TLS paths. It
retains exceptional panic formatting and scoped jump-table assumptions
as limits on a complete kernel stack bound. The revised review has SHA-256
`b8b120dd3e214814cefa1f9aca8a002f50c77a78174ae3a8a270c98156dc6939`.
VirtualBox's host driver requires permissions unavailable to this session.

## Repository checks

The initial repository check stopped at lint in a ported kernel file.
The fix groups attributes with their items and documents why the fault
profile can compile unused arena geometry. The two rebuilt boot disks,
kernel ELFs, source images, and payloads exactly match the audited bytes.
The file comparison and two source manifests are bound by SHA-256
`dd0d689153e6286aa377791dec0c0f315fc55a20b5a993f7abc5fc90eb162421`.

The fresh `make check` passes on the final 774 source files. It runs
651 default kernel tests, 747 all-feature kernel tests, and 442 tooling
tests, along with the freestanding builds and lint checks. The final
source manifest has SHA-256
`08b10bb413f0f5691b161eca61e0a9f130b540562f9981bc8bd5d77ef66b8462`.

The separate application CPU smoke twice refused this host's TCG
exception at 96 MiB. The trace reports a page fault at `0x40015f`
for the fixture's noncanonical address `0x0100000000000000`.
The fixture expects a general-protection fault there. A fresh build
of starting commit `5cb6382` reproduces the same exception and refusal.
The baseline receipt has SHA-256
`b6561a51b39409ec038f819383758bf80683c7326878b08f4a9892770c68f54d`.
The exact image from the new attempts passes all four fault classes
and cleanup under KVM at both memory sizes. The TCG attempts remain
failed evidence. The loader and controlled RX proofs pass under both
backends.

The completed run records 33 passing jobs, including the development
workspace, native program and manifest delivery, and the related Linux
and mapping smokes. The initial lint failure and the two TCG fixture
failures remain in the receipts. The qualification summary has SHA-256
`ad4495db7ac3f63d05990310dcff691573848ab40e687075fa7d2b2852fa0caf`.
The original checkout's tracked diff and untracked files match the
starting snapshot.
