---
title: "Anomalous — Linux echo reaches its fallback allocation"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, clock]
status: measured
---

# Linux echo reaches its fallback allocation

The unchanged `/usr/bin/echo Anomalous` now receives 30 replies in its
last launch. Libc asks to extend the heap, sees the unchanged break
and tries a 1 MiB anonymous mapping. That call remains suspended.
There is no new heap memory, output or echo exit.

[ADR 0208](../../docs/adr/0208-preserve-the-linux-echo-break-on-refused-growth.md)
records the return policy. The public branch `codex/linux-echo-break`
adds the second query in `61ef21b`, `d43c6fc` and `5e72643`. Commit
`205b44e` changes the shared mapping walk. Commit `56b6ec9` adds the
growth refusal and verifies the next request.

## What changed in the guest

The [first four launches](2026-12-21%20Linux%20Echo%20Startup%20Log.md)
still stop at calls 26 through 29. The two new launches each start
with the original executable, interpreter, library and arguments.
The last three launches make the change in behavior visible.

| Scenario | Calls | Replies | Native operations | Context queries | Pending request |
| --- | ---: | ---: | ---: | ---: | --- |
| 24 | 29 | 28 | 1,032 | 47 | `brk(0)` |
| 25 | 30 | 29 | 1,036 | 49 | `brk(0x4002b000)` |
| 26 | 31 | 30 | 1,040 | 51 | `mmap(0, 1048576, 3, 0x22, 0xffffffff, 0)` |

Both break calls use the instruction at `0x10011da49` and stack pointer
`0x7fff0000fad8`. The original result was `0x4000a000`. The difference
between the requested end and the current break is `0x21000`, or 33
pages. The two new replies return the original result. The number of
copy attempts stays at 187, with 169 successes and 18 rejections.
Each scalar reply has a distinct correlation and changes only RAX.

In scenario 26 the next syscall instruction is at `0x1001255ea`, with
stack pointer `0x7fff0000fac0`. The descriptor register contains exactly
`0x00000000ffffffff`. The verifier checks all six raw argument words,
the suspended frame and the absence of a return. The peer continued
running, all three tasks retired and resources were restored. The
supervisor's successful test result is separate from a process exit.

## Reproduction

Run `make linux-loader-echo-smoke` and `make linux-loader-entry-smoke`
with the [reviewed inputs](../../readme.md). Use the
[filtered QEMU trace](2026-12-21%20Linux%20Echo%20Startup%20Log.md) to
check execution independently of the serial log. The current echo image
must show `0x40003010` followed by `0x400024d0` six times. Both fresh
96 and 320 MiB traces showed those entry and main pairs. The same serial
verifier checks saved runs with
`cargo xtask verify-linux-loader-echo-transcript <log>`.

Each echo boot produces 501 records with 171 syscall observations and
165 replies. Seven clock samples must be ordered within the boot.
Three launches each write the same stack buffer twice. In each case the
second journal starts with the first committed bytes.

| Engine | RAM in MiB | Serial bytes | First tick in scenario 26 | Second tick in scenario 26 |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 546,500 | 427 | 440 |
| TCG, Nehalem | 320 | 546,506 | 420 | 432 |
| KVM, host CPU | 96 | 546,514 | 49,062 | 49,192 |
| KVM, host CPU | 320 | 546,517 | 48,995 | 49,111 |

All four guests used identical disk and firmware inputs. Each engine
gained 57,344 free frames at the larger RAM size. The original 110
syscall observations, stack limits, containment decisions and final
counts matched the four-launch run on the same engine and RAM size.
Clock ticks describe delivered interrupts in a particular boot.
They cannot be compared as elapsed wall time between machines.

All 110 focused verifier tests passed. The verifier rejected 175 altered
transcripts, including a coordinated false grant of both break replies,
a changed register preserved across the refusal, a missing reply,
reused correlations and a returned terminal request.

## Cost of checking the current mapping

The timer still validates the suspended caller before and after dispatch.
A nonleaf table walk now derives a temporary 512-bit mask from the
owner's immutable descriptors, including its alias when present. Slots
that cannot contain an entry have expected value zero. The verifier
still reads and compares every live entry. No observation is reused on
the next walk. Differential tests compare all slots of four mapping
plans with the scalar implementation, including slots 63, 64 and 511.

A host model applied all three RELRO changes, selected the caller
and performed pairs of one-byte preflights at `0x1000eca7d`. It timed
200 pairs after ten warmups per process, alternating the two builds
on the same logical CPU for 24 paired trials at size optimization.
The median paired time reduction was 37.3%. The new version was faster
in 23 trials. This measures the model's preflight work only. It excludes
interrupt handling, live hardware access, emulator overhead and serial I/O.

In a separate 96 MiB TCG test, the two scenario-26 kernels used identical
launch data, firmware files, native load segments and trace settings.
With `-accel tcg,thread=single -icount shift=0,sleep=off` the earlier
walk hit `loader_timer_progress_budget` before the first scenario
completed. The updated walk produced all 501 records, six entry and main
pairs and QEMU status 33. With `shift=2` the updated walk still hit the
limit and returned status 35. Both failed boots stopped after nine
records. The limit of 10,000 consecutive timer entries without
synchronous progress remains in force. Passing normal TCG and KVM
boots does not guarantee progress at every emulated timer rate.

## Regression checks

Clean builds reproduced both boot images, firmware inputs, initial
stacks and native load segments. The direct echo and true smoke targets
passed at 96 and 320 MiB. All syscall observations and terminal outcomes
matched their independent TCG runs. All 15 standalone repository checks
passed.

The 23 additional desktop and application checks passed. The separate
Antimatter comparison verified selection, scrolling, saving and cold
reopen for the reader. The editable session passed both turns, continuation,
two refused saves and an exact three-page cold reopen. Write and zero
mapping smoke tests passed at both RAM sizes.

Each loader profile passed 791 kernel tests. The all-feature kernel
passed 881 tests, and the host tools passed 562. The rebuilt verifier
again rejected all 175 mutations applied to the final optimized 96 MiB
TCG log.

Across TCG and KVM at both RAM sizes, the four `true` transcripts each
contained 1,035 records. The 348 syscall observations, 326 replies,
22 terminal frames, stack limits, containment decisions, zero exit
and retirement counts matched the prior runs. The echo and true
verifiers each accepted the four runs for their own program and
rejected the other four.

All 454 commands in `make check` completed in order. Each clean
checkout matched the same 1,144-file non-Markdown source manifest.
The VirtualBox proof unit tests passed. A VirtualBox guest run was
unavailable because this session could not access the host driver.

## Next allocation

Keep the two break results and the suspended fallback as regression
cases. A successful fallback needs 256 zero-filled 4 KiB pages. The
existing two-page anonymous owner still holds live thread state. Its
memory must remain intact throughout allocation, use and retirement.
Verify a disjoint writable mapping with no execute access, full cleanup
and the next real request before claiming progress toward the ten
bytes `Anomalous\n` and a successful exit.

The next call would be sequence 32. The current supervisor has space
for 32 observations, but the host verifier requires a suspended
sequence strictly below 32. Review both bounds together. The echo
transcript uses all 501 records in its profile and the veil's executable
segment ends at `0x407ee9`, leaving 279 bytes in the current eight pages.
