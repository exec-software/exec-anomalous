---
title: "Anomalous — Android 16 linker entropy delivery"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker entropy delivery

Bionic returned from `getrandom(0x7fff0000e8c0, 40, GRND_NONBLOCK)`
with RAX equal to 40. Its next call requested 1,104 bytes of private
anonymous read/write memory. The observer held that request. The API 35
program remained mapped without reaching its entry point.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0237-supply-the-android-linker-entropy-request.md) ·
[Previous access measurement](2026-12-27%20Android%20Linker%20Access.md)

## Eight launches per boot

The guest used the same 2,068,648-byte source. The observer and peer
shared 3,688 initialized executable bytes and 168 initialized writable
bytes. Matching the fixed arguments directly kept the executable within
one page. The kernel test image used two more frames at boot. The
earlier seven launches reproduced the previous Android event records.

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

## The caller write

With the caller suspended at sequence 8, the observer proposed a
destination using operation 42. Sequence 7 failed. The address
`0x100000000` passed the writable check but failed the destination
check. The correct proposal succeeded once. A duplicate failed.

The supervisor refused a completion carrying token 7 and another
offering only 39 bytes. All five refusals preserved the caller's
original stack bytes and pending frame. The final completion used token
8 and result 40. The supervisor rechecked the original stack range at
RSP plus 136 and the current ticket under the prepared reply. It
obtained five words from guest RDRAND, wrote the 40 bytes to that
stack slot, compared the readback and erased its temporary buffers.
The observer received the sequence and byte count.

The transcript includes the provider name and the results of the
checks. It contains neither the output bytes nor a digest of them.
These runs test delivery. The hypervisor controls the source, and the
test makes no estimate of entropy quality.

## Independent observations

At 96 and 320 MiB, GDB observed 96 user stops, five supervisor entries
and 42 calls per boot. At the final return it compared the destination
against its earlier contents and checked the byte on either side.
The buffer changed and both adjacent bytes stayed unchanged. Only
boolean results left the debugger for this comparison and the next
call. The supervisor separately compared every byte to its input.

| Sequence | SYSCALL address | RSP | R11 | Eighth launch |
| --- | --- | --- | --- | --- |
| 8 | `0x600bd4d5` | `0x7fff0000e838` | `0x206` | Returned 40 at `0x600bd4d7` |
| 9 | `0x600bc678` | `0x7fff0000e8a8` | `0x246` | Held with RCX equal to `0x600bc67a` |

With TCG block chaining disabled, the last launch added ten blocks to
the previous path. The final request used the same stub as the first
mapping. Its arguments were `[0, 1104, 3, 0x22, 0xffffffff, 0]`.
The first mapping and both pointers to it were still live. The
registered thread ID word remained 1 through retirement at sequence 9.
The guest retired all three tasks and restored its allocator counts.

## Reproduction checks

At both memory sizes, TCG produced 108 serial records in 87,952 bytes.
The longest record occupied 1,777 bytes before the line ending.
The existing 96 KiB transcript and 4 KiB record limits still fit.
Missing firmware input, the Linux firmware name, a one-byte truncation
and a one-byte change each stopped the guest before its first linker call.

KVM and TCG reached the same ninth request at both memory sizes. The
Djinn, debugger and standalone TCG logs matched byte for byte. Two
builds produced identical disk images, payloads, writable data, plans,
stacks and source images. The observer ELF files matched after removing
debug information. Offline replay rejected 94 altered histories,
including a shortened result and unexpected payload or digest fields.

With RDRAND masked, seven launches completed and the eighth stopped
with `android_entropy_unavailable`. There was no entropy receipt.
The host tests separately exhausted the retry budget at each of the
five word positions and checked that the entire buffer was cleared.

The next test needs a second mapping while preserving the 12 KiB
thread allocation. Its requested length fits in one page. The
allocation and its effect on Bionic remain unverified.
