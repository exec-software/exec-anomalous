---
title: "Memory Ownership Log — 2026-09-09"
date: 2026-09-09
tags: [development, kernel, memory, paging, ownership, qemu, virtualbox]
status: in-progress
domain: foundations
---

# Memory Ownership Log — 2026-09-09

## Session objective

Establish the smallest trustworthy bridge from Threshold's firmware memory map
to allocator-selected physical frames and owned virtual mappings. This work
begins after the fixed circle proof and must not promote that experiment's
static storage, gate, address, or recovery path into ABI.

## Recovery observation

Development resumed after a local power interruption. `git fsck` reported no
damage; local `main` and `origin/main` both resolved to the accepted circle
checkpoint `37fb0b7`. The dedicated `Anomalous Dev [Threshold]` VirtualBox VM
was running again with the normal image, and its serial log still contained
`boot.ready` and `bootstrap_shell.ready`.

This observation confirms repository recovery only. All emulator evidence for
the memory slice remains pending and must be produced from its eventual build.

## Proposed boundary

[ADR 0012](../../docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md)
proposes a bootstrap-processor-only manager for 4 KiB frames below four GiB.
It requires a complete version-2 handoff, kernel-owned descriptor copy,
order-independent reserved-wins normalization, conservative low/kernel/display
reservations, opaque generation-checked frame leases, managed non-W+X virtual
bindings, CR3 withdrawal before release, and verified zero-before-reuse.

The first discovery audit found a blocking flaw: Threshold currently stops E820
enumeration on firmware error or after 64 entries without reporting whether a
continuation remained. No frame allocator may consume that table until the
producer guarantees complete enumeration and the kernel requires it.

## Evidence plan

| Check | Required observation | Status |
| --- | --- | --- |
| Handoff | Incomplete enumeration cannot reach memory initialization | Pending |
| Normalization | Host vectors prove checked, aligned, reserved-wins disjoint frames | Pending |
| Ownership | Stale, altered, duplicate, mapped, and W+X operations fail without partial mutation | Pending |
| Memory smoke | Two QEMU RAM sizes complete allocate/map/switch/withdraw/clear/reuse | Pending |
| Exclusion | Normal image contains no memory-test entry or terminal event | Pending |
| Regressions | Existing check, boot, fault, circle, and shell gates remain green | Pending |
| VirtualBox | Full feature trace, followed by restored normal shell | Pending |

## Explicit limits

This is not a heap, production page-fault policy, general address-space API,
circle, vessel, task, scheduler, shared-memory design, DMA contract, or stable
ABI. The existing writable/executable physical identity aliases remain, and
the proof is single-core with interrupts disabled.
