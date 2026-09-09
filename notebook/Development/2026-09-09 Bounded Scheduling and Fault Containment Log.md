---
title: "Bounded Scheduling and Fault Containment Log"
date: 2026-09-09
tags: [kernel, scheduler, x86-64, preemption, fault-containment]
status: active
domain: operating-system
---

# Bounded Scheduling and Fault Containment Log

## Proposal checkpoint

**Proposed, not yet observed:** ADR 0015 bounds the next experiment to two
allocator-backed, one-task circles. A real PIT IRQ0 will preempt each task once,
the first task will resume and execute one exact `ud2`, and the exception path
will fault only that task before the healthy peer resumes and completes.

The design does not reuse the static TSS RSP0 stack for suspended contexts.
Each task owns a distinct aligned four-page supervisor privilege stack and one
fixed 176-byte saved user frame. The scheduler must keep the task identity,
address-space root, frame extent, and selected TSS RSP0 inseparable at every
return boundary.

The fixed ownership target is:

| Resource | Per task | Two-task proof |
| --- | ---: | ---: |
| User data frames: RX code, RW+NX mailbox, RW+NX stack | 3 | 6 |
| Supervisor privilege-stack frames | 4 | 8 |
| Private page-table frames | 4 | 8 |
| Total free-frame delta | 11 | 22 |

No new occult noun is proposed. This is conventional scheduler mechanism under
the already accepted task and circle vocabulary. The low-level policy remains
neutral to whether a later workload is directed by a person, AI, or another
authorized client.

## Planned evidence

- architecture-neutral task and fixed round-robin scheduler transition tests;
- x86-64 frame-layout, exact selector/flags, privilege-stack ownership, and TSS
  RSP0 update tests;
- one strict 25-record QEMU lifecycle with debug-exit status 33;
- normal-image exclusion for every feature-only gate, hook, payload, fixture,
  marker, and event name;
- all prior QEMU regression targets;
- the identical strict lifecycle under the dedicated VirtualBox VM; and
- a rebuilt normal image left running at the bootstrap shell afterward.

## Claim boundary

This work must not be recorded as a general scheduler, production fault
recovery, process or vessel model, syscall ABI, FPU/SIMD context switch, SMP
implementation, fairness guarantee, or authenticated human/AI integration.
Tick values may vary between emulators, but the two-preemption order, exact
contained fault, peer continuation, ownership delta, cleanup, and record count
may not.

## Results

Implementation and emulator evidence are pending. ADR 0015 remains Proposed
until the complete acceptance suite passes and a normal VirtualBox image is
restored.
