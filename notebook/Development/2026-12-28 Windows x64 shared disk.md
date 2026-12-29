---
title: "Windows x64 program selection on one disk"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 program selection on one disk

[ADR 0271](../../docs/adr/0271-select-a-windows-program-after-boot.md)
adds one optional image for the same two published files used in
the [placement comparison](2026-12-28%20Windows%20x64%20shared%20placement.md).
This run used the freestanding SDK manifest
`5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`.
QEMU booted a 16 MiB disk with SHA-256
`2f75bb8e3422004f34364469a2d9dd88972e8ded9b162be0768d9e401f075f3f` for every case.

## What the disk contains

The final link has one kernel and two groups of read-only data. An
independent readback located the ROT13 planner once on the disk and
used the final symbol table to find all ten ranges relative to it.
All ten matched the hashes of the inspected build inputs. Neither
complete publisher file was present.

| Range | GetKey bytes | ROT13 bytes |
| --- | ---: | ---: |
| Vessel header | 112 | 112 |
| Empty template with binding addresses and policy | 8,168 | 8,168 |
| Ny planner | 7,914 | 8,033 |
| Executable digest | 32 | 32 |
| Planner exit return address | 8 | 8 |

## Application results

Run `./djinn run -- windows-x64-selectable-smoke` with the two pinned
executables or their original archives available. The program name
appears in `kernel.ny_vessel.selected` before the `ready` record
that starts the file transfer. The accepted digest then distinguishes
the two equal-length files. The one-byte cases used the same input
to check the different write and exit rules.

| Program | RAM | Input | Output | Exit | Records |
| --- | ---: | --- | --- | ---: | ---: |
| GetKey | 96 MiB | `A` | `A` | 97 | 53 |
| GetKey | 320 MiB | `Z` | `Z` | 122 | 53 |
| ROT13 | 96 MiB | `A` | `N` | 0 | 53 |
| ROT13 | 320 MiB | `0123456789ABCDefZYXWVUTSRQPONMLK` | `0123456789NOPQrsMLKJIHGFEDCBAZYX` | 0 | 54 |
| Live ROT13 | 96 MiB | `Hello, ` then `Ny!` | `Uryyb, Al!` | 0 | 55 |
| Live ROT13 | 320 MiB | `AB` then EOF | `NO` | 0 | 54 |

All six runs passed with TCG and KVM. Each transcript pair agreed
except for the firmware's memory map region count. Each release record
restored 24,133 free frames at 96 MiB or 81,477 at 320 MiB.
No task, mapping, circle or owned frame remained. The disk manifest
was unchanged after both program groups. The [launch instructions](../../docs/djinn.md#choose-either-windows-program-on-one-disk)
describe how to try different inputs.

## Refusal boundaries

The driver compares each refused transcript to the corresponding
successful boot through the last permitted event. It also counts
entries and transfer requests in the traced user window.

| Case | Boots | Last permitted event | Transfers | Application entries |
| --- | ---: | --- | ---: | ---: |
| Wrong version, unknown selection, short selection | 3 | Selection request | 0 | 0 |
| Bad file framing or truncated transfer | 8 | Ready | 0 | 0 |
| Opposite file, unknown import, overlapping section or invalid thunk | 8 | Ready | 0 | 0 |
| Reordered imports or changed instruction | 4 | Ready | 7 | 0 |
| Invalid buffered filter input | 3 | File accepted | 7 | 0 |

All 26 refusals passed under TCG. The two cross-offers were made after the guest confirmed its profile.
Neither file could trigger a fallback to its own planner. One program
per boot remains the limit.
