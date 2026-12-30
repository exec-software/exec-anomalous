---
title: "Anomalous — Android 16 linker stack guard"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Android 16 linker stack guard

Bionic accepted the guard on the third anonymous allocation and
asked to use the remaining 32 KiB as an alternate signal stack.
The thirteenth launch ends with that request pending.

[Decision](../../docs/adr/0267-protect-the-android-linker-stack-prefix.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20Additional%20Stacks.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md)

## At the two calls

| Sequence | Instruction | User stack pointer | Result |
| --- | --- | --- | --- |
| 13 | `0x600bc095` | `0x7fff0000e928` | `mprotect(0x180000000, 16384, PROT_NONE)` returned zero at `0x600bc097` |
| 14 | `0x600bbe75` | `0x7fff0000e928` | `sigaltstack(0x7fff0000e930, NULL)` held with RCX equal to `0x600bbe77` |

The observer tried result 1 first. The guest denied that completion
without consuming the ticket. Before accepting zero, it checked that
all twelve pages still permitted writes. The successor carried two
public arguments. The other four argument slots and six unrelated
saved registers were zero in the public record.

## Independent observations

In separate TCG boots at 96 and 320 MiB, the debugger stopped on
the second invocation of the protection call, at its return and at
the following system call. All 49,152 bytes were initially zero.
After the return, virtual reads at both ends of each of the four
guard pages failed. The complete suffix remained readable. The
thread control block, two earlier allocations, registered word and
name were unchanged. The suspended-copy checks also confirmed write
access to each page of the suffix.

At the last stop the descriptor's base was `0x180004000`, its flags
were zero and its size was 32,768 bytes. No registration has occurred.
The next step is to validate the descriptor against the retained
mapping and bind its lifetime to the caller.

## Comparison

The two Djinn TCG runs each emitted 238 records and 210,600 bytes.
All 200 Android records from the first twelve launches matched the
previous run at the corresponding memory size. The two boot memory
records reflected 8 KiB less usable memory in the new test image.
Free frames increased from 24,091 to 81,435 between the two sizes,
a difference of 57,344 frames. The debugger runs reproduced both
new serial logs byte for byte.

TCG execution traces also matched the earlier twelve paths. The final
launch followed 15,086 translation blocks. Its five additional blocks
started at `0x600bc097`, `0x600bc0a8`, `0x60097b22`, `0x60097b27`
and `0x600bbe70`. The last block contained the signal stack request.

The same disk passed KVM with the host CPU at both sizes. The firmware
reported ten memory regions on KVM and eight on TCG. Each launch reported
the corresponding AMD or Intel vendor. All other fields matched, including
every reply, the two pending pointers and the retirement counts.

The final launch made 14 raw calls, received 13 results and used 67
native operations. All three tasks retired. Across the thirteen
launches the guest recorded 102 raw calls and 495 native operations.
The observer occupied 4,079 of the 4,096 executable bytes. A larger
observer will need a reviewed change to its memory budget or a smaller
implementation.

The separate freestanding API 35 program reached the Rust editor and
passed the public frame check. The dynamically linked program still
has no entry or output in this guest.
