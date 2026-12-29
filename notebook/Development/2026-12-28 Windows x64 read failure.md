---
title: "Windows x64 relaunch after a failed read"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 relaunch after a failed read

After printing `NO` for `AB`, the original LTR Data ROT13 executable saw
its second `ReadFile` return false. It called `ExitProcess(1)` itself.
Anomalous released the tasks, accepted a new selection and ran GetKey
in the same boot. GetKey echoed `Z` and exited 122.

The [supervised pair](../../docs/adr/0307-relaunch-after-a-windows-read-failure.md)
tests a simulated device error after an application has run.
[Image recovery](2026-12-28%20Windows%20x64%20image%20recovery.md)
covers refusal before application entry.

## Results

Run `./djinn run -- windows-x64-failover-smoke` with both publisher files.
Each row used one QEMU boot on the same 16 MiB selectable disk with SHA-256
`c014c299c480fddcdbd616321ccebd76178e427fdd5032a5b45da58ff803bebe`.
TCG and KVM agreed on every record apart from the firmware memory map
region count.

| RAM | First ROT13 output and exit | Second program, output and exit | Records |
| ---: | --- | --- | ---: |
| 96 MiB | `NO`, 1 | GetKey `Z`, 122 | 71 |
| 320 MiB | `0123456789NOPQrs`, 1 | ROT13 `0123456789NOPQrsMLKJIHGFEDCBAZYX`, 0 | 72 |
| 320 MiB | `Uryyb, `, 1 | Live ROT13 `ErfrgNtnva`, 0 | 73 |
| 96 MiB | `N`, 1 | Live ROT13 `NO` then EOF, 0 | 72 |
| 96 MiB | `NO` then EOF, 0 | GetKey `Z`, 122 | 70 |

The first and last rows used identical input. In both, the TCG trace
showed two reads, one delivery, one write and one exit. The first row
visited the failed read return once and the EOF return zero times.
The last row reversed those counts. Both restored all 24,133 free
frames before the next prompt. The 320 MiB runs restored 81,477.
The failure record followed release only in the error cases.

An independent run under Wine 9.0 gave the same two results. With a
regular file containing `AB`, ROT13 printed `NO` and exited zero. With
a Windows pipe the parent waited for `NO`, checked that the process was
still running and closed the writer. ROT13 exited 1. The Anomalous test
simulates the read failure directly. Windows pipes remain unimplemented.

## Boundaries

An additional 143 KVM boots exercised one failed read each. The second
launch covered all 95 printable GetKey inputs, buffered ROT13 lengths
1 through 32 and live lengths 1 through 16 with a full second reply.

Seven TCG boots stopped on bad input, a reserved count in an ordinary
pair, early selection, a wrong phase or profile, a mismatched image or
a bad trailer. Four additional KVM boots checked the opening profile,
the live frame requirement, a second attempt to signal a device error
and ordinary live input on both launches. The transcript verifier
rejected 227 changes to the first row.

This covers one failed read followed by a cooperative exit. A hung
application, a processor exception and a failed output operation remain
separate experiments.
