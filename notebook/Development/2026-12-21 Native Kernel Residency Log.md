---
title: "Anomalous — Native kernel residency"
date: 2026-12-21
tags: [kernel, memory, paging, native-abi, antimatter, matrix]
status: active
---

# Native kernel residency up to 4 MiB

[ADR 0200](../../docs/adr/0200-expand-native-kernel-residency.md)
lets native manifest kernels use a second supervisor page table.
The kernel begins at 1 MiB and the first user page stays at 4 MiB.
The ordinary Antimatter build now occupies 860 KiB including BSS,
leaving 553 pages or 2,212 KiB. The earlier
[Threshold proof](2026-12-21%20Threshold%20Kernel%20Streaming%20Log.md)
had 43 pages left. This change adds 510 pages of usable headroom
after accounting for the new build's two additional pages.

## Reproduce the proof

Provision the same two Matrix editions as the
[continuation build](2026-12-21%20Native%20Antimatter%20Continuation%20Log.md#try-it).
Use the ordinary image for interactive testing.

```sh
cargo test -p kernel --lib --features native_renderer_baseline_test
cargo test -p xtask
make native-renderer-baseline-smoke
make native-renderer-residency-smoke
```

The last target builds the baseline first. It then uses a test-only
linker symbol to insert 553 pages before the read-only payloads in this
build. The image builder names the second disk
`build/native-renderer-residency-test.img`. Writable state starts at
0x38a000, BSS starts at 0x38b000 and the exclusive end is 0x400000.
The on-disk baseline stays at `build/native-renderer-baseline-test.img`.

## Boundary measurements

The middle two rows used temporary linker copies that grew only BSS.
The file stayed the same size, so a decision based on the file length
alone would have missed the first extra page. Each run used 96 MiB of
RAM. Free frames were recorded at boot before acquiring the task leases.

| Image | File bytes | Bytes including BSS | Kernel end | Table frames in use | Free frames at boot |
| --- | ---: | ---: | --- | ---: | ---: |
| Baseline | 401,408 | 880,640 | 0x1d7000 | 10 | 24,072 |
| First table full | 401,408 | 1,048,576 | 0x200000 | 10 | 24,031 |
| One page into second table | 401,408 | 1,052,672 | 0x201000 | 11 | 24,030 |
| Both tables full | 2,666,496 | 3,145,728 | 0x400000 | 11 | 23,519 |

The two endpoints ran on KVM and TCG. The BSS-only boundary cases ran
on TCG. All six runs reported the expected table count, 856 data frames
and six leases for every one of 16 ready records. All six final storage
images agreed byte for byte. Another page of BSS ending at 0x401000
failed image admission. The generic Threshold limits remain 4 MiB of
file content and 64 MiB with BSS.

## Ownership and recovery

The host tests exercised one interval crossing the boundary, an upper
interval without a low leaf, gaps, exact parent and leaf permissions,
denial of user copies into supervisor memory, missing low ancestors
and exhaustion of the 32-table budget. They distinguish a changed
ancestor set from exhausted capacity. A failed clear kept ownership
until retry finished wiping and releasing the tables. A stale 512-page
reservation failed manifest launch before allocation.

Both full-size guests saved a Matrix conversation, rejected stale and
invalid updates, recovered after a cold reopen and isolated the legacy
volume. Both continued a conversation past an occupied page and
answered a follow-up with a fresh Linux-hosted Qwen3 worker. The
ordinary package used a disposable profile and keyring for the GTK
check. Its 21 guest frames and 21 window captures matched the previous
package byte for byte.

VirtualBox stopped before any guest serial output. Its headless launcher
requires an effective UID this session cannot acquire. No VirtualBox
boot or physical-machine result is claimed.

## Other profiles and comparisons

The manifest, execution, setup, setup-state and setup-completion proofs
ran at 96 MiB and 320 MiB, first with the normal layout and again with
1 MiB of extra BSS in a disposable build tree. The enlarged images used
1,572,864 to 1,708,032 resident bytes. All five proofs accepted the
extra table and preserved their application outcomes. The original
manifest proof still admitted four packages and refused six. The
completion proof reopened the committed state without a sector change.

The Threshold stream, development desktop and workspace checks passed.
The workspace reproduced 21 keyboard, 465 pointer and appearance, and
26 graphics frames. The eight ordinary Antimatter modes passed on KVM
and TCG, including the reference exchanges, navigation frames, disk
and shutdown counts used for ELF comparison. Earlier host profiles
reproduced 2,861 receipts and all 45 Matrix invocations across 38 roots.

## Final verification

All 450 commands in `make check` ran in order and passed. The 38
companion targets also passed on the first run. Rebuilding with
`make native-renderer-residency-smoke` in the main checkout reproduced
both packaged disk images byte for byte. The full-size guest again
saved a 4,454-byte reply and passed the cold reopen and isolation checks.
