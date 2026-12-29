# ADR 0275 — Scope SDMA mappings to one copy

Accepted 2026-12-28 for Q35 with the hosted Vesper Radeon renderer.

## Context

The [guest-directed readback protocol](0274-direct-radeon-readback-from-the-guest.md)
binds a receipt to the selected destination. The original renderer kept
both destinations and both command pages mapped until shutdown. Its
tests could confirm a fence, but could not show that a completed scene
gave up access to the active buffers before CPU readback.

## Decision

Pin the [Vesper memory planner](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/ed8d6a0fb3ed51dc838af9305f6b5344b33a892e/docs/adr/0012-scope-radeon-mappings-to-a-copy.md).
Freestanding Ny lays out a reserved GPU virtual address range with six
unmapped guard pages. The Linux adapter checks every descriptor and both
packets. The source, each destination and each command page have separate
buffer objects. Only the three objects required for one copy enter the
submission list and receive SDMA mappings.

The renderer must observe a fresh completed fence, an intact context
and three successful unmaps before it reads pixels or advances the
receipt. A partial map unwinds in reverse order. Uncertain revocation
retires the renderer with the reservation held for Linux to reclaim on
process exit. The guest's existing refusal path replays the scene on CPU.

Keep the ordinary image, GPU queue protocol, application rights, renderer
label and Threshold scanout unchanged. Add a standalone Djinn check of
the mapping lifecycle so a contributor can verify the adapter without
access to the reference board.

## Alternatives and consequences

Keeping all ranges mapped saves six operations per copy and leaves the
idle slot accessible. Creating fresh GPU allocations on every frame
would also discard reusable storage. Reusing five objects with temporary
mappings keeps the fixed allocation budget while restricting access in
the SDMA address space. Measure these operations before considering a
pipelined queue.

GL retains the imported output. Linux owns device assignment, GPU page
tables, IOMMU policy, scheduling, firmware and reset. Observing successful
unmaps through amdgpu does not independently verify hardware invalidation
or qualify bare-metal isolation.

## Verification

Follow the [readback checks](../optional-runtime.md#radeon-sdma-readback).
Run `vesper-sdma-policy-smoke` and `vesper-sdma-memory-smoke` without
hardware, then `uniscreen-sdma-guest-smoke` in QEMU. On the reference
8060S run `uniscreen-sdma-smoke` with KVM and TCG. Two separate test
renderers withhold the fence and the last unmap result respectively.
Both must preserve the preceding receipt and pixels and match a CPU boot
through desk changes and Settings. Confirm the ordinary queued Radeon,
Mesa and CPU desktop checks still pass.
