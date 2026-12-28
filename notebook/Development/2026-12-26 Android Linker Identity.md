---
title: "Anomalous — Android 16 linker identity"
date: 2026-12-26
tags: [android, ndk, bionic, elf, x86-64, qemu, tls]
status: measured
---

# Android 16 linker identity

The Android 16 x86-64 linker received 1 from `getpid` and `gettid`,
then asked for 12 KiB of temporary thread storage. Anomalous stopped
at that `mmap` request. The API 35 command was mapped but did not
execute. Its successful output and exit remain observations from the
[stock Android run](2026-12-25%20Android%20NDK%20Log.md).

[Reproduction](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0232-return-the-android-initial-thread-identity.md) ·
[Previous TLS measurement](2026-12-26%20Android%20Linker%20TLS.md)

## Three launches per boot

The two earlier launches still start from the same initial stack.
The third creates a fresh caller, native observer and peer. Each guest
boot produces 28 serial records. The source remains 2,068,648 bytes and
the nine regions occupy 438 user pages. The native observer and peer
use 3,272 initialized executable bytes and 168 initialized writable bytes.

| Launch | Last request | Raw calls | Successful returns | Native calls |
| --- | --- | ---: | ---: | ---: |
| First | `ARCH_SET_FS` | 1 | 0 | 5 |
| Second | `getpid` | 2 | 1 | 11 |
| Third | `mmap` | 4 | 3 | 16 |

Every launch retired three tasks and recovered 980 data pages, 28 table
frames and 22 leases. The observer and peer retained zero FS. The
temporary caller FS base was `0x7fff0000fe28` after the first return.

## Third launch

| Request | Instruction | RSP | R11 | Result |
| --- | --- | --- | --- | --- |
| `arch_prctl` (158) | `0x600bd455` | `0x7fff0000fac8` | `0x246` | 0 |
| `getpid` (39) | `0x600bc015` | `0x7fff0000fac8` | `0x217` | 1 |
| `gettid` (186) | `0x600a39c6` | `0x7fff0000fa78` | `0x246` | 1 |
| `mmap` (9) | `0x600bc678` | `0x7fff0000e918` | `0x246` | Unanswered |

The observer first tried to complete `getpid` using the spent thread
pointer token. The gate rejected it. Retrying with no token succeeded.
Only RAX changed in each returned frame. The four pairs of scheduler
tickets were `(1, 2)`, `(3, 4)`, `(5, 6)` and `(7, 8)` in incarnation 3.
Both identity calls take no arguments, even though their saved argument
registers differ. The verifier checks the registers against this pinned
linker and checks both bytes of each syscall instruction.

## Independent checks

The image ran at 96 and 320 MiB under QEMU TCG and KVM. In separate TCG
boots a debugger observed 11 hardware breakpoint stops per RAM size.
At the first instruction after `getpid`, RAX was 1 and the two 32-bit
words at `0x6019d098` and `0x6019d09c` were still zero. By `gettid`
entry, Bionic had written 1 to both. They remained 1 at `mmap`. RAX
was 1 at `0x600a39c8`, immediately after `gettid`. The original nine
thread control block words were unchanged at all stops.

With TCG block chaining disabled, the filtered traces contained 7, 11
and 14,632 executed blocks for the three launches. Neither RAM size
showed execution in the command's text. The third trace ended at the
linker block starting at `0x600bc670`.

Four separate provisioning checks refused a missing source, the Linux
firmware name, a one-byte truncation and a one-byte change. Each stopped
before any foreign call. The retained-file verifier also rejected
matching but incorrect IDs, an earlier incarnation's tickets, omitted
refusal evidence, a claimed mapping return, a missing thread ID return,
a changed descriptor word and a lost FS base.

## Next request

The six raw `mmap` arguments were `0`, `0x3000`, `3`, `0x22`,
`0xffffffff` and `0`. The descriptor word was zero-extended. The linker
requests three private anonymous pages with read and write access.
The pinned Linux loader's initial anonymous allocation uses two pages
at a different point in startup. The Android launch has no library file
source or preceding file mapping. Its next step needs a separately
owned, zero-filled allocation with no execute permission. The stock
run next registered a thread exit word with `set_tid_address`.

[Operation 35](https://github.com/exec-software/exec-anomalous-crates-veil-protocol/blob/main/src/anonymous_mapping.rs)
can already describe this size. The [Linux reply](../../kernel/src/arch/x86_64/linux_loader_entry_runtime/anonymous_reply.rs)
expects the ordering and backing described in [ADR 0128](../../docs/adr/0128-return-the-pinned-linux-loader-unplaced-mapping.md).
Also keep the [Android stack check](../../kernel/src/arch/x86_64/linux_loader_entry_runtime/android_stack.rs)
in view. It currently rejects any added loader mapping. An Android
allocation must preserve the identity of the original stack and the
thread pointer across the new mapping.

## Qualification

All 23 Djinn targets passed, covering the 16 [repository checks](../../AGENTS.md),
the three Android targets and four Linux regressions. The full check
ran 421 commands in order followed by 16 standalone Oculus proofs.
There were 869 kernel tests with the Android feature, 957 with all
features and 585 xtask tests. The normal image excluded the Android test.
The virtual machine runs used QEMU. We did not boot the Android image
in VirtualBox.

Two independent builds produced identical boot images, deployed observer
bytes, source, plan, stack and TCG logs. The native ELF files matched
after stripping debug information. At each RAM size the first 18 records
were byte-for-byte identical to the previous two-launch capture. The
verifier now requires the complete third launch as well.
