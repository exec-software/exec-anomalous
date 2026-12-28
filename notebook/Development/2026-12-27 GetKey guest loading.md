---
title: "GetKey x64 loaded by a Ny user task"
date: 2026-12-27
tags: [compatibility, windows, pe, x86-64, ny, qemu, kvm]
status: measured
---

# GetKey x64 loaded by a Ny user task

The [GetKey test](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#check-the-application)
now carries the complete publisher file. An independent Ny task decides
how to load it in the guest. The 95 echoes and process statuses agree
with Wine and with the [earlier prebound guest](2026-12-27%20GetKey%20x64.md).

## Build and load

Used the same executable and SDKs as the earlier run, QEMU 8.2.2 and
Wine 9.0. The command-line launch and the sweep produced identical
planner, template and disk digests.

| Input or artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| LTR Data `getkey.exe` | 9,864 | `2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea` |
| Ny planner RX | 7,842 | `f6e281d0199dacd03e10701b73d768bdfaf31ed66db22f10db3779f656e74314` |
| Native RX template | 8,168 | `9531575a464ad69ea72eab4c0e7d67b92cf8b23b14bfb452817bef13e07da55d` |

The native template held zeros at offsets `0xb50` and `0x1b50` for 154
and 230 bytes respectively. The planner selected file offset 1,024 for
the first range. For the second it selected offsets 32, 16, 24, 8 and
0 in the approved table, followed by 190 bytes at file offset 1,576.
All 384 selected bytes agreed with the corresponding bytes of the
[previous build](https://github.com/exec-software/exec-anomalous/commit/c5a0efc4525c4399190dbcc4f478cfa6650a1d6a).
The guest independently checked the entire populated template after
mapping and before user entry.

## Observations

| Run | Result |
| --- | --- |
| Five TCG traces | Ny entry once, seven transfer stores, one terminal submission, then the GetKey entry and all five imported functions |
| 95 KVM boots | Echo and exit matched the corresponding Wine run for every printable ASCII input |
| Unknown import | Zero transfer stores, `ny_plan_declined`, no application entry |
| Paired table swap | Seven transfer stores, `ny_plan_policy_mismatch`, no application entry |

The 100 successful boots used 96 or 320 MiB. Each reported one planner
retirement before launching the program. All 600 subsequent release
records restored the starting free-frame count of 24,138 or 81,482 and
reported zero owned data frames, table frames, tasks, circles and
mappings. The two refusal boots used the same planner and template.
Only import metadata differed. The release digest remains mandatory for
every operator-supplied executable.

A separate local harness invoked the freestanding Ny entry with the same
planner bytes. All 120 permutations of the five paired imports produced
the corresponding table selections. All 160 malformed samples were
declined before any transfer. These were parser checks outside the VM.

VirtualBox 7.0.16 stopped before boot. Its headless launcher required a
privilege transition unavailable in this session. No VirtualBox result
is claimed. [ADR 0256](../../docs/adr/0256-plan-a-windows-image-in-a-ny-user-task.md)
describes the remaining limits of the proof.
