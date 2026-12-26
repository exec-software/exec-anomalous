---
title: "Anomalous — Linux echo reaches the heap query"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, clock]
status: measured
---

# Linux echo reaches the heap query

The second unchanged command, `/usr/bin/echo Anomalous`, reaches `main`
and enters libc's allocation path. The final observed request is a
query for the current break. The application has yet to write to stdout or
exit. The [true exit test](2026-12-21%20Linux%20True%20Exit%20Log.md)
remains an independent regression.

[ADR 0207](../../docs/adr/0207-sample-monotonic-time-for-linux-echo.md)
describes the native clock service and its Linux translation. The
public branch `codex/linux-loader-echo` includes the second launch in
`cbadce2`, the entropy fallback in `4f03efa`, the first clock sample
in `0df992c` and the repeated read in `dae1db6`. Commit `52c2d5b`
keeps build-profile selection consistent before and after Cargo expands
the echo dependency on the loader.

## Launch and execution evidence

The echo plan starts with two arguments and an empty environment.
It maps ten pages for echo, 58 for the interpreter and 16 for the
stack. The initial stack pointer is `0x7fff0000fe90`. Echo's RELRO
page begins at `0x40008000`. Libc receives both 64 KiB limits at
`0x7fff0000fa90` on call 25. The program's initial break is
`0x4000a000`.

The ELF entry offset is `0x3010`. The startup code at `0x3028` loads
RDI from `0x302f - 0xb5f = 0x24d0` and calls through the
`__libc_start_main` relocation at `0x8fb8`. With the program bias
of `0x40000000`, the filtered QEMU trace recorded `0x40003010`
followed by `0x400024d0` in each of the four launches. This separate
trace establishes execution of the program between libc calls.

| Scenario | Calls | Replies | Native operations | Context queries | Held request |
| --- | ---: | ---: | ---: | ---: | --- |
| 21 | 26 | 25 | 984 | 41 | `getrandom(0x10020b178, 8, 1)` |
| 22 | 27 | 26 | 988 | 43 | `clock_gettime(1, 0x7fff0000fba0)` |
| 23 | 28 | 27 | 1,010 | 45 | The same clock query again |
| 24 | 29 | 28 | 1,032 | 47 | `brk(0)` |

Each launch ends with one suspended request. Only a committed return
delivers a result. Scenario 21 leaves the entropy query pending.
The next three launches deliver the full-width `-ENOSYS` result for
that query without writing random bytes. The Linux veil then sees
the clock wrapper at `0x1000eca7d`. The 16-byte output begins eight
bytes above the saved stack pointer.

Each completed clock read rejects three sample attempts with a stale
sequence, a nonzero reserved word or a duplicate request. The output
path rejects one premature completion, eight invalid stages and four
invalid completions. The final launch writes both timespecs into the
same buffer using separate authorizations. Its second preimage equals
the first committed output. Libc then issues syscall 12 with a zero
first argument at `0x10011da49`. A peer runs, all three tasks retire
and the guest reports resource restoration.

## Replay

