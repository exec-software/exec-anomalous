---
title: "Anomalous — Android 16 linker additional stacks"
date: 2026-12-28
tags: [android, ndk, bionic, elf, x86-64, qemu, tls, memory]
status: measured
---

# Android 16 linker additional stacks

The twelfth launch returned `0x180000000` from Bionic's 48 KiB mapping
request. The linker immediately asked to remove access to the first
16 KiB. Anomalous held that request with the permissions unchanged.
The API 35 program remained mapped without reaching its entry.

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0263-map-the-android-linker-additional-stacks.md) ·
[Previous launch](2026-12-27%20Android%20Linker%20Scheduler.md)

## Baseline after the repository change

The new public history included the first eight launches. Restoring
the second mapping, its label and the current-thread scheduling reply
reproduced all 180 serial records of the eleven-launch test byte for
byte at both 96 and 320 MiB. The twelve-launch test preserved the first
eleven interpreter traces.

## What changed at the boundary

The guest refused the shorter 16 KiB proposal, retained the correct
48 KiB proposal across a duplicate and rejected a completion with the
random-state address. The observer then returned the third base on the
same ticket and checked receipt 12 before holding the next request.

| Sequence | SYSCALL address | RSP | R11 | Twelfth launch |
| --- | --- | --- | --- | --- |
| 11 | `0x600bcef5` | `0x7fff0000e908` | `0x246` | Returned `SCHED_OTHER` |
| 12 | `0x600bc678` | `0x7fff0000e928` | `0x246` | Returned `0x180000000` at `0x600bc67a` |
| 13 | `0x600bc095` | `0x7fff0000e928` | `0x246` | Held `mprotect` with RCX equal to `0x600bc097` |

The three inputs to syscall 10 were `[0x180000000, 16384, 0]`. The
other three argument slots are zero in the public record. FS remained
at `0x7fff0000fe28`.

## Live checks

At both RAM sizes the debugger checked 203 user stops, nine supervisor
entries and 88 system calls across twelve launches. All 49,152 bytes
were zero both at the mapping return and at the protection request.
The full 12,288-byte thread allocation and the 4,096-byte random-state
page matched their previous contents. The thread control block, guard,
links, registered word and label also survived.

The third allocation added twelve data frames, four table frames and
two leases. Each launch retired three tasks and restored the original
allocator counts. The final launch made 13 raw calls, received 12
results and recorded 64 native operations. The observer occupied
4,050 of its 4,096 executable bytes.

## Repeatability

With TCG block chaining disabled the last launch ran 5 more blocks
than its predecessor, reaching 15,081. At both RAM sizes, the 208 records
occupied 181,939 bytes under TCG and 181,940 under KVM with CRLF endings.
The longest record measured 1,818 bytes before its line ending.

Two builds produced identical disk images. Standalone, debugger and
Djinn TCG recordings matched at each RAM size. Replay accepted the
independent KVM logs, refused all ten older transcript versions and
rejected 379 altered histories per size. These included a substituted
base, a lost lease, changes to the protection range and nonzero private
register slots. Missing, misnamed, truncated or changed firmware stopped
before the first call. With RDRAND masked the eighth launch stopped
before writing to the caller.

The next experiment will protect just the first four pages. The
interpreter's success path prepares a 32 KiB alternate signal stack.
That path remains untested in the guest.
