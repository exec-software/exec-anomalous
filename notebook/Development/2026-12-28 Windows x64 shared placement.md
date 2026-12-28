---
title: "Windows x64 shared image placement"
date: 2026-12-28
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 shared image placement

[ADR 0270](../../docs/adr/0270-share-windows-image-placement.md)
describes how each image selects one profile when compiling the shared
Ny source. This comparison used the same two published files as the
[GetKey](2026-12-27%20GetKey%20external%20image.md) and
[ROT13](2026-12-28%20Windows%20x64%20text%20filter.md) tests.

## Before and after

The reference was [Windows tools v1-rc.5](https://github.com/exec-software/exec-anomalous-tools-windows-x64/commit/16f530d5a80cda8de6dad9c3bff6aaf1056e0bff).
Both builds used the freestanding SDK with manifest
`5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`.
The two-page limit remained 8,192 bytes.

| Program | Previous planner | Shared source build | Identical TCG transcripts |
| --- | ---: | ---: | ---: |
| GetKey | 7,954 bytes | 7,914 bytes | 5 of 5 |
| ROT13 buffered | 8,179 bytes | 8,033 bytes | 13 of 13 |

The application templates matched byte for byte. The seven linked
transfer records in each template also matched the independent host
reconstruction. Both profiles copy code from file offset 1,024, then
bind five words starting 4,096 bytes after entry. They finish with
190 or 196 bytes of read-only data from file offset 1,576. The
binding indices differ in the second and third slots.

An isolated host comparison linked each preceding and updated Ny
reader against the same bounded byte-array operations. The two Windows
files were data. Only the Ny readers and their bindings executed.
For each profile the comparison covered both original files and one
change to each bit in file intervals [0, 64), [208, 632), [1,536, 1,792),
[2,048, 2,060) and [2,560, 2,568). All 6,114 cases per profile matched
on status, the set of records written and the complete 112-byte offer.
The unchanged input also passed again at the end.

## Guest checks

A clean 96 MiB TCG boot preceded each of the following comparisons. A
valid reference produced seven spans and one application entry. Both
files contain 9,864 bytes, so swapping them preserved the transfer length.

| Image | Supplied file or section change | Planner result | Spans | Application entries |
| --- | --- | --- | ---: | ---: |
| GetKey | Original ROT13 | `ny_plan_declined` | 0 | 0 |
| ROT13 | Original GetKey | `ny_plan_declined` | 0 | 0 |
| GetKey | Move .rdata to RVA 12,288 | `ny_plan_declined` | 0 | 0 |
| ROT13 | Move .rdata to RVA 12,288 | `ny_plan_declined` | 0 | 0 |

The two ordinary smoke commands include additional cases that move
`.rdata` onto the code page or set bit 63 in the first entry of both
thunk tables. The receiver checks the result independently of the Ny
planner. A valid permutation of the five names must reach the policy
check, and a changed instruction must reach the file digest check.
Only the exact reviewed release may start.
