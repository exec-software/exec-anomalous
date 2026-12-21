---
title: "Anomalous — Linux echo uses its private allocation"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, timer]
status: measured
---

# Linux echo uses its private allocation

The unchanged `/usr/bin/echo Anomalous` now receives 31 replies in
its last launch. Libc writes to the 1 MiB allocation and asks for
the status of standard output. The supervisor leaves that request
pending. Echo has yet to print anything or exit.

[ADR 0209](../../docs/adr/0209-back-the-linux-echo-allocation.md)
records the decision. The public branch `codex/linux-echo-mapping`
adds the veil policy in `7b4ffb1`, the second anonymous owner in
`ff844d1`, the transcript checks in `0ab221b` and the page-table
walk improvement in `d85081f`.

## What the guest did

The [previous six launches](2026-12-21%20Linux%20Echo%20Break%20Log.md)
remain separate regression cases. The last three launches show how
libc responds to a refused extension of the break.

| Scenario | Calls | Replies | Native operations | Context queries | Pending request |
| --- | ---: | ---: | ---: | ---: | --- |
| 25 | 30 | 29 | 1,036 | 49 | `brk(0x4002b000)` |
| 26 | 31 | 30 | 1,040 | 51 | `mmap(0, 1048576, 3, 0x22, 0xffffffff, 0)` |
| 27 | 32 | 31 | 1,044 | 53 | `fstat(1, 0x7fff0000faf0)` |

The new launch starts with the same executable, interpreter, library,
arguments and stack. Calls 1, 29 and 30 all return `0x4000a000`. The
veil recognizes the exact fallback request once call 30 is acknowledged.
Changing any one of the 384 argument bits prevents that match.

The supervisor verifies all 1,048,576 data bytes are zero before the
caller receives `0x180000000`. The new owner adds 256 data frames, four
table frames and two bound leases. The loader's earlier thread storage
at `0x140000000` remains mapped. The copy checks admit the combined
mapping only with both owners present. The total service copy count
remains 187, with 169 successes and 18 refusals.

The next syscall instruction is at `0x100117659` with stack pointer
`0x7fff0000fae8`. The descriptor is 1 and the destination is eight
bytes above RSP. The verifier checks all six observed argument words
and the preserved terminal frame. The caller receives no result for
this request.

Before release the guest checks an eight-byte copy across the first
page boundary. A copy crossing the end of the mapping fails with the
destination untouched. The first leaf has both Accessed and Dirty set.
The guest removes the new edge, invalidates the translations and checks
the surviving tree before releasing the detached backing. The peer
continued to run. All three tasks retired and resources were restored.

## Reproduction

Run `make linux-loader-echo-smoke` and `make linux-loader-entry-smoke`
with the [pinned inputs](../../README.md). The
[filtered QEMU trace](2026-12-21%20Linux%20Echo%20Startup%20Log.md)
should show entry at `0x40003010` followed by `main` at `0x400024d0`
seven times for echo. Check retained serial records with
`cargo xtask verify-linux-loader-echo-transcript <log>`.

Each echo boot has 592 records, including 203 syscall observations,
196 replies and nine clock samples. Four launches write the same
16-byte clock buffer twice. Each second journal must begin with the
previously committed bytes.

| Engine | RAM in MiB | Serial bytes | First tick in scenario 27 | Second tick in scenario 27 |
| --- | ---: | ---: | ---: | ---: |
| TCG, Nehalem | 96 | 645,390 | 1,187 | 1,206 |
| TCG, Nehalem | 320 | 645,374 | 995 | 1,012 |
| KVM, host CPU | 96 | 645,391 | 67,520 | 67,641 |
| KVM, host CPU | 320 | 645,391 | 67,718 | 67,834 |

All four boots used identical disk and firmware inputs. Each larger guest
had 57,344 additional free frames. Every boot preserved the previous
171 syscall observations and six terminal outcomes. The traced boots
at both memory sizes showed seven entry and main pairs.

The zero-filled extent had FNV-1a digest `12206856185304982309`.
At retirement all four guests reported 29 nonzero bytes and digest
`89620041046031064`. These terminal values describe this particular
libc run. The verifier checks the zero image, count bounds, consistency
with the page-boundary sample, a changed digest and evidence of writes.
The transcript contains a sample of the final data, so it cannot
independently reconstruct every byte.

The 112 focused loader verifier tests passed. The verifier rejected
298 altered transcripts, including coordinated changes to the returned
address, overlapping backing, absent write evidence, stale correlations
and substitutions in the pending caller frame.

## Timer progress

Checking the complete address space on every interrupt can leave the
emulated caller too little time to run. The earlier walk skipped scalar
lookups for impossible nonleaf entries. The new walk also intersects
each leaf table with the user or supervisor regions that own it.
It builds a fresh 512-bit mask of possible slots. A slot outside the
mask has expected value zero. All 512 live words are still read and
checked on every walk, including absent entries and overlays.

A differential kernel test compares 3,584 words across seven tables
with the scalar implementation. It includes all eight 64-bit mask
boundaries, adjacent tables, reserved space, supervisor holes and
the root alias. The four leaf tables have 8, 5, 15 and 1 populated
entries respectively.

We compared two 96 MiB Nehalem boots with the same firmware inputs,
initial stack, native load segments and execution tracing under
`-accel tcg,thread=single -icount shift=0,sleep=off`. Before the change,
scenario 26 recorded ticks 1,340 and 1,404. The guest then hit
`loader_timer_progress_budget` after six launches and returned QEMU
status 35. With the new walk those samples were 516 and 532. Scenario
27 recorded ticks 624 and 641 and the guest completed all seven launches
with QEMU status 33. These ticks measure guest timer deliveries under
this clock model. They do not measure host wall time.

With `shift=1` and `shift=2` both runs stopped at the same guard
after nine records, before completing the first launch. The limit
remains 10,000 consecutive timer entries without synchronous progress.
The normal TCG and KVM results do not establish progress for every
emulated clock rate.

## Regression checks

Clean builds reproduced the boot disks, native load segments, initial
stacks and firmware inputs for both programs. Both direct loader smoke
targets passed at 96 and 320 MiB. The separate write and zero mapping
tests passed at both sizes.

All 15 standalone repository checks and 23 additional desktop and
application checks passed. The native Antimatter reader passed keyboard
selection, scrolling, save and cold reopen. The editable session passed
two turns, continuation, two refused saves and an exact three-page
cold reopen.

For `true`, the four guests each produced 1,035 records. All 348 syscall
observations, 326 replies, 22 terminal frames, stack limits, containment
decisions and zero exit matched the previous run. Each program's verifier
accepted its four transcripts and rejected the other four.

The full `make check` run passed. All 454 printed recipe lines matched
the dry run in order, covering 412 commands after joining continuation
lines. Each loader profile passed 795 kernel tests. The all-feature
kernel passed 883 tests and the host tools passed 564. Nine isolated
checkouts matched the same
1,146-file non-Markdown source manifest. The VirtualBox proof unit tests
passed. A VirtualBox guest boot was unavailable because this session
could not access the host driver.

## Next request

Keep scenario 27 as a pending-call regression. Define the metadata
for standard output separately from the closed library descriptor 3.
The observed destination is on the caller stack. Verify the entire
144-byte write and its journal before returning a zero scalar result.
Follow the next actual invocation before adding an output path.
The target remains the ten bytes `Anomalous\n` and a successful exit.

Call 32 fills the current observation array. Review the guest and host
bounds together before resuming. The echo verifier currently admits up
to 592 records and 672 KiB. The veil's executable segment ends at
`0x407f71`, leaving 143 bytes in its eight pages.
