---
title: "Windows x64 stream relaunch"
date: 2026-12-31
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 stream relaunch

The original LTR Data ROT13 processed `Hello, `, `Ny!`, `AB` and `C`.
Its output was `Uryyb, Al!NOP`. It read EOF at capacity one and exited
0. Anomalous released both tasks and restored all 24,119 initially
free frames on the 96 MiB guest before asking for a second program.
GetKey then echoed `Z` and exited 122 in that boot.

[Run both examples](../../docs/djinn.md#launch-another-program-after-stream-eof) · [ADR 0403](../../docs/adr/0403-relaunch-after-windows-stream-eof.md)

## Separate application lifetimes

The first TCG trace showed two planner entries. ROT13 called ReadFile
five times, WriteFile four times and ExitProcess once. GetKey called
each of those imports once. On a repeated ROT13 launch the new process
accepted two 16-byte inputs and wrote `0123456789NOPQrsMLKJIHGFEDCBAZYX`.
The second input was delivered only after the new process's own write.

The disk SHA-256 was
`fb33e98dc07dad135fc6173054116211f570353287f390e0603f9192a2a56624`.
The first two columns count only the stream. The exit code belongs to
the replacement. The last four columns cover all seven runs.

| First writes | First bytes | Replacement | Exit | Calls | Commits | Console writes | Deliveries |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 4 | 13 | GetKey | 122 | 42 | 36 | 12 | 7 |
| 4 | 13 | Live ROT13 | 0 | 44 | 38 | 13 | 8 |
| 1 | 2 | Buffered ROT13 | 0 | 38 | 32 | 10 | 5 |
| 257 | 257 | Live ROT13 | 0 | 548 | 542 | 265 | 260 |
| 4,097 | 34,832 | Live ROT13 | 0 | 8,230 | 8,224 | 4,106 | 4,101 |

The first four cases matched between TCG and KVM after normalizing
the firmware memory region count. The last case ran under KVM. In
16 more KVM boots, every final read capacity from 1 to 16 preceded
a fresh ROT13 that read and wrote 32 bytes in two full chunks.

## Refusals

Five TCG cases covered an oversized stream reply, a selection queued
with EOF, both stream opening tags in place of a second selection,
and a wrong second executable. None entered a second application.
The verifier rejected 673 altered transcripts, input histories or
replacement arguments across the GetKey, live and 257-write cases.

The second launch uses a single key, buffered ROT13 or one live
reply. Two independently streaming programs remain open.
