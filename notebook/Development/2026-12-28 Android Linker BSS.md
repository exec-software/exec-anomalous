---
title: "Anomalous — Android 16 linker BSS name"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Android 16 linker BSS name

The seventeenth launch names the 112 KiB zero-fill suffix of the
linker's writable data segment. Bionic next asks for read-only access
to 16 KiB of libc globals. The guest retires with that request pending.

[Decision](../../docs/adr/0279-name-the-android-linker-bss.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20RELRO.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/07d955be9f6b02e77925b11c25dabd9ea0e8d0ed/README.md) ·
[Code tested](https://github.com/exec-software/exec-anomalous/commit/df15ca4ed9755646710c6c729c45b255515a10ad)

## Live observations

GDB followed the last launch under QEMU TCG at 96 and 320 MiB.
The last writable load contained 4,096 initialized bytes and occupied
29 pages after rounding. The 28 pages covered by the label already
included the value 1 at the registered word, `0x6019d098`.

| Instruction | Observation |
| --- | --- |
| `0x600bbe18` | Bionic requested the name at `0x6000d478` for 114,688 bytes starting at `0x6018d000`. |
| `0x600bbe1a` | RAX was zero. All 118,784 data bytes matched their values at the naming call. |
| `0x600bc095` | Bionic requested `mprotect(0x60198000, 16384, PROT_READ)`. RSP was `0x7fff0000e928`. |

At all three stops the monitor showed the whole data load writable.
The ten RELRO pages remained read-only and all 40,960 bytes matched.
The observed data bytes still matched at the next call. The kernel
only requires exact equality while the caller is suspended for naming.

The pinned interpreter's symbol table gives `__dl___libc_globals`
a value of `0x198000` and size 16,384. Adding the `0x60000000`
load bias gives the requested address. The range ends just before
`__dl___progname` and excludes the registered thread word.

## Comparison

Each boot contained 378 records and 346,273 bytes. The previous 332
Android records were identical. The test image used 31 additional
4 KiB frames, including 29 for the private comparison buffer. Both
guests restored their initial counts of 24,055 and 81,399 free frames.

The final launch made 18 raw calls, received 17 results and used 80
native operations. The totals across all launches were 168, 151 and
797. The guest retired 51 tasks. The observer occupied 4,060 of its
4,096 executable bytes.

Bionic has yet to protect the globals in this guest. The dynamic
API 35 program has yet to enter.
