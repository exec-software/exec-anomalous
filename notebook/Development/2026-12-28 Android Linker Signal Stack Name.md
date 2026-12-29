---
title: "Anomalous — Android 16 linker signal stack name"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Android 16 linker signal stack name

The fifteenth launch names the registered 32 KiB span and reaches the
linker's request for read-only protection. The guest leaves the request
pending and retires all three tasks.

[Decision](../../docs/adr/0272-name-the-android-linker-signal-stack.md) ·
[Previous launch](2026-12-28%20Android%20Linker%20Signal%20Stack.md) ·
[Fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/a417407d5d580c2526723fc1e23ec9632fc12200/README.md) ·
[Code tested](https://github.com/exec-software/exec-anomalous/commit/93bdf7b3a01c9a24dba879264ea77826a5297025)

## Live observations

At both 96 and 320 MiB, a debugger followed the fourth invocation of
the stack guard request through the following calls in QEMU TCG.

| Sequence | Instruction | Observed result |
| --- | --- | --- |
| 13 | `0x600bc095` | The first four pages became inaccessible. The remaining eight stayed readable. |
| 14 | `0x600bbe75` | `sigaltstack` returned zero and left the 24-byte descriptor unchanged. |
| 15 | `0x600bbe18` | `prctl` selected `0x180004000` and 32,768 bytes. RAX was zero at `0x600bbe1a`. |
| 16 | `0x600bc095` | `mprotect` requested `PROT_READ` on 40,960 bytes starting at `0x60180000`. |

The observer first proposed result 1 at sequence 15. The guest
rejected it and retained the same pending call. Under the prepared
zero reply the supervisor checked the exact registration and label.
At the next call the debugger found the same 20 bytes at `0x600089c6`,
including the NUL. The earlier allocations, random-state name,
registered word and thread control block matched their values before
the guard was installed. Reads at both ends of each guard page failed.

The interpreter has a writable load segment at offset `0x180000`
with 38,840 file bytes and 40,960 memory bytes. Its GNU RELRO header
describes the same span. Adding the interpreter bias of `0x60000000`
gives Bionic's exact request. RSP was `0x7fff0000e8b8`. The projected
return frame pointed at `0x600bc097` and remained unchanged.

## Comparison

Both debugger runs produced 304 records and 274,120 bytes each. The
first 262 Android records matched the fourteen-launch baseline.
The test image used one additional 4 KiB page. The two boots began
with 24,089 and 81,433 free frames and restored those counts.

The final launch made 16 raw calls, received 15 results and used 74
native operations. Across all launches the corresponding totals were
133, 118 and 640. The observer used 3,996 of its 4,096 executable bytes.

The guest has yet to apply the protection request, deliver a signal
or enter the dynamically linked API 35 program.
