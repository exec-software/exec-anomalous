---
title: "Pinned Linux Read-only Mapping"
date: 2026-11-21
tags: [linux, elf, loader, retained-source, mapping]
status: verified
domain: foundations
---

# Pinned Linux Read-only Mapping

[ADR 0121](../../docs/adr/0121-return-the-pinned-linux-read-only-mapping.md)
reuses the retained-mapping reply from `31c80bd`
and binds it to the current glibc 2.39-0ubuntu8.9 inputs from the previous
executable-mapping checkpoint. No interpreter, libc, or main executable
bytes changed. The current read-only extent is 79 pages.

The tenth lifetime answers the request
`mmap(0x1001b1000, 0x4f000, 1, 0x812, 3, 0x1b1000)` with the requested
base. It verifies the existing page tree and immutable source backing,
commits a fresh sealed reply, and changes only RAX. It preserves the old
execute epoch and the permissions of the entire composition. Five invalid
completion attempts are refused. The reply reports zero software table
writes and zero invalidations. Terminal retirement still withdraws the
mapping and restores its resources.

The next request is
`mmap(0x100200000, 0x6000, 3, 0x812, 3, 0x1ff000)` at `0x60025d2a` in
the unchanged interpreter. It receives no reply. The new lifetime records
14 requests and 13 returns. Its file-service watermark is 10, the
descriptor is 3 with generation 1, and the sequential offset is 832.

The next writable mapping differs from the historical fixture. Each
requested source page is one page earlier in the libc file than its
corresponding virtual offset. The historical writable fixture used equal
virtual and file offsets. The current pinned mapping needs the shifted
file bytes in private writable backing before it can resume. The sealed
libc snapshot differs by 10,267 bytes between the requested source pages
511–516 and the original destination backing for pages 512–517.

Evidence is retained under
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-readonly-mapping-2026-11-21`.

The loader and controlled executable-source proofs each pass QEMU TCG and
KVM at 96 and 320 MiB. Each profile uses byte-identical images across its
four boots. The independent audit checks all 1,396 serial records and
rejects 72 test corruptions. It rehashes all 780 frozen source files.
The guest verification has SHA-256
`8944e7a07ef3dd6481b9ec94446db2951a9311d44ceb29848d2a3d00718bb428`.

The emitted native veil's reachable stack depth is 3,680 of 8,192 bytes.
The independent reviewer checked all 70 reachable functions. The kernel
review resolves the ordinary formatter callbacks and records partial stack
totals for the retained-reply path. Exceptional formatting and remaining
control-flow assumptions limit whole-kernel coverage. The emitted review
has SHA-256
`7712f8079eed324a14881af65f82706270f4f4788726d5b43c3e58856899b20e`.

`make check` passes with 651 default and 747 all-feature kernel tests,
449 tooling tests, 97 combined-feature veil protocol tests, and strict
freestanding builds and lint. It rebuilds both guest proof images byte
for byte. The frozen source manifest has SHA-256
`f789b0b6cbc8ae540b8a17975cf89f2ddfcebdb6d18bf44423edc8ce3ce7829f`.

All 21 repository qualification jobs pass on their first attempt,
including the native program and manifest delivery checks. The standalone
tooling oracles accept all eight guest transcripts. The original checkout
matches the starting tracked and untracked snapshot. The qualification
summary has SHA-256
`6e42aaf66de1f83eea7143b139f0a0cad30ffb56758cee74756df29ed338445a`.
