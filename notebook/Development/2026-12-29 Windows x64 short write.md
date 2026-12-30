---
title: "Windows x64 successful partial output"
date: 2026-12-29
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 successful partial output

The original LTR Data ROT13 executable printed `NO` for `AB`. It read
`CD` and requested a two-byte write of `PQ`. The simulated device accepted
one byte. The Win64 binding returned true and set the caller's DWORD to 1.
ROT13 passed that DWORD straight back as its next `ReadFile` capacity.
The binding required 1 before returning EOF. ROT13 exited 0 without
retrying `Q`. GetKey then echoed `Z` and exited 122 in the same boot.

[Run the check](../../docs/djinn.md#return-a-short-write) · [ADR 0276](../../docs/adr/0276-return-a-short-windows-write.md)

## Four outcomes on one disk

KVM ran the four sessions at 96 MiB. The 16 MiB disk had SHA-256
`4fe469669e53c6c73f70b1afb394ecf87c7f428f60cc65e7b1338ea1d5b72a9d`.
The counts include the native runs and GetKey.

| Second operation | ROT13 output | Exit | Calls | Commits | Console writes |
| --- | --- | ---: | ---: | ---: | ---: |
| Failed read | `NO` | 1 | 36 | 30 | 9 |
| Interrupted write | `NO` | 1 | 38 | 31 | 9 |
| One byte accepted | `NOP` | 0 | 38 | 32 | 10 |
| Full write | `NOPQ` | 0 | 38 | 32 | 10 |

Both successes had the same exit status and operation counts. The
`peer.write_short` record captured input `4344`, attempted output
`5051` and committed output `50`. Only the committed bytes contributed
to stdout. The guest restored all 24,130 free frames before the handoff.

TCG recorded three calls to `ReadFile`, two deliveries, two writes, one
short return and one EOF. The verifier checked the 71 serial records.
The guest checks the actual prefix against the saved attempt while
the console copy is still live. Retirement clears that copy, so the
later report uses the checked length and saved attempt.

## Fitting the binding

The extended Win64 binding initially exceeded the two-page template.
Sharing the request header stores reduced the standalone Ny vessel from
7,036 to 6,796 bytes. Default assembly produced an identical object and
linked image. The compact vessel also booted independently and exercised
its eight gate sites. In the Windows image only ROT13 uses the compact
form. GetKey and ROT13 now have different exit addresses, so the trace
reader checks each application's own linked symbol table.

The first ROT13 page still holds the executable code. Its imports stay
on the read-only, non-executable page. Link attempts with a missing
acknowledgment adapter or an oversized executable section both failed.
