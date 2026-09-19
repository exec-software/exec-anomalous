---
title: "Supervised Semantic Renderer Composition Log"
date: 2026-09-19
tags: [development, desktop, renderer, supervision, privacy, security, ring3]
status: proposed
domain: semantic-control
---

# Supervised Semantic Renderer Composition Log

## Starting point

ADR 0025 accepts the host-only canonical scene and its paired accessible and
machine projections. ADR 0024 accepts copied, bounded RGB8 presentation without
mapping the framebuffer into ring 3. ADR 0020 accepts a persistent supervisor,
one destructive restart, and terminal wake. None yet proves a supervised
semantic renderer, and ADR 0024's per-patch atomicity does not make a complete
768-row frame atomic across a renderer fault.

## Proposed experiment

ADR 0026 proposes a separate `supervised_renderer_test` feature. A host
conformance step will construct the actual ADR 0025 revision-1 fixture, verify
its eight-node accessible/machine parity and two actions, and emit one private
immutable render capsule from its 25-command standard-depth plan. The exact
fixture uses reduced motion, an enabled and focused primary action, a disabled
secondary action, and protected status disclosure.

The host-only scene crate and its canonical owner do not move into the kernel
or target renderer. The capsule strips private branding, controls, protected
source, machine/action/focus handles, and other authority-bearing state. It
contains only bounded public drawing fields and the fixed `Protected status`
redaction. This is a build-time conformance bridge, not a scene IPC protocol or
runtime service.

A separately linked, fixed-address `no_std` x86-64 image will consume that
capsule through a small deterministic renderer. Its ELF and mappings will be
inspected for fixed bounds, no relocation, no dynamic surface, no W+X, and no
framebuffer or staging mapping. The task receives only
`display_update | task_exit`.

## Whole-frame failure boundary

Each renderer generation receives one supervisor-only contiguous RGB8 stage:
exactly 576 pages for 1024x768x3 bytes. Display updates must be complete rows in
strict ascending order and write only that stage.

Generation 1 will first survive one controlled real PIT preemption. With the
timer then masked, it will stage rows 0 through 383 and execute the exact
expected `ud2`. The persistent supervisor will consume the fault,
destructively withdraw and clear the task, circle, channel, address space,
scratch, and stage at a safe kernel-stack checkpoint, and verify that the live
framebuffer is unchanged.

Generation 2 will receive fresh task, circle, channel, sequence, and stage
ownership under the persistent supervision relationship, stage all 768 rows,
and exit terminally. Only after the supervisor consumes that successful
complete-stage observation will the kernel mask interrupts, withdraw the
registered feature interrupt/failure surface, finish every fallible check,
construct the unique presenter, and perform one infallible full-frame copy.

This is software framebuffer failure-atomicity for the bounded proof. It does
not claim a hardware page flip, vsync, tear-free scanout, power-loss atomicity,
or recovery from a fault in the final copy.

## Privacy and evidence plan

Different protected source values must produce identical capsules and pixels,
and neither source may enter generated artifacts, the native image, kernel,
serial records, or capture. Success telemetry remains content-free. Mutable
mailbox, stack, scratch, stage, and lifecycle state must be cleared before
reuse.

Host evidence will inspect the separate ELF, exhaust malformed capsule and
stage transitions, and compare every pixel against an independently
implemented oracle that begins with the actual ADR 0025 scene. The QEMU proof
will verify the exact preemption, fault, restart, terminal exit, delayed
publication, teardown, resource accounting, and one explicit public-redaction
strict-P6 capture. Existing QEMU regressions, all-feature linking, and normal-
image exclusion remain required. VirtualBox is not required for this proposed
removable composition proof.

## Acceptance status

**Proposed.** No implementation or native evidence has been accepted yet.

## Open implementation details

- Freeze the private capsule layout and exact raster rules without exposing a
  stable format.
- Choose exact fixed user virtual addresses and post-link image/stack page
  counts beneath ADR 0026's caps.
- Make the final publication path structurally free of fallible transitions
  after its first framebuffer write.