Use the [reviewed Linux inputs](../../readme.md#pinned-linux-regression-inputs).
Keep the same 16-byte `ANOMALOUS_LINUX_LOADER_RANDOM` file for image
comparisons. Replay each transcript against the files from its build.

```sh
make linux-loader-echo-smoke
cargo xtask verify-linux-loader-echo-transcript build/qemu_linux_loader_echo_96M.log
cargo xtask verify-linux-loader-echo-transcript build/qemu_linux_loader_echo_320M.log
make linux-loader-entry-smoke
```

For the independent execution trace, run the following from the
repository root. The QEMU test device reports 33 on success. The
trace filter below selects only the entry and main addresses.

```sh
(
  set -eu
  status=0
  qemu-system-x86_64 -accel tcg -machine q35 -m 96M -cpu Nehalem \
    -drive format=raw,file=build/linux-loader-echo-test.img -snapshot \
    -no-reboot -display none -monitor none -serial stdio \
    -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
    -fw_cfg name=opt/anomalous-linux-source,file=build/linux-loader-echo/source.bin \
    -fw_cfg name=opt/anomalous/linux-loader-file-source,file=build/linux-loader-echo/file-source.bin \
    -d exec -dfilter 0x40002000..0x40005fff -D build/echo-exec.log \
    > build/echo-serial.log || status=$?
  test "$status" -eq 33
  cargo xtask verify-linux-loader-echo-transcript build/echo-serial.log
  readelf -h build/linux-loader-echo/echo.elf | grep 'Entry point'
  objdump -d --start-address=0x3010 --stop-address=0x3036 build/linux-loader-echo/echo.elf
  readelf -rW build/linux-loader-echo/echo.elf | grep __libc_start_main
  grep -E '^Trace .*/000000004000(3010|24d0)/' build/echo-exec.log
)
```

## Guest measurements

All four boots used identical disk and firmware inputs. Each produced
327 serial records with 110 syscall observations and 106 replies.
Increasing the guest RAM added 57,344 free frames on each engine.
The clock counts delivered timer ticks. Timing varies with execution
speed, so replay checks each conversion and the order within its boot.

| Engine | RAM in MiB | Serial bytes | First tick in scenario 24 | Second tick in scenario 24 |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 356,701 | 3,767 | 3,791 |
| TCG, Nehalem | 320 | 356,695 | 500 | 539 |
| KVM, host CPU | 96 | 356,706 | 30,782 | 30,917 |
| KVM, host CPU | 320 | 356,703 | 31,001 | 31,162 |

The replay verifier rejected 104 altered copies of the 96 MiB TCG
transcript. These included coordinated register changes, duplicate
samples, an invented timespec, mismatched correlations and a change
that made the first launch with a clock reply report a later time
than the next launch. The 106 focused loader verifier tests passed.

## Regression and timing observations

Clean builds reproduced both boot images, their firmware inputs, the
initial stacks and the native load segments. The two direct smoke commands
each passed at 96 and 320 MiB on the corrected source. Both verifiers
accepted all four logs for their own program and rejected
all four from the other profile. The `true` runs kept all 348 syscall
observations, 326 replies, stack limits, containment results and the
accepted zero exit from the preceding checkpoint on the same engine
and RAM size. The echo syscall observations and terminal outcomes agreed
across engines. The saved frames include a time-dependent register in
the second clock wrapper. Check preservation across that suspension
against the caller's live frame.

Two extra echo boots under heavy TCG host load stopped with
`loader_timer_progress_budget`. One stopped before the first launch
reported its result and the other after scenario 21. A separate
`true` boot stopped after scenario 20. Instruction-count timing
also hit the same limit in two echo trials. These runs failed.
The guest stops at 10,000 consecutive timer entries without synchronous
progress. We kept the bound and repeated the normal TCG boots with
the same image and firmware inputs. The traced echo retry at each RAM
size reached entry and main four times and passed the serial verifier.

The full host-tool suite initially exposed 11 selection failures.
A direct echo feature list must exclude the same lower-priority
payloads as the list with the loader dependency expanded. After the
fix all 558 host-tool tests passed. Each loader kernel profile passed
789 tests and the all-feature kernel passed 879.

All 454 commands in `make check` passed in order. All 15 required
standalone targets and 23 additional regression runs passed on the
same source. The write and zero mapping smoke tests passed. The separate
Antimatter comparison retained keyboard selection and scrolling in
the reader. Its editable session checked both turns, continuation,
two refused saves and exact three-page cold reopen. VirtualBox was
unavailable because this session lacked access to its kernel driver.

## Next comparison

Keep the current stopping points. Compare the held break query with
the break established at launch and returned to the interpreter on
call 1. Check the actual next request before granting any heap growth.
The output target is the ten bytes `Anomalous\n`,
followed by an accepted zero exit. The echo veil's executable segment
ends at `0x407e99`, leaving 359 bytes in its current eight-page range.
The transcript uses all 327 records in its profile budget.
