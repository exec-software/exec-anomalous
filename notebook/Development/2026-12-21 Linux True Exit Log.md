---
title: "Anomalous — Linux true reaches main and exits"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, exit]
status: measured
---

# Linux true reaches main and exits

[ADR 0206](../../docs/adr/0206-return-the-stack-limit-and-retire-the-linux-caller.md)
extends the [three launch protections](2026-12-21%20Linux%20Loader%20Launch%20RELRO%20Log.md).
The public branch `codex/linux-loader-stack-limit` contains the stack
policy in `96a71d5`, the exit policy in `406e3ff` and the guest and
verifier changes in `238ed1c`.

## From the stack query to main

The unchanged interpreter, libc and `/usr/bin/true` started from the
same reviewed inputs as the previous checkpoint. Scenario 20 still
stops in libc at `0x10011d492`. Scenario 21 answers that exact
`prlimit64(0, RLIMIT_STACK, NULL, 0x7fff0000faa0)` call. Its output
starts eight bytes above RSP. The original stack covers
`0x7fff00000000..0x7fff00010000`. The staged and delivered bytes both
encoded 65,536 twice. One early completion, eight invalid stages and
four invalid completions left the output and authority intact.

We traced the executable separately because the syscall log alone
cannot show which user instructions ran between the two libc calls.
The ELF header gives entry offset `0x19f0`. The load bias is
`0x40000000`. At offset `0x1a08` the entry stub loads RDI from the
RIP-relative address `0x1a0f - 0x57f = 0x1490`. The indirect call
uses the `__libc_start_main` relocation at `0x5fb8`. This identifies
`main` even with the executable's local symbols stripped. The first
filtered QEMU execution record hit `0x400019f0`. The seventh hit
`0x40001490`.

Libc then executed syscall 231 at `0x1000ee31b` with status zero.
The last scenario recorded 26 calls, 25 replies, 984 native operations
and 41 context queries. The exit receipt identifies the held request
and both retired participants. An independent peer ran before final
cleanup. No return frame or 26th reply was delivered to the program.

## What changed after startup

A diagnostic run found nine changed bytes in libc's fifth writable-data
page after resumption. This page lies outside its four-page RELRO range.
The final comparison checks all 12 data pages across permission changes,
each translation path at termination and the seven read-only pages byte
for byte. The earlier scenarios keep their original comparison lengths.

The thread's private TID word still reads one at retirement. No other
thread can observe it. There is no shared clear-and-wake or robust-list
recovery in this experiment.

## Replay

Use the [reviewed Linux inputs](../../readme.md#pinned-linux-regression-inputs).
To compare builds, retain the same 16-byte `ANOMALOUS_LINUX_LOADER_RANDOM`
file. Verify each log with the artifacts that generated it.

```sh
make linux-loader-entry-smoke
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_96M.log
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_320M.log
```

To check program execution independently, keep those artifacts and run
this additional TCG boot from the repository root. The QEMU test device
reports 33 on success. The guest program's exit status is zero.

```sh
(
  set -eu
  status=0
  qemu-system-x86_64 -accel tcg -machine q35 -m 96M -cpu Nehalem \
    -drive format=raw,file=build/linux-loader-entry-test.img -snapshot \
    -no-reboot -display none -monitor none -serial stdio \
    -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
    -fw_cfg name=opt/anomalous-linux-source,file=build/linux-loader-entry/source.bin \
    -fw_cfg name=opt/anomalous/linux-loader-file-source,file=build/linux-loader-entry/file-source.bin \
    -d exec -dfilter 0x40001000..0x40004fff -D build/true-exec.log \
    > build/true-serial.log || status=$?
  test "$status" -eq 33
  cargo xtask verify-linux-loader-entry-transcript build/true-serial.log
  readelf -h build/linux-loader-entry/true.elf | grep 'Entry point'
  objdump -d --start-address=0x19f0 --stop-address=0x1a16 build/linux-loader-entry/true.elf
  readelf -rW build/linux-loader-entry/true.elf | grep __libc_start_main
  grep '^Trace ' build/true-exec.log
)
```

Read the guest PC after the first slash inside the brackets. Ignore
the host block addresses and the unfiltered block-link messages.

## Guest measurements

All four runs used the same disk image and two firmware inputs.
The independent build reproduced the image and both native load segments.
The program, interpreter and libc matched the reviewed files byte for
byte. The QEMU execution trace was collected separately under TCG.

| Engine | RAM in MiB | Serial records | Serial bytes | Program status |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 1,035 | 1,137,344 | 0 |
| TCG, Nehalem | 320 | 1,035 | 1,137,335 | 0 |
| KVM, host CPU | 96 | 1,035 | 1,137,344 | 0 |
| KVM, host CPU | 320 | 1,035 | 1,137,344 | 0 |

At equal RAM sizes the syscall boundaries, replies, stack delivery,
exit receipt, terminal copies, containment and outcomes agree across
engines. All RELRO paths agree. Some live libc and interpreter digests
differ between engines. Each protected prefix kept its own bytes and
digest throughout the change and through retirement. Increasing RAM
added 57,344 free frames on both engines.

## Regression coverage

Each of the first 21 scenarios retained the earlier syscall boundaries,
replies, terminal copies, containment and outcomes on the same engine and
RAM size. These include 322 observations and 301 replies. The replay
verifier accepted the two original TCG logs and the independent 96 MiB
execution run. It rejected all 44 altered copies of each, including a
fabricated 26th reply, changed status, stale correlation, changed limit
bytes and coordinated edits to the registers and request.

The focused runs passed 183 protocol tests, ten stack and mapping tests
and 101 loader verifier tests. The loader-feature kernel run passed 786
tests. All 450 commands in `make check` passed, including 876 all-feature
kernel tests and 550 xtask tests. The 15 required targets, 23 additional
regressions and both separate mapping smokes passed. The native Antimatter reader
and two-turn comparison retained keyboard selection, scrolling, continuation,
two refused saves and exact three-page cold reopen.

## Next comparison

A silent program proves startup and termination. For an observable
result, try a second reviewed command with a short, known output.
A local `readelf` inspection of `/usr/bin/echo` found four load segments,
13 program headers, the same interpreter path and only libc as a needed
library. At the current bias the program would enter at `0x40003010`.
Its ten pages would raise the original launch from 81 to 84 pages.
Its executable RELRO page starts at `0x40008000`.

These are host observations. We have yet to admit or run that image.
Its own reviewed hash, launch layout, argument vector and protection
range need a separate profile. Keep the original inputs and expectations
for `true`. Observe the new program's requests before deciding which
service to add first.

The current transcript consumes 1,035 of 1,040 records within a 1,128 KiB
byte budget. The executable segment of the veil ends at `0x407f39`,
leaving 199 bytes in its eight pages. Check both limits before extending
the proof.
