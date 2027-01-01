---
title: "Anomalous — Bionic gets its first allocator page"
date: 2026-12-31
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Bionic gets its first allocator page

In launch twenty the Android 16 linker receives one zeroed page after
its two thread queries. Its next instruction sequence asks the kernel
to name that page `bionic_alloc_small_objects`. The guest holds the
naming request and retires the caller.

[Decision](../../docs/adr/0403-map-bionics-first-allocator-page.md) ·
[Previous launch](2026-12-30%20Android%20Linker%20Thread%20Queries.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/57d75c0ed5ec0960343b2e6348f2020aa83cc489/README.md) ·
[Source](https://github.com/exec-software/exec-anomalous/commit/6981b775f0c05dd33d36bd9f21f329a6c786292e)

## Live observations

GDB observed the following stops in the unmodified interpreter under
QEMU TCG at both 96 and 320 MiB. RSP stayed at `0x7fff0000e7f8` and FS
at `0x7fff0000fe28`.

| Instruction | Observation |
| --- | --- |
| `0x600bc678` | Sequence 23 requested a private, anonymous 4 KiB page. Both ends of its future range were absent. |
| `0x600bc67a` | RAX held `0x1c0000000`. All 4,096 bytes were zero. The adjacent bytes remained unmapped. |
| `0x600bbe18` | Sequence 24 asked to name the exact range. The interpreter held the 26-byte label and a NUL at `0x60009406`. |

The three older allocations retained their contents. The four stack
guard pages remained inaccessible. The registered word stayed at 1,
and the ten RELRO pages and four pages of libc globals remained
read-only. The new mapping used one data frame, four table frames
and two leases. Teardown released these first and restored the initial
free frame counts of 24,038 and 81,382.

## Reproduction

Run `./djinn run -- android-linker-smoke` with the pinned inputs in the
fixture guide. A fresh public checkout reproduced the disk image,
source payload and stripped observer. The two TCG recordings and
independent KVM boots agreed on all 512 Android records apart from the
reported CPU vendor. Each recording also has 14 boot records. The first
462 Android records and all nineteen earlier execution paths matched
the previous checkpoint. Launch twenty added six interpreter blocks
after the allocation, from `0x600bc67a` through `0x600bbe10`.

The GDB, KVM and instruction trace captures used the
[first integrated image](https://github.com/exec-software/exec-anomalous/commit/0340e401be8bed62857c9f49f3adebf0ab2d0806).
After the Canvas and Darwin merges, the disk and input were byte-identical.
The rebuilt verifier accepted the captures and rejected altered lengths,
placements, return frames, labels and tickets. The guest and verifier
both check the label in the interpreter, separately from the zero page.

The final launch made 24 requests, received 23 results and used 101
native operations. The totals across twenty launches were 236, 216 and
1,082 respectively. All 60 tasks retired. The
[observer](https://github.com/exec-software/exec-anomalous-vessels-linux-veil/tree/ff3e54b66a946c0fee2c2c4b6548a9afcd34002b)
uses 4,079 of its 4,096 executable bytes. The guest has yet to apply
the allocator name or reach the dynamic program's entry point.
