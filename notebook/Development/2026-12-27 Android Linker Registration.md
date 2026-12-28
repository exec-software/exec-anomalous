---
title: "Anomalous — Android 16 linker thread registration"
date: 2026-12-27
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker thread registration

The Android 16 x86-64 linker registered the four-byte ID word at
`0x6019d098` and received 1 from both `set_tid_address` and its next
`gettid`. It then asked whether it could read `/dev/urandom`. The
observer held that request. The API 35 command remained mapped and
its entry point did not execute.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0234-register-the-android-linker-exit-word.md) ·
[Previous mapping measurement](2026-12-27%20Android%20Linker%20Mapping.md)

## Six launches per boot

The 96 and 320 MiB TCG guests used the same 2,068,648-byte source.
The observer and peer shared a native image with 3,480 initialized
executable bytes and 168 initialized writable bytes. Compared with the
previous build, the test kernel left two fewer free frames at boot.
All Android records for the first four launches matched the previous
checkpoint at both memory sizes.

| Launch | Held request | Raw calls | Returns | Native calls | Executed linker blocks |
| --- | --- | ---: | ---: | ---: | ---: |
| First | `ARCH_SET_FS` | 1 | 0 | 5 | 7 |
| Second | `getpid` | 2 | 1 | 11 | 11 |
| Third | `mmap` | 4 | 3 | 16 | 14,632 |
| Fourth | `set_tid_address` | 5 | 4 | 22 | 14,640 |
| Fifth | Second `gettid` | 6 | 5 | 29 | 14,667 |
| Sixth | `faccessat` | 7 | 6 | 32 | 14,683 |

With QEMU translation block chaining disabled, the fifth launch
repeated the fourth launch's exact path and executed 27 more blocks.
The sixth launch added another 16. No block started in the command's
executable region. All three tasks retired in each launch. The guest
restored the original page tree, allocator counts and CPU state.

## Two allocations

The word belongs to the interpreter load from `0x6018c000` up to
`0x601a9000` exclusive. It held 1 before the first proposal. The
observer first proposed the base of the new 12 KiB allocation at
`0x100000000`. This address passed the writable preflight but fell
outside the interpreter region. The observer then staged the real
address, repeated that stage, tried the previous mapping token and
tried a result of 2. The only accepted completion used token 5 and
result 1. A later attempt to use token 5 on the scalar `gettid`
also failed. Each refusal preserved the original suspended request.

The supervisor observed the same value at commit and at retirement.
In the fifth launch the registration ended at sequence 6. In the
sixth it survived a further reply and ended at sequence 7. These
launches have a single caller. They exercise neither a shared thread
exit nor a futex wake.

## Independent observation

GDB stopped each TCG boot at 56 user instructions and stepped three
terminal syscalls into the supervisor. All 25 request observations
agreed with the serial records. The two cached 32-bit IDs, nine thread
control block words, three pointers and saved registers matched across
RAM sizes. The 12 KiB mapping contained only zeros at the sampled
returns from `mmap` and subsequent syscall stops.

| Sequence | SYSCALL address | User RSP | R11 | Observed outcome in the sixth launch |
| --- | --- | --- | --- | --- |
| 5 | `0x600bd395` | `0x7fff0000e938` | `0x213` | Returned 1 at `0x600bd397` |
| 6 | `0x600a39c6` | `0x7fff0000e8d8` | `0x246` | Returned 1 at `0x600a39c8` |
| 7 | `0x600bc455` | `0x7fff0000e918` | `0x246` | Held with RCX equal to `0x600bc457` |

The final syscall number was 269. RDI contained the zero-extended
32-bit value `0xffffff9c` for `AT_FDCWD`. RSI pointed to `0x6000ab26`,
where the debugger read the 13 bytes of `/dev/urandom` including its
terminating zero. RDX held 4 for `R_OK`. FS stayed at `0x7fff0000fe28`.

## Reproduction checks

Each TCG transcript contained 70 records in 53,324 bytes. The longest
record occupied 1,777 bytes before its line ending. Both debugger runs
reproduced the corresponding TCG serial log byte for byte. Missing
firmware input, the Linux input name, a one-byte truncation and a
one-byte change all stopped boot before the first linker call.

KVM reached the same stop at both RAM sizes. A first 96 MiB run
timed out at 180 seconds after four launches. Repeating with a longer
host deadline and the same disk image completed all six. The regular
Djinn TCG smoke test passed with its existing deadline.

Two independent builds produced identical boot images, observer payloads,
writable data, source, plan and initial stack. The observer ELF files
matched after stripping debug information. The retained-input verifier
accepted each original log and rejected 34 altered histories and all
four earlier transcript versions. The normal image excluded the test
supervisor.

## Next request

Read the bounded pathname under the live suspended call and let the
observer decide the access check. The [stock emulator](2026-12-25%20Android%20NDK%20Log.md)
returned success and next requested 40 bytes with `GRND_NONBLOCK`.
The Anomalous guest has yet to reach that request. Keep deterministic
test data separate from real entropy.
