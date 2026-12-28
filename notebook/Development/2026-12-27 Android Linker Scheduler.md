---
title: "Anomalous — Android 16 linker scheduling policy"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory, scheduler]
status: measured
---

# Android 16 linker scheduling policy

In the eleventh launch Bionic received `SCHED_OTHER` (0) from
`sched_getscheduler(0)`. The linker requested another 48 KiB for
additional stacks. The guest held the request and retired all three
tasks. The API 35 program remained mapped without reaching its entry.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0262-return-the-android-linker-scheduling-policy.md) ·
[Previous launch](2026-12-27%20Android%20Linker%20VMA%20Name.md)

## What changed at the boundary

The observer first proposed a result of 1. The supervisor refused it
without advancing the ticket or changing the caller. The observer
returned 0 on the same request, checked receipt 11 and held sequence 12.

| Sequence | SYSCALL address | RSP | R11 | Eleventh launch |
| --- | --- | --- | --- | --- |
| 10 | `0x600bbe18` | `0x7fff0000e8a8` | `0x246` | Named the second allocation |
| 11 | `0x600bcef5` | `0x7fff0000e908` | `0x246` | Returned zero at `0x600bcef7` |
| 12 | `0x600bc678` | `0x7fff0000e928` | `0x246` | Held `mmap` with RCX equal to `0x600bc67a` |

The mapping arguments were `[0, 49152, 3, 34, 0xffffffff, 0]`.
Bionic requested a private anonymous read/write mapping with no address
hint. It set the low 32 bits of the descriptor register and cleared the
high half. Replay checks the full register value.

## Live observations

At both 96 and 320 MiB, GDB checked 173 user stops and eight supervisor
entries across eleven launches. At the scheduler return and the held
mapping, the original 12,288 bytes of thread storage and the 4,096-byte
state page matched the snapshots at the query. The 72-byte thread
control block, its guard, the registered word, the thread links and the
name remained intact. FS stayed at `0x7fff0000fe28`.

The final launch made 12 raw calls and received 11 results. The observer
and its peer made 58 native calls. The observer used 4,073 of the 4,096
executable bytes. Each launch restored the allocator counts.

## Reproduction checks

The first ten TCG traces matched the earlier test. The final launch
added 13 translation blocks after the scheduler call, reaching 15,076
with block chaining disabled. Both RAM sizes produced 180 records,
155,328 bytes under TCG and 155,329 under KVM with CRLF endings.
The longest record measured 1,778 bytes before its line ending.

Independent builds produced identical disk images. Standalone, debugger
and Djinn TCG recordings matched at each RAM size. Replay also accepted
the KVM records and refused the nine earlier transcript versions.
At each size the verifier rejected 284 altered histories, including
a different policy, an early retirement, unexpected register values
and changes to the mapping length or descriptor. Missing, misnamed,
truncated and changed firmware stopped before the first call. With
RDRAND masked the first seven launches passed and the eighth stopped
before writing to the caller.

## Next experiment

The pinned interpreter's `__init_additional_stacks` calls `mmap` at
image offset `0x97b05`. On the success path the code at `0x97b13`
loads a length of 16 KiB, clears the protection argument and calls
`mprotect` at `0x97b1d`. The following code prepares a 32 KiB alternate
signal stack. These are observations from disassembly. The guest still
needs to allocate the 48 KiB region before it can reach those calls.
