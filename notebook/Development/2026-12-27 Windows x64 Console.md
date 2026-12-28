---
title: "Windows x64 console call in the Ny vessel"
date: 2026-12-27
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 console call in the Ny vessel

[ADR 0258](../../docs/adr/0258-exercise-windows-x64-console-imports.md)
defines this test. Run the [three Djinn checks](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md)
to reproduce it. The host was x86-64 Linux. The tools were Ubuntu
Clang and LLD 18.1.3, Wine 9.0, QEMU 8.2.2 with TCG, hosted NIL
`d4441aec84ac265c23434b9bbc04f3a2ed839b04` and the Ny vessel SDK with
manifest `7292b787e330aae54f4fe172f03ea436cfba09f7dae70546545c2d4eb40370ea`.
The guest used Oculus `9ac705832deb57e01368181de5a64d20228b23d9`.

## Inputs and host comparison

Both PE32+ files were 1,024 bytes. The reader passed its 37 rejection
cases on each. Changing just the high half of a handle, passing a non-null
fifth argument, omitting the output pointer, shortening the count and
moving the input pointer are deliberate guest-only checks.

| Build | PE SHA-256 | Linked vessel RX bytes |
| --- | --- | ---: |
| Console | `a25391a7fc0c1da4c2b1c5087f2dab84d5e66b1ef81fcb35594ade8c482576fd` | 7,388 |
| Refusals | `62cca687eadff9f434c219f6ca14e07f730fd925072c02f992e4fbe6af58ab78` | 7,628 |

Wine ran the console executable from the first row with redirected
stdout. It wrote exactly `ny saw the rite succeed` and exited 23.
The guest build used that same executable as input and replaced its
two IAT pointers before linking. No other section bytes differed.

## Guest observations

Both 96 MiB and 320 MiB boots produced these counts in the QEMU execution
trace for each build. Each column represents one boot.

| Site | Console 96 MiB | Console 320 MiB | Refusals 96 MiB | Refusals 320 MiB |
| --- | ---: | ---: | ---: | ---: |
| PE entry | 1 | 1 | 1 | 1 |
| GetStdHandle | 1 | 1 | 1 | 1 |
| WriteFile | 1 | 1 | 6 | 6 |
| Return from the native write in WriteFile | 1 | 1 | 1 | 1 |

The serial check required 23 bytes in the second write, followed by
the native input and yield, the 21-byte Matrix reply and Ny exit 42.
The supervisor compared the bytes inside the guest. Its attribution
fields describe the initiating Ny program. The execution trace identifies
the Windows code in that call chain. Exit 42 belongs to the vessel.
The Windows entry returned 23 to its caller.

Every release restored the initial 24,144 or 81,488 free frames, with
zero live tasks, circles, mappings, owned data frames or owned table
frames. These runs share one trusted address space between Ny and the
client. Independent Windows process admission remains open.
