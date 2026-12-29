---
title: "Anomalous — Android 16 linker alternate signal stack"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Android 16 linker alternate signal stack

The fourteenth launch returns zero from `sigaltstack`. Bionic saves
the base of the 48 KiB allocation in the initial thread and asks to
name the usable 32 KiB `thread signal stack`. The name request stays
pending. The supervisor retires the binding before releasing the pages.

[Decision](../../docs/adr/0270-register-the-android-linker-signal-stack.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20Stack%20Guard.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/317280ca446f224c0a0a29f25936c910e876bc07/README.md) ·
[Code tested](https://github.com/exec-software/exec-anomalous/commit/4b92114b06959c07eb8b0c4c3581d60e8de1e65d)

## Live observations

In separate QEMU TCG boots at 96 and 320 MiB, the debugger stopped at
the third invocation of the guard request and followed the caller to
the new boundary. RSP stayed at `0x7fff0000e928` at each system call.

| Sequence | Instruction | Result |
| --- | --- | --- |
| 13 | `0x600bc095` | `mprotect` returned zero at `0x600bc097` |
| 14 | `0x600bbe75` | `sigaltstack(0x7fff0000e930, NULL)` returned zero at `0x600bbe77` |
| 15 | `0x600bbe18` | `prctl` requested the label at `0x600089c6` and stayed pending |

The 24 bytes directly above the return address described a stack at
`0x180004000`, flags zero and length 32,768. The observer read the
descriptor once. A result of 1 left the same request pending. The
supervisor reread the descriptor under the prepared reply before
accepting zero. The caller's input bytes were unchanged on return.

At the third stop in the table the thread's allocation field contained
`0x180000000`. The naming request used the registered base and size.
The debugger checked the live label including its NUL. Reads at both
ends of all four guard pages still failed. The entire suffix was
readable. The thread control block, earlier mappings, registered word
and random-state name matched their values before protection.

## Comparison

Each live TCG boot produced 270 records and 241,295 bytes. The first
230 Android records matched all thirteen earlier launches. Usable
memory fell by 4,096 bytes compared with the guard image. The two
boots began with 24,090 and 81,434 free frames respectively and
restored their own starting counts.

The final launch made 15 raw calls, received 14 results, used 71 native
operations and retired three tasks. Across all fourteen launches the
guest made 117 raw calls, received 103 results and used 566 native
operations. The observer used 4,003 of its 4,096 executable bytes.
Sharing the receipt and name checks and optimizing this build for size
left 93 bytes free.

The independent freestanding API 35 test reached the Rust editor and
passed its public frame check at both memory sizes. The dynamically
linked program has yet to reach its entry point in Anomalous. This run
checked registration and retirement. It delivered no signal.
