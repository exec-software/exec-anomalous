---
title: "Anomalous — Android 16 linker thread pointer"
date: 2026-12-26
tags: [android, ndk, bionic, elf, x86-64, qemu, tls]
status: measured
---

# Android 16 linker thread pointer

The pinned Android 16 `linker64` returned from `ARCH_SET_FS` with zero
and reached `getpid`. The caller received no process ID. The API 35
program was mapped but never reached `0x40004600`, its own entry point.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0231-install-the-android-linker-thread-pointer.md) ·
[Previous first-call measurement](2026-12-26%20Android%20Linker%20Log.md)

## Two launches per boot

The program, interpreter and stack tail formed the same 2,068,648-byte
source as before. The complete 64 KiB stack matched the host plan. There
were nine regions and 438 user pages. The native observer and peer used
2,576 initialized executable bytes and 168 initialized writable bytes.
Neither launch supplied a library file service.

| Guest observation | First launch | Second launch |
| --- | --- | --- |
| Last syscall | `arch_prctl` (158) | `getpid` (39) |
| Raw calls, successful returns | 1, 0 | 2, 1 |
| Native calls | 5 | 11 |
| FS base on the last call | `0` | `0x7fff0000fe28` |
| Tasks retired | 3 | 3 |

The first launch preserved all 22 words of the unanswered frame. The
second first tried to stage `0x40000000`, in the program mapping. The
stack check refused that address. The observer then read 72 bytes at
`0x7fff0000fe28`, 216 bytes below the initial RSP. The first two words
were the self pointer and `0x6019d088`. The next six words were zero.
The last was `0x60015058`. Both non-stack pointers fell in the linker.

The observer staged the requested base. Completing with token 2 left
the proposal, suspended frame and zero FS intact. With token 1, only
RAX changed in the saved frame. The kernel rechecked the original
stack under the prepared reply and again on the second syscall. The
native observer and peer saw zero FS. After each launch, all 980 data
pages, 28 table frames and 22 leases were recovered. Free frames
increased by 57,344 from 96 to 320 MiB.

## Independent observations

QEMU TCG with a Nehalem CPU and KVM with the host CPU both passed at
96 and 320 MiB. In separate TCG runs a debugger stopped at hardware
breakpoints. The values below matched at both RAM sizes. CS was `0x33`
and RSP was `0x7fff0000fac8` throughout.

| Stop | RIP | RAX | FS base |
| --- | --- | --- | --- |
| First launch, before `syscall` | `0x600bd455` | 158 | `0` |
| Second launch, before `syscall` | `0x600bd455` | 158 | `0` |
| First instruction after return | `0x600bd457` | 0 | `0x7fff0000fe28` |
| Before `getpid` | `0x600bc015` | 39 | `0x7fff0000fe28` |

The two syscall records gave RIP and RCX of `0x600bd457` and
`0x600bc017`, with R11 of `0x246` and `0x217` respectively. Each boot
produced 18 serial records. Separate TCG block traces covering the
executable regions showed both launches starting at `0x60044000`.
Only the second went on to `0x600bd457` and the block at `0x600bc010`.
No program text executed in those traces.

Two independent builds produced identical disk images, deployed
observer bytes, source, plan, stack and serial logs. The observer ELF
files matched after stripping debug information. Only the unstripped
ELF digest differed in the reports.

## Refusals and next call

In four more 96 MiB boots the guest refused an absent source, a source
under the Linux name, a one-byte truncation and a one-byte change.
Each stopped before the first syscall with QEMU status 35. Successful
boots returned status 33. Host tests rejected altered requests, frames,
correlations, stack bytes and syscall sites, as well as the previous
single-launch transcript.

The [stock run](2026-12-25%20Android%20NDK%20Log.md) called `gettid`
after `getpid`. Both returned the same ID for its initial thread. The
next comparison needs a userspace process ID for the guest lifetime.
The emulator's numeric ID has no meaning in Anomalous.

## Build migration

The same pinned inputs ran through [Djinn](../../docs/djinn.md) after
the build migration. The Android guest checks reproduced the earlier
disk image, deployed code, stack and logs byte for byte. The NDK
inspection and freestanding guest checks passed too.

We compared the passing test names in all 71 kernel configurations and
the xtask suite. The earlier Make run reused cached binaries in 27
configurations, omitting the two new stack tests there. We rebuilt and
reran those configurations from clean sources. All 72 test lists then
matched the fresh Djinn run. Counts included 758 default kernel tests,
869 with `android_linker_test`, 957 with all features and 584 in xtask.

The Linux regression runs at 96 and 320 MiB still passed for `true`,
`echo` and `cat`. The normal image excluded the Android test. These
guest measurements use QEMU. We did not boot the Android image in
VirtualBox.

All 23 Djinn targets passed. They comprised the 16
[repository checks](../../AGENTS.md), three Android targets and four
Linux regressions. The `./djinn check` log contained all 421 expected
commands in order, followed by the 16 standalone Oculus proofs.
