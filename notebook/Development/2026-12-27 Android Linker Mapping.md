---
title: "Anomalous — Android 16 linker thread storage"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker thread storage

The pinned x86-64 Android 16 linker received three anonymous pages at
`0x100000000`, stored the address in two places and entered
`set_tid_address(0x6019d098)`. The fourth launch ends at that syscall.
The API 35 executable remains mapped. Its entry point and 21 bytes of
output are still results from the [stock emulator](2026-12-25%20Android%20NDK%20Log.md).

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0233-map-the-android-linker-thread-storage.md) ·
[Previous identity measurement](2026-12-26%20Android%20Linker%20Identity.md)

## Four launches per boot

The QEMU guests at 96 and 320 MiB used the same 2,068,648-byte source,
nine initial regions, 438 user pages and 64 KiB stack. The native
observer and peer used 4,000 initialized executable bytes and 168
initialized writable bytes. The first three launches produced the same
Android records as the previous checkpoint. The new test image left
five fewer free frames at boot, a difference of 20 KiB at both sizes.

| Launch | Held request | Raw calls | Returns | Native calls |
| --- | --- | ---: | ---: | ---: |
| First | `ARCH_SET_FS` | 1 | 0 | 5 |
| Second | `getpid` | 2 | 1 | 11 |
| Third | `mmap` | 4 | 3 | 16 |
| Fourth | `set_tid_address` | 5 | 4 | 22 |

In the fourth launch the observer refused an 8 KiB proposal, accepted
12 KiB, refused a second proposal and refused a completion at
`0x100001000`. The original call, frame, FS base and allocator counts
survived the refusals. The accepted reply changed only saved RAX.
The successor brought a new pair of scheduler tickets.

The launch began with 980 data pages, 28 table frames and 22 leases.
The fourth launch acquired three more data pages, four table frames and
two leases. The kernel verified the zero fill before publication and
checked write access to all three pages while the successor was pending.
Eight-byte reads across the two internal page boundaries returned zero.
At both outer edges a read spanning the guard failed without changing
the destination. After all three tasks retired, withdrawal restored the
original tree and counts before the launch released its base resources.

## Independent observation

GDB stopped the TCG guest at 24 user instructions per boot. The
registers, nine original thread control block words and pointer
transitions matched across RAM sizes. At `0x600bc67a`, the first
instruction after the fourth launch's `mmap`, RAX held the base.
All 12,288 bytes were zero at this point, at the next syscall and
immediately after stepping that instruction into the kernel.

The stores occurred in this order. Each row gives the first observed
instruction pointer after the store.

| Next instruction | Destination | Stored value |
| --- | --- | --- |
| `0x6009790f` | `0x6019d390` | `0x7fff0000fe28`, the thread control block |
| `0x60097916` | `0x6019d380` | `0x100000000`, the mapping base |
| `0x6009791a` | `0x7fff0000fe70` | `0x100000000`, the mapping base |

At `0x600bd395` the linker executed syscall 218. Its first argument was
`0x6019d098`. The saved return address and RCX were `0x600bd397`,
RSP was `0x7fff0000e938`, R11 was `0x213` and FS remained
`0x7fff0000fe28`. The observer preserved all 22 words of the pending
frame and retired the pair without selecting the caller again.

## Reproduction checks

Both KVM and TCG reached the same held request at both memory sizes.
The TCG traces covered 7, 11, 14,632 and 14,640 executed linker blocks
with chaining disabled. The fourth launch repeated the third launch's
block sequence and executed eight additional blocks. No block started
in the command's executable region.

Two independent builds produced the same disk image, observer payload,
writable data, plan, stack and source. The observer ELF files matched
after stripping debug information. The 40-record TCG logs matched the
debugger runs byte for byte. Each log occupied 26,642 bytes.

Missing firmware input, the Linux firmware name, one missing byte and
one changed byte all stopped boot before the first linker call. The
retained-input verifier accepted the original logs and refused 15
altered histories, including changed pointer values, a different
placement, missing guard evidence and a claimed registration return.
It also refused the three shorter versions of the test.

The Android kernel feature passed 871 host tests. All features together
passed 959 kernel tests. The 587 xtask tests passed, as did the three
Android targets and the Linux application, loader, echo and cat checks.
The normal image excluded the Android supervisor. These measurements
cover QEMU. They do not establish VirtualBox or hardware behavior.

## Next request

The proposed exit word belongs to the original writable interpreter
region. It already contains the guest thread ID, 1. The pinned
[Linux registration check](../../kernel/src/arch/x86_64/linux_loader_entry_runtime/registration.rs)
expects its word in a later anonymous allocation. An Android reply
needs to prove the original region and the current caller still own
the word, return the same launch-local ID, and track the registration
until retirement. Keep the initial FS base and both mapping pointers
under observation across that return.
