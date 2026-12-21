---
title: "Anomalous — Threshold kernel streaming"
date: 2026-12-21
tags: [boot, threshold, memory, antimatter, native-abi, desktop]
status: active
---

# Threshold kernel streaming

[ADR 0199](../../docs/adr/0199-stream-threshold-kernel.md) removes the
conventional-memory constraint that the
[continuation build](2026-12-21%20Native%20Antimatter%20Continuation%20Log.md)
had filled. The BIOS path now reuses 32 KiB for an entire kernel.
The normal Antimatter kernel payload stayed byte-for-byte identical.
Stage_2 grew from 2,471 to 2,695 bytes, moving the kernel from LBA 7
to LBA 8. The launcher and loader both follow the manifest.

## Reproduce the loader test

```sh
make threshold-stream-smoke
make smoke
make desktop-smoke
make workspace-smoke
```

The first target uses a temporary disk copy. The payload compares
every loaded byte with a second copy supplied independently at 8 MiB.
The test preloads BSS and the next byte with a nonzero value. The
guest checks zero-fill and the untouched guard. Negative controls
changing a file byte, BSS byte or guard in the reference all produced
the mismatch exit.

| Case | Observation on QEMU TCG and KVM |
| --- | --- |
| 384 KiB + 1 byte, no BSS | First padding byte stayed outside the copy |
| 384 KiB + 511 bytes, 4 KiB BSS | File, zero-fill and guard matched |
| 4 MiB | All 128 transfers matched |
| Changed last byte after checksumming | Kernel load failure |
| 4 MiB + 1 byte | Invalid manifest |
| 24 MiB linked extent on a 16 MiB VM | Memory discovery failure |

The committed target uses TCG. The additional KVM run selected the host
CPU. A rejection required the expected VGA text. A timeout or missing
kernel event alone could never count as a refusal.

## Linked kernels

Separate test builds added a repeating four-byte fill at the end of
page-aligned read-only data. The ordinary Rust smoke kernel also had
its zero-fill section extended. The shipped images contain no test fill.

| Kernel | File bytes | Bytes with BSS | Result |
| --- | ---: | ---: | --- |
| Ordinary smoke at both limits | 4,194,304 | 67,108,864 | Reached boot and interrupt readiness on TCG and KVM |
| Antimatter continuation | 393,216 | 872,448 | Same kernel as the previous package |
| Antimatter with 43 added pages | 569,344 | 1,048,576 | Matrix save, refusal, cold reopen and follow-up passed on both engines |
| Antimatter with 44 added pages | 573,440 | 1,052,672 | Image builder rejected the resident end at 0x201000 |

The ordinary smoke launcher used a different CPU argument list from
the application launcher. The first private KVM wrapper stopped before
starting QEMU. Passing the accelerator and host CPU directly let both
runs complete. Separate linker probes accepted both exact limits and
rejected an extra byte in either section.

The native profile has 172 KiB of growth across file content and BSS
combined. Expanding the owned supervisor mapping is a separate task.
The ELF adapter remains paused at the
[task ID checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration).

## Destination checks

A temporary stage_2 test replaced only the call to E820 discovery with
a table copy, then used the normal destination validator. Twelve TCG
cases passed. Reversed adjacent grants, disabled and empty reservations,
reservations touching either endpoint and a grant extending past 4 GiB
were accepted. The validator rejected a one-byte gap, reservations at
the first and last bytes, a nonvolatile overlap, a wrapping range, a
partial last frame, two grants splitting a frame and a conflict at
record 64. This tests interpretation of the table. Direct firmware
enumeration fault injection remains open.

## Desktop and application checks

The desktop restored the same public frame after two shell visits with
private input. Workspace tests matched 21 keyboard, 465 pointer and
appearance, and 26 graphics frames. The packaged GTK run used a
temporary profile and keyring. It seeded two pages with the earlier
history launcher, continued onto page 3, answered after reopening and
recovered a second continuation on page 4. All 21 guest images and 21
window captures matched the previous run byte for byte.

VirtualBox 7.0.16 stopped before the first serial byte. Its headless
launcher reported that its effective UID was not root. The session
disallows gaining privileges on exec. No host settings were changed.

## Regression results

All 450 commands in `make check` ran in order. All 38 companion
targets passed on the same code snapshot, including normal-image
exclusion. The baseline passed 730 kernel, 102 runtime and 167 executor
tests. The launcher suite passed 41 tests and xtask passed 520.
Earlier profiles reproduced 2,861 exact receipts. Matrix matched 45
invocations across 38 roots.

All eight packaged modes passed on both engines. The baseline reader
matched its reference exchanges, navigation frames, disk and shutdown
accounting. An independent build reproduced the packaged disk exactly.
The package uses the ordinary 384 KiB kernel and retains the existing
Linux-hosted model worker.
