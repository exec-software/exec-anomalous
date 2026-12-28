---
title: "Anomalous — Android 16 linker access check"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker access check

The pinned Android 16 x86-64 linker received 0 from
`faccessat(AT_FDCWD, "/dev/urandom", R_OK)` and then called
`getrandom(0x7fff0000e8c0, 40, GRND_NONBLOCK)`. The final call stayed
pending. The observer supplied a fixture answer to the access check.
It neither opened a device nor provided random bytes. The API 35
command remained mapped and its entry point did not execute.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0236-check-the-android-linker-device-path.md) ·
[Previous registration measurement](2026-12-27%20Android%20Linker%20Registration.md)

## Seven launches per boot

The same 2,068,648-byte source ran at 96 and 320 MiB. The observer
and peer shared a native image with 3,920 initialized executable bytes
and 168 initialized writable bytes. The executable still fit in one
page. This test build left one fewer free frame at boot. The first six
launches reproduced the previous checkpoint's Android records exactly.

| Launch | Held request | Raw calls | Returns | Native calls | Executed linker blocks |
| --- | --- | ---: | ---: | ---: | ---: |
| First | `ARCH_SET_FS` | 1 | 0 | 5 | 7 |
| Second | `getpid` | 2 | 1 | 11 | 11 |
| Third | `mmap` | 4 | 3 | 16 | 14,632 |
| Fourth | `set_tid_address` | 5 | 4 | 22 | 14,640 |
| Fifth | Second `gettid` | 6 | 5 | 29 | 14,667 |
| Sixth | `faccessat` | 7 | 6 | 32 | 14,683 |
| Seventh | `getrandom` | 8 | 7 | 38 | 14,721 |

## Reading the name

The linker's read-only first load starts at `0x60000000`. Its initialized
bytes end at `0x6004151c` exclusive. The request's RSI pointed to
`0x6000ab26`. The 13 bytes there were `2f6465762f7572616e646f6d00`,
including the final zero.

The observer filled its destination with `0xa5`. The first request
used the previous sequence, 6. The second used the current sequence,
7, and the writable thread storage address `0x100000000`. Both returned
an invalid status with zero bytes copied. The observer and supervisor
independently confirmed that all 13 destination bytes still held `0xa5`.
The third request used the current sequence and the address from the
suspended frame. The delivered bytes matched the retained image.

A completion carrying the spent registration token failed. The
token-free reply returned 0. The supervisor rechecked the source at
the refused completion, the prepared reply and the final held request.
The registration stayed live through sequence 8 with the word equal
to 1. All three tasks retired and the guest restored its resources.

## Independent observations

At each memory size GDB captured 75 user stops and stepped four
terminal syscalls into the supervisor. All 33 calls agreed with the
guest records. The two cached IDs, three thread pointers, nine original
thread control block words and registers agreed across boots.

| Sequence | SYSCALL address | RSP | R11 | Outcome in the seventh launch |
| --- | --- | --- | --- | --- |
| 7 | `0x600bc455` | `0x7fff0000e918` | `0x246` | RAX was 0 at `0x600bc457` |
| 8 | `0x600bd4d5` | `0x7fff0000e838` | `0x206` | Held with RCX equal to `0x600bd4d7` |

The last request had RAX 318, RDI `0x7fff0000e8c0`, RSI 40 and RDX 1.
The debugger read the pathname, leaving the proposed output buffer
unexamined. The final frame stayed unchanged. With TCG block chaining
disabled, the last launch repeated the sixth launch's path and added
38 blocks. None started in the command's executable region.

## Reproduction checks

The serial log contained 88 records in 69,623 bytes, exceeding the
previous 64 KiB limit. Its longest record occupied 1,777 bytes before
the line ending. Missing firmware input, the Linux firmware name,
a one-byte truncation and a one-byte change each stopped the guest
before the first linker call.

KVM and TCG reached the same pending request at both RAM sizes.
Two builds produced identical disk images, observer payloads, writable
data, plans, stacks and source images. The observer ELF files matched
after removing debug information. The TCG serial records from the
Djinn build, debugger runs and standalone boots matched byte for byte.

The retained-input verifier rejected 59 altered histories, including
a changed terminator, a writable address in place of the declared
read, premature retirement and a claimed entropy response. It also
refused the five earlier transcript versions. The normal image
excluded the test supervisor.

## Next step

The [stock emulator](2026-12-25%20Android%20NDK%20Log.md) returned 40
bytes and continued with a 1,104-byte anonymous mapping request. The
Anomalous guest has yet to make that call. Its next step needs an
explicit source and a checked, bounded delivery into the caller's
stack. Keep random bytes out of serial records and distinguish any
test fixture from production entropy.
