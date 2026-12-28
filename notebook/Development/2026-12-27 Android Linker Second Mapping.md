---
title: "Anomalous — Android 16 linker second mapping"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker second mapping

Bionic received `0x140000000` from its second `mmap`. The original
thread allocation remained at `0x100000000`. Bionic then asked to name
the new region `arc4random data`. That call stayed pending. The API 35
program remained mapped without entering its own code.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0238-map-the-android-linker-random-state.md) ·
[Previous entropy measurement](2026-12-27%20Android%20Linker%20Entropy.md)

## Nine launches per boot

The input source remained 2,068,648 bytes. The observer and peer shared
4,072 initialized executable bytes and 168 initialized writable bytes.
The executable still fits in one page. This test kernel used three more
frames at boot. The first eight launches reproduced the previous
checkpoint's Android event records.

| Launch | Held request | Raw calls | Returns | Native calls | Executed linker blocks |
| --- | --- | ---: | ---: | ---: | ---: |
| First | `ARCH_SET_FS` | 1 | 0 | 5 | 7 |
| Second | `getpid` | 2 | 1 | 11 | 11 |
| Third | First `mmap` | 4 | 3 | 16 | 14,632 |
| Fourth | `set_tid_address` | 5 | 4 | 22 | 14,640 |
| Fifth | Second `gettid` | 6 | 5 | 29 | 14,667 |
| Sixth | `faccessat` | 7 | 6 | 32 | 14,683 |
| Seventh | `getrandom` | 8 | 7 | 38 | 14,721 |
| Eighth | Second `mmap` | 9 | 8 | 46 | 14,731 |
| Ninth | `prctl(PR_SET_VMA)` | 10 | 9 | 52 | 14,736 |

## Mapping and retirement

The first guest attempt reached the ten-mapping limit while attaching
the second allocation. The ninth launch now selects the existing
eleven-mapping capacity. The earlier profiles keep their original limits.

The observer proposed 4,096 bytes first. The supervisor refused this
even though both lengths round to one page. The 1,104-byte proposal
returned the placement and a 4,096-byte extent. A duplicate failed.
A completion naming the first allocation also failed. The matching
completion installed the second allocation and resumed Bionic.

| Allocation | Address | Requested bytes | Data pages | Table frames | Leases |
| --- | --- | ---: | ---: | ---: | ---: |
| Thread storage | `0x100000000` | 12,288 | 3 | 4 | 2 |
| Random state | `0x140000000` | 1,104 | 1 | 4 | 2 |

The supervisor checked both thread pointers and the registered word
through sequence 10. The word remained 1. Reads crossing either end of
either mapping failed without changing their destinations. Withdrawal
returned the allocator to the first mapping's live counts before
removing that mapping. All three tasks retired. The original page tree
and allocator counts were restored.

## Independent observations

At 96 and 320 MiB, GDB observed 119 user stops, six supervisor entries
and 52 calls per boot. At the second mapping return all 4,096 bytes of
the new page were zero. All 12,288 thread bytes remained readable and
unchanged. The debugger recorded only boolean comparisons after the
first entropy request.

| Sequence | SYSCALL address | RSP | R11 | Ninth launch |
| --- | --- | --- | --- | --- |
| 9 | `0x600bc678` | `0x7fff0000e8a8` | `0x246` | Returned `0x140000000` at `0x600bc67a` |
| 10 | `0x600bbe18` | `0x7fff0000e8a8` | `0x246` | Held with RCX equal to `0x600bbe1a` |

With TCG block chaining disabled the ninth launch added five blocks.
The final call carried `[0x53564d41, 0, 0x140000000, 1104, 0x60001789, 0]`.
The debugger checked the complete NUL-terminated label in guest memory.
Offline replay checked the same label in the retained interpreter's
initialized read-only image. The guest has yet to apply a name.

## Reproduction checks

At each RAM size, TCG produced 130 records in 108,451 bytes,
exceeding the old 96 KiB bound. The verifier allows 128 KiB per boot.
The longest record occupied 1,777 bytes before the line ending, within
the existing 4 KiB limit.

KVM and TCG both reached the same naming request at 96 and 320 MiB.
Two builds produced byte-identical disk images, plans, stacks, source
images, observer payloads and initialized writable data. Their observer
ELF files matched after removing debug information. The standalone,
debugger and Djinn TCG runs produced identical serial logs at each
memory size. The retained verifier refused all 140 altered histories,
including substitutions of the two addresses or lengths, early
registration retirement and claims that the name had been applied.

Missing, misnamed, truncated and changed firmware input each stopped
the guest before the first linker call. With RDRAND masked, the first
seven launches completed and the eighth reported an unavailable source.
No second mapping followed that failure.
