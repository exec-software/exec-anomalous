---
title: "Windows x64 standard handle lifetimes"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 standard handle lifetimes

[ADR 0269](../../docs/adr/0269-close-windows-console-handles-independently.md)
extends the [console experiment](2026-12-27%20Windows%20x64%20Console.md)
with two close orders. The [Windows package](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/16f530d5a80cda8de6dad9c3bff6aaf1056e0bff/README.md#windows-console-handles)
contains the C source, Ny inspector and guest binding. The two released
utilities run in separate images.

## Build and host comparison

The test ran on x86-64 Linux with Ubuntu Clang and LLD 18.1.3, Wine 9.0,
QEMU 8.2.2, hosted NIL `d4441aec84ac265c23434b9bbc04f3a2ed839b04`,
Ny vessel manifest `5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`
and Oculus `136cb50877216910a5dd9e24ee05733b27f60eb0`.

Both PE files are 1,024 bytes long. Their single 504-byte section starts
at file offset 512. The entry is at the start of that section. The IAT
slots for `CloseHandle`, `GetLastError`, `GetStdHandle` and `WriteFile`
are at section offsets 368, 376, 384 and 392. In all three write calls the
DWORD count is at caller RSP + 44 and the fifth argument at RSP + 32.

| First stream closed | Executable SHA-256 | Wine stdout | Wine stderr | Exit |
| --- | --- | ---: | ---: | ---: |
| stdout | `8712fb12dda7c84cb9f1bc7189218588374e6c4bd9d5bad9335991770a4c3f24` | 0 bytes | 23 bytes | 23 |
| stderr | `95b9f6d3d344a2671e8e5c15db991f930a68257f982228eb0f59dfd66e622dad` | 23 bytes | 0 bytes | 23 |

Only the surviving stream received `ny saw the rite succeed`. Both
clients checked a zero byte count on both stale writes and error 6 after
the first stale write and the duplicate close. The original console and
refusal executable hashes stayed unchanged.

## Guest evidence

Each new linked RX image measured 7,868 bytes. The four-byte error
value and the two close flags were at offsets `0x17c`, `0x180` and
`0x181` in the task's writable state page. QEMU TCG recorded these
visits per run at both 96 and 320 MiB.

| Trace site | Close stdout first | Close stderr first |
| --- | ---: | ---: |
| Windows entry | 1 | 1 |
| GetStdHandle | 3 | 3 |
| CloseHandle calls | 3 | 3 |
| Successful closes | 2 | 2 |
| GetLastError | 2 | 2 |
| Invalid handle returns | 3 | 3 |
| Open stdout lookups | 1 | 2 |
| Open stderr lookups | 2 | 1 |
| WriteFile calls | 3 | 3 |
| Native write returns | 1 | 1 |

The Win64 entry returned 23 to Ny. The vessel then completed its input
and yield, issued the 21-byte Matrix reply and exited 42. All six releases
restored 24,143 free frames at 96 MiB or 81,487 at 320 MiB. No active
tasks, mappings, circles or owned frames remained.

All four images also passed the 48-record transcript verifier at both
memory sizes under KVM. The only differing field between each KVM run
and its TCG counterpart was the boot memory map's region count, ten
under KVM and nine under TCG. The usable memory count was unchanged.
