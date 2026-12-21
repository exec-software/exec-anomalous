---
title: "Anomalous — Linux loader libc RELRO"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, relro]
status: measured
---

# Linux loader libc RELRO

[ADR 0204](../../docs/adr/0204-protect-the-relocated-libc-pages.md)
extends the [rseq fallback](2026-12-21%20Linux%20Loader%20Rseq%20Log.md).
The public branch `codex/linux-loader-libc-relro` contains the userspace
policy in `c70e947`, the kernel and verifier in `c621f22` and the startup
stack correction in `0a0d241`.

## What changed in the guest

The unchanged interpreter issued `mprotect(0x100200000, 16384, PROT_READ)`
at sequence 22. The pinned libc's `PT_GNU_RELRO` covers virtual offsets
`0x200c60..0x204000`. Rounding the start down and applying the load bias
gives the requested four pages. Scenario 17 still stops at that request.
Scenario 18 returns zero and runs the interpreter until its next syscall.

| Guest range, end exclusive | Before | After |
| --- | --- | --- |
| `0x100200000..0x100204000` | Four private RW/NX pages | Same frames, read-only and NX |
| `0x100204000..0x100206000` | Two private RW/NX pages | Same frames, still RW/NX |
| Starting at `0x100206000` | Thirteen zero-backed pages | Existing mapping retained |

The kernel captured the live six-page image while the caller was held.
It compared all 24,576 bytes again under the prepared reply, after the
permission change and at the next held call. The serial hashes summarize
those comparisons. Only RAX changed in the saved frame. The interpreter
kept FS at `0x140001180` and issued request 23 at `0x60025db9`. The
supervisor rechecked the TID word and robust-list head before retiring
the three tasks. This lifetime recorded 23 calls, 22 returns, 948 native
calls and 35 context queries.

## Startup stack correction

The reviewed `true` has 13 program headers. The loader builder had
validated that count but still emitted 14 in `AT_PHNUM`. The runnable
stack and host inspector now derive the main image facts from the same
load plan. Both stacks advertised the same PHDR address, entry size,
count, page size, interpreter base and program entry. A synthetic test
varies the main header count independently of the number of LOADs and
the interpreter's header count.

Keeping the original 16 random bytes fixed, exactly one byte changed in
the stack and in the source blob. For both TCG memory sizes the only
changes in all 815 serial records were the 19 source checksums. The
corrected verifier rejected both pre-correction transcripts. A second
build reproduced the corrected boot image, inputs and complete TCG
transcripts byte for byte.

## Replay and checks

Use the [reviewed Linux inputs](../../README.md#pinned-linux-regression-inputs).
A new build may select fresh random bytes. For a comparison across
builds, set `ANOMALOUS_LINUX_LOADER_RANDOM` to a retained 16-byte file.
Run each verifier against the build that supplied its inputs.

```sh
make linux-loader-entry-smoke
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_96M.log
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_320M.log
```

| QEMU engine | Guest RAM | Records per boot | Bytes per log | Verified outcome |
| --- | --- | ---: | ---: | --- |
| TCG | 96 and 320 MiB | 815 | 888,965 | 22 replies, request 23 held |
| KVM | 96 and 320 MiB | 815 | 888,966 | 22 replies, request 23 held |

The four boots used the same image and input blobs. Both memory pairs
differed by 57,344 free frames. All 250 syscall boundaries, 232 replies,
terminal copies, containment records and outcomes from the first 18
lifetimes matched the preceding checkpoint on the same engine and RAM.

TCG used the Nehalem CPU model and KVM used the host CPU. At each
memory size, syscall boundaries, replies and translation paths agreed
across engines. The live libc image already had different checksums on
the two engines before protection. In each guest the bytes matched its
own snapshot through retirement. The proof requires preservation within
the run and makes no claim of identical relocation output across CPUs.

All 57 focused graft tests and 88 focused loader verifier tests passed.
The page-table tests interrupted each of the four stores before writing,
after writing and at readback. A separate case failed the final walk.
None admitted execution or copying. All 19 altered guest traces were
rejected, including a repeated physical frame, a writable protected page,
a read-only neighbour, lost Dirty history, a false result and changes to
the successor's syscall number or any of its six argument registers.

The full `make check` passed, including 865 all-feature kernel tests
and 537 xtask tests. All 15 required targets and 23 additional regressions
passed. `make source-mapping-write-smoke` and `make source-mapping-zero-smoke`
also passed at both memory sizes. `make native-renderer-comparison-smoke`
verified the original Antimatter reader and the fixed three-page replay
using the provisioned Matrix packages.

The loader transcript limits are 832 records and 896 KiB. The linked
Linux veil code ends at `0x407d89`, leaving 631 bytes in its existing
eight pages. Check both limits when adding a lifetime.

## Next request

The held call is `mprotect(0x40005000, 4096, PROT_READ)`. In the pinned
main executable, `PT_GNU_RELRO` covers offsets `0x5c90..0x6000`. The
original launch maps two writable pages at `0x40005000`, using the file
span starting at offset `0x5000`. Only the first page is in the request.
Preserve its prefix and relocated contents. Leave `0x40006000` writable.

The caller owns these leaves directly. The next change must account for
the reduced permission in both copy checks and composed page-table walks.
Retain the original mapping fingerprint for withdrawal after the caller
can no longer run. The executable's entry and Linux exit remain unobserved.
