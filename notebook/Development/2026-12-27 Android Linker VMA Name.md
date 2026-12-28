---
title: "Anomalous — Android 16 linker mapping name"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker mapping name

The tenth launch returned zero from Bionic's
`prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME, 0x140000000, 1104, "arc4random data")`.
The linker initialized its stack guard and asked for the current thread's
scheduling policy. The guest held that request. The API 35 program
remained mapped without entering its own code.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0261-name-the-android-linker-random-state.md) ·
[Previous launch](2026-12-27%20Android%20Linker%20Second%20Mapping.md)

## What changed at the boundary

The observer first proposed 1 as the result. The supervisor refused it
without naming the allocation or advancing the caller. On the zero reply
it copied the 16-byte label from `0x60001789` and attached it to the live
allocation. The successor ticket revalidated the label before retirement.
All ten launches retired three tasks each and restored allocator counts.

| Sequence | SYSCALL address | RSP | R11 | Tenth launch |
| --- | --- | --- | --- | --- |
| 9 | `0x600bc678` | `0x7fff0000e8a8` | `0x246` | Returned `0x140000000` |
| 10 | `0x600bbe18` | `0x7fff0000e8a8` | `0x246` | Returned zero at `0x600bbe1a` |
| 11 | `0x600bcef5` | `0x7fff0000e908` | `0x246` | Held `sched_getscheduler(0)` with RCX equal to `0x600bcef7` |

## Independent observations

At 96 and 320 MiB, the debugger checked 145 user stops and seven
supervisor entries across ten launches. The tenth launch made 11 raw
calls and received ten results. The observer and peer made 55 native
calls. The observer occupied 4,044 of its 4,096 executable bytes.

On the naming return the whole state page was still zero and the
original 12,288 bytes of thread storage were unchanged. Before the
scheduler query, Bionic installed the state address and its offset of
16 at `0x6019de30` and `0x6019de38`. It wrote inside the requested range.
The 2,992 bytes of page padding remained zero.

The first run failed the unchanged-stack check. The pinned interpreter
loads its global guard at `0x600978f7` and stores it at offset 40 in the
TCB at `0x600978fa`. At the scheduler query, the eight bytes in that
slot matched the global at `0x6019d080`. The other 64 bytes of the
original witness were unchanged. The debugger recorded comparison
results only after the random draw. The public record also omits
unrelated register values on the one-argument scheduler query.

## Reproduction checks

The earlier nine linker traces matched the previous test. The tenth
launch added 327 translation blocks after the naming call, reaching
15,063 with TCG block chaining disabled. At both RAM sizes the 154
records occupied 130,979 bytes under TCG and 130,980 under KVM with
CRLF line endings. The longest record measured 1,777 bytes before its
line ending. Both accelerators reached the same scheduler query.

Two builds produced identical disk images. The standalone, debugger
and Djinn TCG logs matched at each memory size. The verifier also
accepted the independent KVM logs and refused the previous eight
versions of the Android linker transcript.

Replay rejected 208 altered histories, including name truncation,
changes to the terminating zero, mismatched mapping ownership, an early
registration retirement and nonzero private register slots. Missing,
misnamed, truncated and changed firmware stopped before the first call.
With RDRAND masked at either RAM size, the first seven launches completed
and the eighth stopped before the stack write.
