---
title: "Anomalous — Bionic rechecks the initial thread"
date: 2026-12-30
tags: [android, ndk, bionic, elf, x86-64, qemu, threads]
status: measured
---

# Bionic rechecks the initial thread

After protecting the libc globals, the pinned Android 16 linker enters
the same `gettid()` instruction twice. The stack pointer moves down
96 bytes between calls. The observer first proposes 2 at each stop.
The supervisor refuses it and returns the registered value 1 when the
observer retries on the original ticket.

[Decision](../../docs/adr/0367-recheck-bionic-thread-identity.md) ·
[Previous launch](2026-12-29%20Android%20Linker%20Globals.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/fe030fba2f177204e61a1ccb717abfaa15c270c0/README.md) ·
[Source](https://github.com/exec-software/exec-anomalous/commit/0f68e25107e16c25dd08cd1fa60ecdc233fc78b4)

## Live observations

GDB observed the following instructions in unmodified `linker64` under
QEMU TCG with 96 and 320 MiB. The breakpoints at `0x600a39c8` observed
both returns directly.

| Sequence | Request | Instruction | Stack pointer | Result |
| --- | --- | --- | --- | --- |
| 21 | `gettid()` | `0x600a39c6` | `0x7fff0000e898` | 1 |
| 22 | `gettid()` | `0x600a39c6` | `0x7fff0000e838` | 1 |
| 23 | `mmap` | `0x600bc678` | `0x7fff0000e7f8` | Held |

FS stayed at `0x7fff0000fe28`. The word at `0x6019d098` remained 1.
The four guard pages were inaccessible. The 16,384 bytes of libc
globals and the 40,960 relocated RELRO bytes stayed read-only and
unchanged. Across each return, the writable data, the observed thread
block and the three allocation contents also matched their samples
from immediately before the call.

## Comparison

Both recordings contain 14 boot records and 462 Android records.
All 414 Android records from the earlier eighteen launches matched
byte for byte. All eighteen execution paths matched as well. In launch
nineteen QEMU recorded 76 additional interpreter blocks after the
first `gettid()`. The last one enters the `mmap` wrapper.

The last launch made 23 requests, received 22 results and used 95
native operations. Across all launches those totals were 212, 193
and 981. All 57 tasks retired. The guest restored the initial free
frame counts of 24,041 and 81,385. The
[observer](https://github.com/exec-software/exec-anomalous-vessels-linux-veil/tree/a1d82609b302eb46dcc8fc2ab564d923222e4738)
uses 4,053 of its 4,096 executable bytes.

KVM repeated both boots. After accounting for the CPU vendor, the
Android records agreed with TCG. The firmware region count and boot
clock readings can vary. A clean public checkout reproduced the disk
image, the program and interpreter input bundle, and the stripped
observer byte for byte.

At each memory size the verifier rejected 237 single-field changes and
85 changes to matching fields across multiple records. Those included
swapped stack pointers, substituted tickets and forged return values.
The local execution trace check also rejected six altered or older
paths at each size.

Sequence 23 requests a zero-initialized private page for reading and
writing. The guest stops before allocating it. The dynamic program
has yet to enter.
