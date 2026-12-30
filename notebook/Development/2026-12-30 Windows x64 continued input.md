---
title: "Windows x64 input after a partial write"
date: 2026-12-30
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 input after a partial write

LTR Data's unmodified ROT13 read `AB` and wrote `NO`. The driver then
sent `CD` and requested a one-byte limit. The program attempted `PQ`.
The guest committed `P` and reported it with capacity 1. Only after
checking this second prompt did the driver send `E`. ROT13 requested
one byte, processed the new input and wrote `R` without retrying `Q`.
It requested one byte again, observed EOF and exited 0. After release,
GetKey echoed `Z` and exited 122 in that boot.

[Run the check](../../docs/djinn.md#read-after-a-short-write) · [ADR 0382](../../docs/adr/0382-read-after-a-short-windows-write.md)

## Five outcomes on one disk

KVM ran these sessions at 96 MiB on disk SHA-256
`90f768289ba306e5ba729edd87891c1cf3e0b95afcba57925547a551e30e4697`.
Totals include GetKey and the native checks.

| ROT13 outcome | Output | Exit | Calls | Commits | Console writes | Deliveries |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Partial write, then another input | `NOPR` | 0 | 40 | 34 | 11 | 6 |
| Partial write, then EOF | `NOP` | 0 | 38 | 32 | 10 | 5 |
| Full second write | `NOPQ` | 0 | 38 | 32 | 10 | 5 |
| Interrupted second write | `NO` | 1 | 38 | 31 | 9 | 5 |
| Failed second read | `NO` | 1 | 36 | 30 | 9 | 4 |

## Cross-checks

The first TCG trace recorded four `ReadFile` calls, three native read
returns, three `WriteFile` calls, one short acknowledgment, one
`rot13_read_after_short` and one EOF. The largest case committed
16 + 15 + 15 bytes. A smaller case accepted two bytes of `Al!`, then
wrote only `?`. The final read capacity fell to 1. The fresh program
accepted `Reset` and then `Again`, producing `ErfrgNtnva`.

The four continuations and the immediate EOF control matched under
TCG and KVM at 96 or 320 MiB after normalizing the firmware memory
region count. Ten TCG refusal cases included input queued before the
second prompt, a truncated reply, a reply larger than the accepted
count and a premature program selection. The transcript checker
rejected 283 altered records or record sequences and 20 inconsistent
requests against the captured 73-record session.

This test controls the device outcome on a supervised disk. General
streaming, arbitrary PE execution and dynamic DLL loading remain open.
