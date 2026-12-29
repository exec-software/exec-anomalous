---
title: "Two Windows x64 launches in one Anomalous boot"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Two Windows x64 launches in one Anomalous boot

The [shared disk](2026-12-28%20Windows%20x64%20shared%20disk.md)
previously needed a reboot between programs. With [ADR 0272](../../docs/adr/0272-relaunch-windows-programs-in-one-boot.md),
GetKey exited with status 97 and ROT13 then ran on the same kernel.
Both received their original LTR Data files after boot. All runs below
used the same 16 MiB disk with SHA-256
`40b306d54e7e027ccca086c302a8f77ef02d3b59508da3bbc7469d41524a85d7`.

## Results

Run `./djinn run -- windows-x64-pair-smoke`. Each row used one QEMU
process with a single kernel entry and one terminal record. Repeating
the same inputs under KVM produced the same serial records as TCG apart
from the firmware memory map region count.

| RAM | First output and exit | Second output and exit | Records |
| ---: | --- | --- | ---: |
| 96 MiB | GetKey `A`, 97 | ROT13 `Uryyb, Al!`, 0 | 69 |
| 320 MiB | ROT13 `0123456789NOPQrsMLKJIHGFEDCBAZYX`, 0 | GetKey `Z`, 122 | 70 |
| 96 MiB | GetKey `A`, 97 | GetKey `Z`, 122 | 69 |
| 96 MiB | Live ROT13 `NO` then EOF, 0 | GetKey `B`, 98 | 70 |
| 320 MiB | Live ROT13 `Uryyb, Al!`, 0 | Live ROT13 `ErfrgNtnva`, 0 | 73 |

The repeated live case used `Hello, ` followed by `Ny!`, then `Reset`
followed by `Again`. Both requests waited after their own first write.
The second request started at delivery one with capacity five. The
seven-run transcript reported two peers, two yields, 40 calls and
34 commits. The other five runs of the Ny proof executed once.

Every release restored 24,133 free frames at 96 MiB or 81,477 at
320 MiB. No data or table frames remained owned. The first release
preceded the second selection prompt. Each launch had its own planner
exit, seven placement transfers and one application entry in the TCG
trace. The shared virtual address `0x600000001480` also occurs inside
the planner. Count peer visits after planner submission in the relevant
launch or this address gives a false extra hit.

A repeat run initially appeared to contain a tenth entry. QEMU logged
a translation block, a stop before that block and a retry at the very
same host and guest addresses. Keeping only the executed attempt gave
the same guest block sequence as the comparison run. The driver keeps
the raw logs and requires that exact stop and retry before discounting
any occurrence. A repeated trace line alone still counts twice.

## Failure checks

A malformed first live reply closed the peer and released its resources
before failure. An already queued second selector also prevented the
second prompt. Two opening tags in the second slot, a wrong version,
an unknown identifier and a truncated selection stopped at the prompt.
A crossed file, bad trailer and changed digest prevented second
application entry. All ten refusals kept the first result and ended
without terminal success.

Removing or duplicating each of the 69 records in the first transcript,
inserting a second boot, concatenating the stream with itself and
moving the prompt to the end produced 141 rejections. Removing one
visit for each of the 27 planner and application checks in the relevant
execution interval, or doubling the whole trace, produced 28 more.

An additional 143 KVM pairs exercised all 95 printable GetKey inputs,
all 32 buffered ROT13 lengths and 16 live capacities in both positions.
These are bounded tests of two reviewed files. Recovery after a refused
image and arbitrary Windows process startup remain open.
