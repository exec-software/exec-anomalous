---
title: "Owned Workspace Admission Log"
date: 2026-10-05
tags: [native, workspace, ownership, admission, qualification]
status: qualification-in-progress
---

# Owned Workspace Admission Log

## Scope

[ADR 0067](../../docs/adr/0067-qualify-retained-native-workspace-admission.md)
adds the opt-in `owned_workspace_test` profile. It runs the existing workspace
under one retained prepared launch with explicit low-address RX/RW regions and
a 64 KiB user stack. It preserves the GPR/CR0.TS execution contract, fixed
`INT 0xf3` mailbox, physical input adapter and complete-row presentation.

This is the native admission prerequisite identified by the
[portable bridge log](2026-10-05%20Editor%20Workspace%20Bridge%20Log.md).
The native editor bridge remains disabled. This gate adds no three-task
coordinator, eager FP context, document service, disk access, filesystem,
Electron frontend or general application launcher.

The selected layout owns 32 RX pages at `0x400000`, eight RW/NX pages at
`0x800000`, and 16 RW/NX stack pages below the existing owned stack top.
The mailbox occupies only the first data page; initialized data starts at
`0x801000`. Six surrounding guard pages and the reserved low 2 MiB remain
unmapped to userspace. The exact geometry is selected by trusted profile code,
not payload metadata. Earlier application and workspace profiles keep their
existing layouts and limits.

The retained launch owns 69 frames in five leases: 56 user data frames, four
transition-stack frames and nine page-table frames. The private 576-frame
presentation stage brings the live total to 645 frames in six leases. The
framebuffer callback switches temporarily to bootstrap CR3 with IF clear on
the retained transition stack, then restores and revalidates the exact root.
It performs no user copy or dispatch. Terminal withdrawal restores bootstrap
CR3, TSS.RSP0, CR0.TS and continuation before clearing and releasing storage.

Every startup first admits and retires separate guard-write and NX-execution
owners before the interactive desktop. Their exact fault frames are checked.
Each admission checks zeroed private data beyond the earlier 8 KiB limit and
the bottom of the full user stack, then checks written canaries at retirement.
Ordered lifecycle records expose geometry, population and exact restoration.
Runtime invariant failures retain ownership and fail closed.

## First candidate and alias correction

The first 96 MiB TCG boot completed guard and NX retirement but withdrew the
desktop with `user_fault` before frame 1. Cleanup restored resources and the
shell. A separate GDB run identified the first rite call: the reused header
reader required an identity-mapped address below 4 GiB, while the retained
mailbox uses a validated high supervisor alias. The prior static review missed
that transport contract incompatibility; its no-blocker conclusion was
superseded by the guest result. Both diagnostic runs are retained.

Commit `3ee99fa` adds a fixed 40-byte volatile header copy after exact retained
frame/root/task/mailbox validation, followed by the existing pure decoder.
Legacy transport range checks remain unchanged. Focused kernel tests (542),
feature Clippy and image construction passed. The user ELF/RX/RW bytes are
unchanged. A fresh kernel review and full qualification follow this correction.

## Final-candidate static emitted review

Evidence lives under
`/home/nathan/Documents/Codex/2026-10-03/let/work/owned-workspace-admission/`.
Implementation checkpoint `b77c7b6` was pushed before guest qualification.
The final `source-freeze-v2.json` records 420 non-Markdown files after the
`3ee99fa` correction. Final artifacts and reviews use the `-v2` evidence paths;
the original candidate and failed preflight remain separately retained.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Kernel ELF | 2,680,520 | `858f995ff71dc1aa192833135963574a252e89babf023b8185a3f0cf06126fb3` |
| Kernel flat image | 339,968 | `d4bf85802047df0ef01a89e8aba8edbc64e65f22dfd59cdb823692ef8ceaa9ed` |
| Workspace ELF | 2,299,872 | `2b7948165eb6590e2aaa460a1dc1f67f1ea002d8f6ac01c3adcbfef77fe06771` |
| Workspace RX | 88,690 | `b2bf28918f6ac7e8418b6b2590cee791d53312ac61faa2bffbee8208f4c4900c` |
| Workspace initialized RW | 16 | `814dd7b9784d57c15b9c2972e9b4fd6cf7e164f8162a934bdb2452a413dab1f7` |
| Threshold boot image | 16,777,216 | `07d431becbe325a36403a8491566eed14f782261054b3b8e547952e27bcd1025` |

The fresh user review closes 496 register calls/tails, 25 local jump tables,
1,810 direct transfers and 99 balanced local stack graphs. Its conservative
entry bound is 61,240/65,536 bytes, leaving 4,296 bytes. The intentional jump
at `0x400069` to NX data at `0x807000` is a separately resolved fault boundary.
There are no unresolved executable transfers, dynamic stack adjustments,
red-zone accesses or admitted SIMD/MMX/x87 instructions. Two unreachable
recursive UTF-8 diagnostic edges are excluded with source-invariant binding;
ordinary panic paths remain charged. The previous graph was only a review aid.

The fresh kernel review closes 169 admitted functions, 34 manual indirect
sites, 19 control-flow-proven register definitions and seven local tables.
Bootstrap plus one IRQ uses at most 28,191/65,536 bytes. The rite gate plus
its nested idle IRQ uses 5,310/16,384 bytes; fault and IRQ bounds are 1,567
and 1,111 bytes. No admitted unresolved transfer, cycle, dynamic stack
adjustment or SIMD/MMX/x87 instruction remains. Nonlocal entry/resume and the
temporary presentation root switch have separate instruction-bound reviews.
Fatal Rust panic diagnostics and unreachable compiler-builtins/libm remain
outside the admitted-return graph; structured runtime fatal paths are included.
These bounds assume the reviewed sole-BSP, IF and masked-NMI policy.

All initialized allocated kernel sections match the retained flat image.
The embedded RX/RW spans equal the retained workspace ELF loads and exact fault
markers. Threshold manifest/checksums pass. The kernel leaves 53,248 bytes in
the 384 KiB staging limit and ends resident storage at `0x1a4000`, below 2 MiB.
Static review does not establish guest outcomes.

## Qualification in progress

Guest matrix, required regression checks, default artifact comparison and final
memory totals will be recorded here after completion. Failed preliminary
attempts remain in the evidence directory.

## Following gate

One coordinator must retain the independently owned workspace, editor and
durable service. It needs explicit task-bound routes, focus fencing for actions
already delivered, service-failure isolation and qualified storage for committed
and pending editor frames. The two 18,432-byte content frames do not fit in
the workspace's remaining stack margin. The workspace's TS prohibition and
the application's eager CPU-state contract also need deliberate composition.
Neither increasing a task count nor copying the portable bridge onto this
stack establishes that next gate. Full native Antimatter remains product
Milestone 1, beyond this single-workspace admission.
