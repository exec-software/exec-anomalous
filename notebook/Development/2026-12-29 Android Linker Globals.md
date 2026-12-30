---
title: "Anomalous — Bionic initializes its libc globals"
date: 2026-12-29
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Bionic initializes its libc globals

The eighteenth launch follows one thread through three changes to the
same 16 KiB inside the linker's named `.bss`. The last protection
remains in place when Bionic asks for its thread ID.

[Decision](../../docs/adr/0366-protect-bionic-libc-globals.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20BSS.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/a04c0371644f5ae6dec5b1510bfdc76171f9d9dd/README.md) ·
[Source](https://github.com/exec-software/exec-anomalous/commit/145257edb94f2e62233c35427b55d92fba6fb2d0)

## Live observations

GDB followed the unmodified x86-64 Android 16 interpreter under QEMU
TCG with 96 and 320 MiB. At `0x600bc095` all three calls specified
`0x60198000` and 16,384 bytes. At `0x600bc097` each returned zero.
The monitor showed the same changes at both memory sizes.

| Sequence | Resulting permissions for the four pages | Observation before the next call |
| --- | --- | --- |
| 18 | Read-only | The globals matched the snapshot from the first protection call. |
| 19 | Read and write | Bionic changed 20 bytes in the globals and one elsewhere in the data load in both runs. |
| 20 | Read-only | The new contents survived to `gettid()` at `0x600a39c6`. |

The number of changed bytes is an observation. It can vary with the
random data. Each suspended transition preserved all 118,784 bytes
of the load. The twelve pages below and thirteen above the protected
range stayed writable. The registered thread word at `0x6019d098`
remained 1. All ten RELRO pages remained read-only with their original
40,960 relocated bytes.

## Comparison

Both debugger recordings contained 428 records. Six new network reports
account for the change in the boot prefix from eight records to fourteen.
The next 370 records matched the preceding seventeen launches byte for
byte. Clock and expiry measurements vary between boots and are checked
before comparing the recorded Android work.

The final launch made 21 calls, received 20 results and used 89 native
operations. The totals across all eighteen launches were 189, 171 and
886. The guest retired 54 tasks and restored the initial free frame
counts of 24,041 and 81,385. The single executable page used by the
[observer](https://github.com/exec-software/exec-anomalous-vessels-linux-veil/tree/04f47ddf67a7a721d4aa9755eafad2c4177eb8e5)
held 4,041 bytes.

The guest holds syscall 186 at sequence 21. The dynamic API 35 program
has yet to enter.
