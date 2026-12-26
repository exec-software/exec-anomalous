---
title: "Anomalous — Linux echo writes its line and exits"
date: 2026-12-21
tags: [linux, elf, veil, qemu, stdout, exit]
status: measured
---

# Linux echo writes its line and exits

The unchanged, dynamically linked `/usr/bin/echo Anomalous` wrote
`Anomalous\n` and reached `exit_group(0)` on Anomalous. The final
launch received 35 replies. Call 36 retired the caller. The peer
survived and the supervisor recovered all resources.

[ADR 0210](../../docs/adr/0210-capture-linux-echo-output-and-exit.md)
records the scope. The public branch `codex/linux-echo-stdout` adds the
status reply in `5c15564` and `dc74d0a`, then captures the write in
`b622062` and `5756013`. Commits `200120a` and `2c09873` cover close and
exit. The host checks are in `0eac1f5` and `36bfd1e`.

## Reproduce the result

Use the [reviewed Linux inputs](../../readme.md) and run
`make linux-loader-echo-smoke`. The host verifies 96 and 320 MiB boots
before displaying the final capture once.

```text
Anomalous
Verified ten stdout bytes at 96/320 MiB. Echo closed descriptors 1 and 2 and retired through exit_group(0) at call 36.
```

Run `make linux-loader-entry-smoke` for the separate silent `true`
regression. To recheck one retained echo transcript with its build inputs,
run `cargo xtask verify-linux-loader-echo-transcript <log>`.
A QEMU debug exit of 33 reports a successful test. The application
status comes from the guest's separate process exit record.

## What ran

Each boot makes eleven clean launches. The
[previous seven](2026-12-21%20Linux%20Echo%20Mapping%20Log.md)
still stop at calls 26 through 32. Each new launch starts from the
same pinned program, interpreter, library and initial stack.

| Scenario | Calls | Replies | Native operations | Context queries | Last request |
| --- | ---: | ---: | ---: | ---: | --- |
| 27 | 32 | 31 | 1,044 | 53 | Pending `fstat(1, 0x7fff0000faf0)` |
| 28 | 33 | 32 | 1,062 | 55 | Pending `write(1, 0x1800002f0, 10)` |
| 29 | 34 | 33 | 1,078 | 57 | Pending `close(1)` |
| 30 | 35 | 34 | 1,082 | 59 | Pending `close(2)` |
| 31 | 36 | 35 | 1,086 | 61 | Accepted `exit_group(0)` |

At call 32, libc supplies a stack address eight bytes above RSP.
The guest rejects an early completion, eight invalid staging attempts
and four invalid completions. It delivers a 144-byte status record
for the captured pipe. The host independently reconstructs every byte,
including the unused fields and padding. The old library descriptor
remains closed.

Call 33 reads from offset 752 in the new 1 MiB mapping. The guest
refuses completion before the reads, then refuses a result of nine
after ten successful reads. The supervisor reads the same range again
under the held caller authority. It publishes the capture with the
successful reply. The copy counters increase from 187 to 197 attempts
and from 169 to 179 successes. The refusal count stays at 18.

The three launches that complete the write each capture
`41 6e 6f 6d 61 6c 6f 75 73 0a` once. The last two close descriptor 1.
Only the last closes descriptor 2 and exits. The recorded captures
survive the stream closes. The terminal heap has 29 nonzero bytes in
scenario 27, 41 in scenarios 28 and 29 and 42 in scenarios 30 and 31.
The guest detaches it before releasing thread storage.

We also ran the identical echo executable on the Linux host with an
empty environment, once using the installed runtime and once explicitly
selecting the pinned interpreter and libc. Both runs emitted the same
ten bytes, left stderr empty and exited with status zero.

## Checks on the evidence

A complete boot produces 984 serial records. They include 341 syscall
observations, 330 replies, 17 monotonic clock samples, five heap records,
four stdout status deliveries, three write captures and one accepted exit.
The [filtered QEMU execution trace](2026-12-21%20Linux%20Echo%20Startup%20Log.md)
shows entry at `0x40003010` followed by `main` at `0x400024d0` on each
launch.

The four boots below used the same disk and firmware inputs. In each
pair the larger guest had 57,344 additional free frames. The last two
columns show the guest timer samples for scenario 31.

| Engine | RAM in MiB | Serial bytes | First tick | Second tick |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 1,066,767 | 961 | 973 |
| TCG, Nehalem | 320 | 1,066,773 | 909 | 923 |
| KVM, host CPU | 96 | 1,066,788 | 86,306 | 86,392 |
| KVM, host CPU | 320 | 1,066,794 | 85,830 | 85,919 |

All 117 focused loader verifier tests passed. The verifier rejected all
650 altered transcripts. The changes included every byte of the staged
and published status, each output byte in both the copy and the capture,
all 22 register slots at each of calls 32 through 36, stale generations,
replayed captures and false exits. A separate set of 31 exit checks
also passed.

## Limits

The pinned echo profile allows 36 observations per launch and at most
984 records and 1,088 KiB per boot. The veil's executable segment
occupies 32,729 bytes, leaving 39 bytes in its eight pages. Check code
placement and the guest and host budgets together before expanding the
profile. The Linux veil and native kernel use the existing ABI.

A separate 96 MiB Nehalem trace with `-accel tcg,thread=single` and
`-icount shift=0,sleep=off` completed all eleven launches. The last two
clock samples were ticks 1,179 and 1,196. Under `shift=1` the guest
stopped at `loader_timer_progress_budget` after nine records, before
the first launch completed. The limit remains 10,000 consecutive timer
entries without synchronous progress. These trials vary the guest
clock model and give no host performance guarantee.

## Regression checks

All four echo boots preserved the previous 203 syscall observations
and seven terminal outcomes. Both memory sizes and both engines agreed
on all 341 observations, the three captures and the accepted exit.
Fresh traced software boots at both sizes also matched this evidence.

Each of the four `true` boots produced 1,035 records. The 348 syscall
observations, 326 replies, 22 terminal frames, stack limits, containment
decisions and successful exit matched the prior run. Each verifier
accepted its four transcripts and rejected all four from the other
program.

Clean builds reproduced both boot disks, the native load segments,
the initial stacks and the firmware inputs. Both direct loader smoke
targets and the separate write and zero mapping tests passed. All 15
standalone repository checks and 23 additional desktop and application
checks passed. In the native Antimatter comparison the reader passed
keyboard selection, scrolling, save and cold reopen. The editable
session passed fixed turns, continuation, two refused saves and an
exact three-page cold reopen.

The full `make check` passed. All 454 printed recipe lines matched
the dry run in order, covering 412 commands after joining continuation
lines. Each loader profile passed 797 kernel tests. The all-feature
kernel passed 885 tests and the host tools passed 569. All nine
isolated checkouts matched the same 1,151-file non-Markdown source
manifest. The 13 VirtualBox proof tests passed. A live VirtualBox
boot was unavailable because the session lacked access to the host
driver.

## Next comparison

Keep the silent exit and the fixed echo capture as independent
regressions. A useful next step is to read a known input and write
its contents through a Linux program. Varying the input would let us
test that the output follows caller data across different lengths.
The present profile supports one fixed command, one ten-byte capture
per launch and no interactive terminal.
