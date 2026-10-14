---
title: "Runtime Mapping Transactions Log"
date: 2026-10-13
tags: [kernel, memory, ownership, linux, elf]
status: in-progress
---

# Runtime Mapping Transactions Log

## Scope

Starting checkpoint: `7feb644b655de890fffa70ae12035afd18754fe3`, clean and
synchronized with `origin/main`. The next observed Linux request is the libc
mapping retained under ADR 0089. This increment implements the retained kernel
transaction prerequisite under
[ADR 0090](../../docs/adr/0090-retain-runtime-mapping-transactions.md).
It does not answer that guest request yet.

The existing allocator borrow encloses guest execution, and committed launch
mapping access expressly excludes rebuilding or modifying payloads. Review
selected a separate isolated owner with real leases and explicit publication
and withdrawal states. Connecting it to the live caller also requires combined
root, copy, circle and cleanup invariants; changing only a capacity would omit
those obligations.

## Evidence and resource policy

Evidence is retained at
`/home/nathan/Documents/Codex/2026-10-03/let/work/runtime-mapping`.
The runner is copied unchanged from the preceding qualification, SHA-256
`19e3b5388e9f14624a8faaf726a941f1f816b1fcab75f5a92531802afc0a0d0a`.
Builds and VM runs stay serial in `anomalous-runtime-mapping-*` user service
scopes, with MemoryHigh 4 GiB, MemoryMax 6 GiB, swap 512 MiB, one Cargo job,
one test thread, a 4 GiB host-available floor and the existing ancestor/host PSI
thresholds and 30-second quiet admission. All attempted scopes, including
failures, must appear in the final audit.

HAG requested a quiet window during initial source review. It explicitly
released the host before any Anomalous heavy work started, then confirmed that
its unused watcher had exited and all workload services were retired. Source
review, documentation and test preparation continued during that hold.

## Qualification

`focused-v1` passed all six guarded jobs: formatting, the 490-file source freeze,
626 kernel tests (including fifteen new independent transaction tests), default
and loader-profile freestanding Clippy, and host test Clippy with warnings denied.
The source freeze is
`7457cfa3c0424eca43595829007f05b7b0771ed9a31e1e3a469835058c1057ec`.

The full-size fixture uses the real sealed-source and frame-lease owners over
simulated RAM, with independently generated deterministic bytes matching libc's
observed length. It walks all 545 pages, verifies all 2,190,608 initialized bytes,
the 752 zero bytes, ten absent pages, exact permissions and distinct physical
pages. Source reads stop at the logical EOF. Existing mapping and source bytes
remain unchanged through preparation and cleanup. This is a libc-shaped host
fixture, not actual libc execution or a suspended-caller frame test.

Smaller fixtures cover allocator exhaustion, every allocation clear and table
write, the first/last entry of every table in both validation passes, partial
source reads and destination writes, corrupt data readback, table corruption,
population unwind, known publication rejection/retry, unknown/unwound publication,
forbidden replay/cleanup and every cleanup clear/retry point. The existing mapper
tests provide exhaustive underlying table-readback-position coverage. A short
raw request may initialize all bytes of its final page; initialized length is
bounded by the rounded extent, not the raw length. This avoids imposing false
zero padding on valid file bytes in a future Linux adapter.

Independent final source/test review found no blocking issue; its receipt binds
all three changed Rust files to that source freeze. The owner remains dormant
outside host tests.

`loader-image-v1` built successfully but its whole-ELF identity assertion failed:
the new `kernel.elf` is
`626030203b7e3bdc45972e69b8e80af86c94a76058ce4f73ec17c7a3b7e97992`,
whereas the prior reviewed ELF is
`9272c4e4c883310163fca3d841b44e6bdf3c17fe8c751426efbf932478bb7c4c`.
That failed comparison is preserved. All nineteen other artifacts, including
`kernel.bin`, the boot image, native ELF/disassembly and sources, are exact.

The separate guarded `loader-image-v2` comparison passes equality of entry,
loadable segment addresses/flags/file and memory sizes/content, and all allocated
section content and geometry, including BSS. Its normalized section comparison
reports changes in `.debug_info` and `.debug_line`. This establishes loaded-image
equivalence, not whole-file ELF equality or an exhaustive account of every
nonloaded header/offset difference. The old emitted-review receipt remains bound
to the old ELF; no receipt is rebound to the new hash. The retained boot image
is still
`3aad3e5c3b9e7cd18fa3b2c0c21ce8b2d83d0cef722583d6b44b484765582923`.

The 29 required/affected regressions and CPU workspace restoration are running.
Existing loader evidence still ends at syscall 9 with ten preceding Linux
returns. No new guest mapping, `true` exit or Antimatter execution is claimed.
