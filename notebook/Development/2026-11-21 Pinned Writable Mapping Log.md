# Pinned writable mapping — 2026-11-21

## Starting point

The isolated loader checkout started at `9cb534120bd94e824bca3cf5225163f3b532c2ea`.
[ADR 0121](../../docs/adr/0121-return-the-pinned-linux-read-only-mapping.md)
established the sequence-13 reply and captured the next request. The
older private-history branch contains the prior writable implementation
at `fcc81d9`, qualified for a different libc. Its code was brought
forward from `d71c032..fcc81d9`. The pinned program, interpreter and
libc remain the Ubuntu glibc 2.39-0ubuntu8.9 checkpoint inputs.

The current ELF writable segment has file offset `0x1ffc60` and virtual
offset `0x200c60`. The page-aligned file and destination starts are
`0x1ff000` and `0x200000`. The native activation owner now separates
these coordinates and fills destination pages 512–517 from independently
sealed source pages 511–516. Equal-offset requests continue to reuse the
initialized private pages. The [decision record](../../docs/adr/0122-return-the-pinned-linux-writable-mapping.md)
describes how population, permission changes and completion are fenced.

## Evidence locations

The current run directory is
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-writable-mapping-2026-11-21`.
It retains the pinned-input manifest, preboot artifacts, host checks,
per-backend capture logs and qualification receipts. The independent host
reference in the adjacent `linux-loader-reference-2026-11-21` directory
uses the same interpreter and libc. Its addresses are normalized relative
to the libc base when comparing the next guest request.

## First guest observation

Both TCG boots completed all eleven lifetimes. Sequence 14 returned
`0x100200000` through its fresh sealed reply. The ready observation
counts six initialized pages and both initialized-span hashes equal
`18399359363326197968` (FNV-1a 64). The full ready destination hash
`16605133907457722474` matches the composition independently rebuilt
from the pinned file. Its terminal hash is `11346032916654299908`, which
also matches that composition after clearing the 2,360-byte ELF BSS
prefix at offsets `[0x2056c8, 0x206000)`. The transcript oracle accepts
terminal changes confined to the writable interval and records the
actual terminal hash.

The actual unanswered request is sequence 15 at interpreter syscall
instruction `0x60025d2a` and return address `0x60025d2c`.

```text
mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)
```

The raw fd word remains `0x00000000ffffffff`. The new request covers
13 rounded pages, `[0x100206000, 0x100213000)`. The caller's current
531-page reservation already covers the range. Two pages at its start
contain the retained file tail and eleven pages have no backing. A
subsequent reply needs zero-filled writable backing for all thirteen
while preserving the prior private data and immutable source.

## Cross-backend verification

The two KVM loader boots matched the two TCG observations, including the
actual anonymous request and the terminal destination hash. Every loader
boot completed eleven lifetimes and emitted 357 structured records.
The independent verifier rejected 84 mutations of those transcripts.
The controlled executable and writable profiles each passed four additional
boots at 96 and 320 MiB under TCG and KVM. The writable fixture writes and reads
back both interval endpoints. It also checks RX gate and timer returns,
RX and RO write faults, RW instruction-fetch faults, and cleanup.

The standalone emitted-code review measured 3,984 bytes of reachable
native veil RSP depth against an 8,192-byte stack. The scoped kernel
measurements cover the copy, completion, and trusted entry paths.
The receipt records unresolved formatter callbacks and stack-domain
limits. The running account could not open `/dev/vboxdrv`, so the
hardware-matrix evidence comes from QEMU.

## Qualification and checkpoint

All 21 repository checks passed on the first attempt, including
`make check`, the required smokes, and the ownership and native delivery
regressions. The three images rebuilt by `make check` were byte-identical
to the images used for the guest captures. The strict xtask verifier
accepted all twelve captures. The source freeze covers 799 files and
the original user checkout matched its starting state.

The qualification summary is `qualification/summary.json` in the run
directory. Its SHA-256 is
`3243b8399ae34262b2ed8c133e5a6d2725b3b5995d7ac8ad7574541cbff326a2`.
