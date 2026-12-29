---
title: "Anomalous — Android 16 linker RELRO"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Android 16 linker RELRO

The sixteenth launch makes the interpreter's ten RELRO pages read-only.
Bionic then asks to name the next load's zero-fill range `.bss`. The
guest retires all three tasks with that request pending.

[Decision](../../docs/adr/0277-protect-the-android-linker-relro-pages.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20Signal%20Stack%20Name.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/440c326dbfdb6ccc9175ee7ef0b9a6d8c343c0fb/README.md) ·
[Code tested](https://github.com/exec-software/exec-anomalous/commit/bcd218a646f6891b81c1fb6013615b24a428a82d)

## Live observations

At both 96 and 320 MiB, GDB stopped the caller at the following
instructions in QEMU TCG. The QEMU monitor reported these user page
permissions. End addresses are exclusive.

| Instruction | Event | `0x60180000..0x6018a000` | `0x6018c000..0x601a9000` |
| --- | --- | --- | --- |
| `0x600bc095` | Before `mprotect` | Read/write | Read/write |
| `0x600bc097` | RAX returned zero | Read-only | Read/write |
| `0x600bbe18` | Next `prctl` | Read-only | Read/write |

The debugger compared all 40,960 bytes against their values before
the call. Every byte matched at both later stops. The TCB, registered
word and earlier allocations were unchanged. Both ends of each guard
page remained inaccessible. The 32 KiB suffix stayed readable.

At sequence 17 RSP was `0x7fff0000e908`. Syscall 157 supplied
`0x53564d41`, 0, `0x6018d000`, 114,688 and `0x6000d478`.
The last pointer addressed the five bytes of `.bss` including the
terminating zero. The requested range skips the first 4,096 bytes of
the writable segment. Its 28 pages include the registered thread word
at `0x6019d098`. Bionic had already modified that word.

## Comparison

Each debugger run produced 340 records and 309,080 bytes. All 296
Android records from the earlier fifteen launches matched the previous
checkpoint. The image used three additional 4 KiB frames. The two
boots began with 24,086 and 81,430 free frames and restored those counts.

The last launch made 17 raw calls, received 16 results and used 77
native operations. Across the boot those counts were 150, 134 and
717. The guest retired 48 tasks. The observer used 4,067 of its 4,096
executable bytes.

The guest has yet to answer the BSS naming request, deliver a signal
or enter the dynamic API 35 program.
