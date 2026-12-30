---
title: "Windows x64 interrupted output and relaunch"
date: 2026-12-29
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 interrupted output and relaunch

The published LTR Data ROT13 executable received `AB` and printed `NO`.
After reading `CD`, it tried to write `PQ`. Anomalous copied the second
request, checked the bytes and interrupted the call before it changed
the screen. `WriteFile` returned false with zero bytes written. ROT13
called `ExitProcess(1)` and the guest ran GetKey in the same boot.

See [ADR 0380](../../docs/adr/0380-interrupt-a-windows-write-before-commit.md)
and the [run instructions](../../docs/djinn.md#launch-another-program-after-a-failed-write).

## Three outcomes on the same disk

Each KVM run used 96 MiB and a 16 MiB selectable disk with SHA-256
`ccc72b6e2096ee92bb55e1d697740a07e0ced6a2919fb299734427c89489f3eb`.
The last three columns count the whole boot, including the native runs.

| Second operation | ROT13 output | Exit | Calls | Commits | Console writes |
| --- | --- | ---: | ---: | ---: | ---: |
| Read fails before delivery | `NO` | 1 | 36 | 30 | 9 |
| Read delivers `CD`, write fails | `NO` | 1 | 38 | 31 | 9 |
| Read delivers `CD`, write succeeds | `NOPQ` | 0 | 38 | 32 | 10 |

In each case the guest restored all 24,131 free frames before GetKey
echoed `Z` and exited 122. Both failure cases have the same exit and
stdout. The attempted write record identifies which case delivered
`CD` and attempted `PQ`. Those bytes never appear in a commit.

TCG reproduced the failed write case. The trace counted two reads, two
native deliveries, two calls to `Sleep(0)`, two writes, one failed write,
no failed read and no EOF. The verifier accepted the 72-record transcript
and rejected 240 changes to its contents or order.

## Independent comparison

Under Wine 9.0 a regular file containing `ABCD` produced `NOPQ` and exit
0. With pipes the parent wrote `AB`, waited for `NO`, closed the output
reader and supplied `CD`. The child exited 1 with its input still open.
Keeping the output pipe open until both writes completed and then closing
the input pipe produced `NOPQ` and exit 1. The guest simulates the device
interruption directly. It has no Windows pipe implementation.

## Placement check

An initial link put the reply adapter in a section that extends onto the
peer's read-only import page. The processor stopped the first attempted
call there. The adapter now follows the PE code on its executable page.
The linker rejected both a missing adapter section and an overrun in
separate checks. The import page retained its original permissions.
