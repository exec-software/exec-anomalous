---
title: "Windows x64 streaming input"
date: 2026-12-30
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 streaming input

One unmodified LTR Data ROT13 process handled 4,097 writes in a 96 MiB
KVM guest. It read the 16-byte first chunk, then 256 lines of each
length from 16 down to 1. These included all 95 printable ASCII bytes.
It committed 34,832 bytes, read EOF and exited 0. The final accounting
across the six runs, including the native checks, recorded 8,219 calls,
8,213 commits, 4,101 console writes and 4,098 deliveries.

[Run the example](../../docs/djinn.md#stream-rot13-until-eof) · [ADR 0278](../../docs/adr/0278-stream-windows-console-input.md)

## One disk, two accelerators

TCG and KVM used disk SHA-256
`4217a1b1d45c36d55a254224cc88148a9234e0a2c93edcaea7bd8fee858046a0`.
Each pair produced identical input and output files and matching serial
records after normalizing the firmware memory region count.

| Input | Memory | Writes | Output bytes |
| --- | ---: | ---: | ---: |
| `AB` then EOF | 96 MiB | 1 | 2 |
| `Hello, `, `Ny!`, `AB`, `C` | 96 MiB | 4 | 13 |
| Three full chunks | 320 MiB | 3 | 48 |
| Punctuation, spaces and a blank line | 96 MiB | 4 | 13 |
| Repeated `A` | 320 MiB | 257 | 257 |

For the shrinking run the guest reported `Uryyb, `, `Al!`, `NO` and
`P`. Each commit preceded the next host reply. The last read requested
one byte and returned EOF. The long TCG trace recorded one ROT13 entry,
258 ReadFile calls, 257 successful native reads, 257 WriteFile calls,
one EOF and one ExitProcess.

## Refusals and replay

Four TCG sessions rejected a nonprintable byte, a truncated body,
queued input and a two-byte reply after a one-byte commit. Each
released the tasks before reporting the reason. The transcript verifier
accepted the four-write and 257-write controls and rejected 253 altered
transcripts or input histories. These included changes to delivery
numbers across the eight-bit boundary.

This mode runs one program on the selectable disk. Relaunch after a
stream and general binary I/O remain open.
