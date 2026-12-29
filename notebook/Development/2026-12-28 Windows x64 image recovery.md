---
title: "Windows x64 image recovery in one boot"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 image recovery in one boot

The guest refused ROT13 when offered to the GetKey planner. It then
accepted another complete transfer of ROT13 under its own profile.
The original LTR Data code printed `Uryyb, Al!` and exited zero.
The [recovery request](../../docs/adr/0273-replace-a-refused-windows-image.md)
is separate from [paired launches](2026-12-28%20Windows%20x64%20paired%20launches.md).

## Results

Run `./djinn run -- windows-x64-recover-smoke`. Each row used one QEMU
process, one boot and the same 16 MiB selectable disk with SHA-256
`5adc078fbfa774503d988e2fbe347764c9b3c800dab29a177b81cac9357a3422`.
KVM and TCG returned the same records apart from the firmware memory
map region count.

| RAM | Opening profile | First decision | Program, output and exit | Records |
| ---: | --- | --- | --- | ---: |
| 96 MiB | GetKey | Planner declined | ROT13 `Uryyb, Al!`, 0 | 57 |
| 320 MiB | ROT13 | Planner declined | GetKey `Z`, 122 | 57 |
| 96 MiB | GetKey | Placement mismatch | GetKey `A`, 97 | 57 |
| 320 MiB | ROT13 | Digest mismatch | ROT13 `0123456789NOPQrsMLKJIHGFEDCBAZYX`, 0 | 58 |
| 96 MiB | ROT13 | Placement mismatch | Live ROT13 `NO` then EOF, 0 | 58 |
| 320 MiB | GetKey | Digest mismatch | Live ROT13 `Uryyb, Al!`, 0 | 59 |
| 96 MiB | GetKey | Accepted immediately | GetKey `A`, 97 | 53 |

The first refusal restored all 24,133 free frames at 96 MiB and 81,477
at 320 MiB. Both active and bound lease counts were zero. On both
crossed offers the first planner made zero span requests. For placement
and digest refusals it made seven. No rejected attempt reached the
application. The replacement received a new selection, the full 9,864
bytes and a separate planner run. The live test waited after `Hello, `
before accepting `Ny!`.

Eight more TCG boots checked terminal failures. A bad trailer stopped
the first transfer before planner entry. Already queued data, a repeated
opening tag and an unknown profile could not select a new application.
A second decline, placement mismatch, digest mismatch or bad trailer
ended the session without a third prompt.

Four additional TCG boots used a valid opening live launch as a reference.
A short image stopped before the planner. A bad initial input length
stopped after file acceptance. A nonprintable live reply stopped after
the first write and task retirement. None of those failures prompted
for another file. The host verifier also rejected 189 changes to the
57-record GetKey-to-ROT13 transcript, including missing, repeated and
reordered events and changes to every field of the refusal.

In 143 further KVM boots the driver alternated the opening profile and
rotated the three refusal reasons. GetKey echoed all 95 printable ASCII
bytes with the expected exit status. ROT13 processed all 32 buffered
lengths and all 16 live lengths with a full second reply.

## Bootstrap stack

An early build failed on the first screen write in both a normal launch
and a recovery launch. Task construction and planner execution together
exceeded Threshold's 64 KiB bootstrap stack. The kernel now constructs
the speaking context in a separate call after the planner returns. The
console and peer stay in their original slots across that call. Both
ordinary and paired launches passed again on the recovery disk.

## Limits

The first choice still comes from the supervisor. Only the two pinned
x64 releases can run. A second rejection is terminal. Recovery after
application entry remains open.
