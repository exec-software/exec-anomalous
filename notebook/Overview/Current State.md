---
title: "Anomalous — Current State"
date: 2026-09-09
tags: [status, milestone, boot, kernel, memory, interrupts, input, shell, circle, ring3, scheduler]
status: active
domain: foundations
---

# Anomalous — Current State

## Verified today

Milestone 1 kernel foundations are in progress atop the demonstrated
milestone-0 seed. These are observed capabilities, not roadmap claims:

- Threshold owns the BIOS boot path; GRUB is not involved.
- Its manifest independently describes and checks the second stage and kernel.
- Threshold reaches x86-64 long mode and hands a versioned `boot_omen` to the
  allocation-free Rust kernel.
- The kernel validates the handoff, reports memory and display state over COM1,
  and draws the initial neumorphic framebuffer surface.
- The kernel loads its own GDT and TSS, provides fixed privilege, double-fault,
  and NMI stacks, and installs a fatal handler for all 32 CPU exception vectors.
- A bounded QEMU fault image proves that only the exact armed invalid-opcode
  vector, address, and selector are accepted as test success.
- The bounded QEMU smoke test reaches `boot.ready`.
- The VirtualBox VM `Anomalous Dev [Threshold]` reached `boot.ready` with a
  1024 by 768, 24-bit framebuffer on 2026-09-08.
- Normal images continue into a bounded bootstrap command loop that drains a
  private interrupt-fed PS/2 channel through a separate provisional US ASCII
  adapter, with a fixed-capacity editor, framebuffer or VGA-text output, and
  five read-only commands.
- Host tests cover private PS/2 decoding, typed queue/loss behavior, layout,
  editing, and command classification. The fresh QEMU shell smoke test corrects
  `versiom` with Backspace plus `n`, then verifies privacy-safe `echo` and
  unknown dispatch while proving its privacy marker is absent from serial
  telemetry.
- An earlier VirtualBox shell checkpoint accepted all five built-ins, an edited
  command, private `echo` content, and unknown input; it remained running at the
  next prompt while COM1 exposed only static command kinds and structured
  results.
- The diagnostic-fault refresh of that VM emitted `kernel.fault_path.ready`,
  accepted an injected `version` command, emitted the next prompt, and remained
  running.
- The feature-only first-circle image completes three ring-3 generations under
  both QEMU and VirtualBox: exact supervisor-read error `0x5`, exact NX-stack
  fetch error `0x15`, verified teardown after each generation, and a clean
  terminal generation.
- The strict QEMU validator derives exact fault addresses from the built ELF,
  checks the complete structured lifecycle, and proves the prototype is absent
  from the normal image. At that checkpoint, the dedicated VirtualBox VM was
  restored to the normal bootstrap shell and observed running at its prompt.
- Threshold now attests only a complete version-2 E820 enumeration. It requires
  VBE 2.0 or newer, selects version-appropriate legacy or linear framebuffer
  fields, and validates geometry, extent, channel separation, and occupied-
  memory separation before graphics activation or publication. The kernel
  independently copies and validates both handoff descriptions, including RGB
  bit-depth bounds and non-overlap, and fails closed with attributable machine
  and human diagnostics.
- The accepted bounded memory manager normalizes whole frames below four GiB,
  reserves low, kernel, and framebuffer memory, and grants allocator- and
  generation-bound leases whose complete extents are cleared and verified.
- Feature images at 96 MiB and 320 MiB under QEMU and 512 MiB under VirtualBox
  proved two allocator-backed address spaces, A-to-B-to-A marker separation,
  explicit rejection of overlap, duplicate binding, and active-root destruction,
  CR3 withdrawal, zeroed same-frame reuse, and exact free-count restoration.
- ADR 0013's BSP-only `legacy_pc` backend installs distinct returning IRQ entry,
  owns PIC/PIT/8042 initialization, advances immutable boot timebase generation
  1, and publishes fixed typed physical transitions with exact loss before later
  delivery. Loss contains IRQ1 until bounded device reinitialization advances
  the source generation and restarts its sequence. NMI remains masked.
- QEMU and VirtualBox each reported initial PIC masks 255/255 and active masks
  252/255, eight real PIT interrupts, and 24 ordered private generation-1
  keyboard transitions at sequences 0 through 23. QEMU advanced tick 0 to 8;
  VirtualBox advanced tick 1 to 9 and reported 130,674 free feature-image frames.
  Both preserved return state, reported exact generation-1 loss at sequence 88
  with count 1, contained IRQ1 at master mask 254, completed bounded device
  reinitialization, rearmed generation 2 at master mask 252, delivered
  generation-2 sequences 0 through 1, restored final masks 255/255, and exposed
  no private probe, error, or fatal record in COM1.
- ADR 0014's fixed feature-only proof binds allocator-backed, one-shot ring-3
  tasks to kernel-owned circle, task, endpoint, sigil, local-binding, and
  lineage records. Task-local references resolve through composite authorized
  queue calls, accepted messages are copied and stamped from current kernel task
  state, and the two synthetic producer roles use byte-identical code without
  turning their labels into authentication.
- The strict QEMU control proof accepted exactly 28 structured records and
  restored its initial 65,114 free frames. The dedicated VirtualBox VM
  `Anomalous Dev [Threshold]` reproduced the exact 28-record lifecycle and
  restored its initial 130,667 free frames. Both runs completed without an
  error or fatal record.
- Independent final review made raw queue mutation module-private, required
  composite authorized calls and complete occupied-record validation, made
  sigil allocators fail closed, and derived receiver and final accounting from
  the lifecycle before the final emulator evidence was generated.
- ADR 0015's feature-only scheduler admits two allocator-backed tasks with
  private roots, distinct privilege stacks, and exact saved contexts. Two real
  PIT IRQ0 deliveries preempt them once each; one exact resumed-task `#UD`
  faults only that task, and the peer then resumes and completes.
- The strict QEMU scheduler proof accepted exactly 25 records at PIT ticks 1
  and 2, restored all 65,112 initial free frames, and restored every task,
  circle, context, queue, lease, bound-lease, and mapping count. The exact
  512 MiB VirtualBox VM reproduced the lifecycle at ticks 2 and 3 and restored
  all 130,665 initial free frames.
- Independent scheduler reviews hardened complete frame/snapshot validation,
  static unexpected-exception diagnostics, privilege-stack and address-space
  ownership, normal-image exclusion, malformed/mutated transcript rejection,
  and successful-path scrubbing. Partial setup or teardown remains terminal and
  quarantines any ownership not conclusively withdrawn.
- The normal image passed feature exclusion, was restored to the dedicated VM
  with 130,683 free frames, reported `bootstrap_shell.ready` without an error or
  fatal record, and remains running. At the earlier interrupt acceptance
  checkpoint, this image also corrected `versiom` with Backspace plus `n`,
  accepted the resulting `version` through IRQ1, and emitted the next prompt.
- On 2026-09-09, the latest `make check` passed 3 `anomalous-abi` tests, 214
  base kernel tests, 220 scheduler-feature kernel tests, 26 `xtask` tests, and
  host and target Clippy with warnings denied. Fresh smoke, fault, circle,
  control, memory, interrupt, shell, scheduler, and normal-exclusion gates all
  passed.
- Independent final review closed fatal serial-boundary, strict transcript,
  empty-IRQ reset, protocol-byte handling, exact PIT-write coverage, and complete
  feature-helper exclusion gaps before the final QEMU and VirtualBox evidence
  was regenerated.

The seed commit is `ad53279`; the bootstrap-shell checkpoint is `9025a4e`;
the diagnostic-fault checkpoint is `03b852a`; ADR 0011 was proposed at
`603381e`; the first-circle implementation checkpoint is `1d11e3b`; its
accepted hardening checkpoint is `37fb0b7`; ADR 0012 was proposed at `a7696ab`;
the bounded-memory implementation checkpoint is `9d37fd0`; its authority
hardening checkpoint is `1eb2a61`; and its acceptance checkpoint is `da3e639`.
ADR 0013 was proposed and backed up at `1787d1b` before implementation.
The accepted ADR 0014 implementation checkpoint is `7663420`; final
sequence-state invariant hardening is in pushed checkpoint `ba5f513`. ADR 0015
was proposed at `488a68f`; its reviewed implementation checkpoint is
`8e0f85d`.
Generated images, logs, screenshots, and debug artifacts remain under the
ignored `build/` directory.

After a power interruption on 2026-09-09, `git fsck` was clean, local and
remote `main` still matched `37fb0b7`, and the dedicated VirtualBox VM returned
to its normal bootstrap-shell image. This was recovery evidence only; the
memory ownership evidence was subsequently generated from the hardened images.

## Fixed first-circle proof accepted

ADR 0011 bounds the first isolation experiment. The feature-only x86-64 image
uses a private CR3 and one fixed ring-3 window across
three generations: exact denial of a present supervisor-only read, exact denial
of a present NX-stack fetch after a clean restart, and a terminal report from a
second clean restart. Each generation must restore the original CR3, clear its
private page tables and code, data, stack, and privilege-stack residue with
volatile writes, and verify zero before replacement.

Host checks, the strict `make circle-smoke` event sequence, normal-image
exclusion, existing QEMU regressions, and the VirtualBox run all succeeded on
2026-09-09. This is verified capability only for the fixed test image; it does
not generalize the policy or lifecycle machinery named below.

## Bounded bootstrap memory ownership accepted

ADR 0012 accepts the BSP-only ownership slice. The strict QEMU proof reported
24,162 free frames at 96 MiB and 81,506 at 320 MiB, an exact 57,344-frame delta
for the 224 MiB RAM difference. Both runs selected data frames `0x17d000` and
`0x17e000` and roots `0x17f000` and `0x183000`. The dedicated 512 MiB VirtualBox
run reproduced the lifecycle with eight normalized regions, 130,675 free and
917,901 unavailable frames, the same extents and markers, and no error or fatal
record.

Independent review drove fixes for allocator-instance provenance, unsafe
physical-clear authority, mapped-lease transfer, fail-closed framebuffer
parsing and reservation, strict transcript prerequisites, and visible packed-
pixel failure diagnostics. `make check`, all existing QEMU smoke suites,
normal-image exclusion, the two-size memory proof, and VirtualBox all passed.
The ignored `build/virtualbox-memory.log` preserves the local VM trace.

The result is ownership bookkeeping, not general isolation: it has no heap or
general process model, is BSP-only, trusts truthful firmware after structural
checks, and retains Threshold's writable/executable identity map for the first
four GiB. Direct BIOS E820 fault injection and repeated singleton publication
are not host-executed; code review covers those transitions, QEMU and VirtualBox
execute the production initializer, and kernel tests plus emulator gates cover
its fail-closed handoff boundary.

## Not implemented

The kernel does not yet have a heap or general-purpose allocator, production
scheduler, general user address spaces, process isolation, general IPC,
filesystem, package manager, or secure user shell. It has no general task/circle
runtime or vessel supervisor. It also has no ACPI/APIC topology, SMP interrupt
routing, calibrated or wall-clock time, deadlines, general preemption policy,
or user-space device/input model. Outside fixed test features, Rust code
executes with kernel privilege and exceptions are fatal rather than recoverable.
NMI remains masked, and the fixed exception and scheduler privilege stacks have
no guard pages. The legacy interrupt backend, provisional keyboard layout, and
bootstrap interpreter are bring-up aids, not production platform support, a
full input stack, or Canticle. The boot image is integrity-checked but not
cryptographically verified.

These omissions matter when describing the first shell: an interactive loop in
the current kernel can be a bring-up instrument, but it cannot be presented as
a secure user shell or a vessel.

## Immediate direction

The product-facing destination is a usable shell with simple commands. The
first interactive proof is now deliberately isolated as a temporary bootstrap
interface; the foundational question is which minimum kernel mechanisms must
exist before the real language and shell can move into an unprivileged vessel.

A working dependency sketch, not yet an accepted plan:

1. establish attributable faults and deterministic test entry points
   (**implemented for x86-64 CPU exceptions**);
2. prove one fixed private-CR3 ring-3 boundary and clean replacement
   (**implemented and accepted in ADR 0011**);
3. establish bounded bootstrap physical and virtual memory ownership
   (**implemented and accepted in ADR 0012; general ownership remains open**);
4. add interrupts, time, and an input transport
   (**implemented and accepted in ADR 0013; general platform support remains open**);
5. define task, circle, IPC, and sigil primitives
   (**fixed allocator-backed ring-3 proof implemented and accepted in ADR 0014;
   general facilities remain open**);
6. prove bounded preemption, private saved contexts, and one task-local fault
   with peer continuation
   (**fixed two-task PIT proof implemented and accepted in ADR 0015; production
   scheduling, supervision, and general recovery remain open**);
7. expose semantic rites through one versioned invocation path;
8. place a shell projection and machine client over that same path.

The implemented harness shortens feedback loops, accepts only bounded printable
ASCII, exposes no implied security boundary, and does not implement or freeze
the proposed Canticle syntax or ABI.

ADR 0012 accepts the first bounded portion of step 3: reject incomplete firmware
maps, normalize and reserve physical extents, grant allocator- and
generation-checked frame leases, and prove two owned non-W+X mappings at one
virtual address can be withdrawn and cleared before reuse. General physical and
virtual memory management remains a later design rather than an implication of
this bootstrap proof.

## Interrupt, time, and input delivery accepted

ADR 0013 accepts the bounded slice: BSP-only returning IRQ entry over a
replaceable `legacy_pc` PIC/PIT/8042 backend, fixed typed per-source records,
nonwrapping source and timebase identity, same-timebase monotonic ticks, explicit
loss and controlled generational rearm, and a private physical-key stream below
layout interpretation. The legacy backend is used only because `boot_omen` does
not yet carry ACPI/MADT topology.

The implementation keeps physical human input and AI authority distinct. AI
clients will later use authenticated IPC and versioned invocations; they cannot
fabricate keyboard transitions through this path. COM1 remains diagnostic
output rather than a control channel. The accepted proof supplies only the
hardware mechanism and metadata boundary—not IPC, authorization, exec-hag, or
semantic AI control.

## Fixed task, circle, IPC, and sigil proof accepted

ADR 0014 accepts the bounded experiment: fixed-capacity kernel-owned
identity and authority tables bound to allocator-backed, one-shot ring-3 tasks.
Task-local sigil references authorize copied messages to one two-slot endpoint,
while the kernel stamps provenance that user state cannot replace. Sequential
synthetic human and machine fixtures run byte-identical producer code before a
receiver drains both records in order.

`make check` passed 3 ABI, 193 kernel, and 22 verifier tests plus warning-denied
target Clippy. All QEMU regressions and normal-image exclusion passed. The
control proof produced exactly 28 records and restored 65,114 free frames under
QEMU and 130,667 under VirtualBox. The normal image is restored and running at
`bootstrap_shell.ready` with 130,683 free frames and no error or fatal record.

This result is explicitly not a scheduler, stable syscall or IPC ABI, general
circle or vessel runtime, authenticated identity system, semantic rite path,
Canticle, or exec-hag. The role fixtures provide synthetic attribution, not
authentication.

## Bounded preemption and user-fault containment accepted

ADR 0015 accepts the next fixed mechanism proof. An architecture-neutral
round-robin table composes ready, running, suspended, faulted, and exited task
transitions. The x86-64 harness binds two contexts to separate one-task circles,
private roots, and allocator-owned 16 KiB privilege stacks. Exactly two real
PIT IRQ0 deliveries preempt each task once. The first task then resumes and
executes one exact `ud2`; the kernel faults only that task and resumes the peer,
which verifies private continuity and completes.

`make check` passed 3 ABI tests, 214 base kernel tests, 220 scheduler-feature
kernel tests, and 26 verifier tests plus warning-denied Clippy. The strict
25-record QEMU proof observed ticks 1 and 2 and restored 65,112 free frames. The
exact VirtualBox VM reproduced it at ticks 2 and 3 and restored 130,665. All
prior QEMU regressions and normal-image exclusion passed before the ordinary VM
image was restored and left running at `bootstrap_shell.ready` with 130,683
free frames.

This is not a production scheduler, general preemption or fault policy, stable
context/syscall ABI, authenticated human/AI control path, vessel supervisor,
SMP implementation, extended-state switch, or denial-of-service boundary.
Successful teardown is complete; setup or teardown inconsistency is terminal
and leaves any unresolved ownership quarantined until halt.

## Interactive proof implemented

The first vertical slice now:

- accepts bounded PS/2 input through a host-tested decoder;
- separates a literal line classifier from built-in dispatch;
- invokes only `help`, `version`, `about`, `clear`, and `echo`;
- renders human output while emitting privacy-limited structured outcomes; and
- runs through an automated injected-keyboard QEMU test.

The next language proof is host-side: compare syntax candidates against the
research corpus, then implement a parser, formatter, canonical AST, and
round-trip vectors with no system effects. The real shell still waits for an
isolated user-space vessel.

## Evidence pointers

- [`README.md`](../../README.md) — current supported build and boot workflow
- [`docs/roadmap.md`](../../docs/roadmap.md) — capability gates
- [`docs/architecture/boot.md`](../../docs/architecture/boot.md) — implemented Threshold path
- [`docs/architecture/kernel.md`](../../docs/architecture/kernel.md) — implemented fault, fixed isolation, memory, and interrupt/input paths
- [`docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md`](../../docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md) — accepted fixed isolation proof
- [`notebook/Development/2026-09-09 First Circle Log.md`](../Development/2026-09-09%20First%20Circle%20Log.md) — implementation and evidence trail
- [`docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md`](../../docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md) — accepted bounded frame and mapping ownership proof
- [`notebook/Development/2026-09-09 Memory Ownership Log.md`](../Development/2026-09-09%20Memory%20Ownership%20Log.md) — recovery, implementation review, and acceptance evidence
- [`docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md`](../../docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md) — accepted returning IRQ, monotonic timebase, and private physical-input proof
- [`notebook/Development/2026-09-09 Interrupt Time and Input Log.md`](../Development/2026-09-09%20Interrupt%20Time%20and%20Input%20Log.md) — implementation, human/AI authority split, and acceptance evidence
- [`docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md`](../../docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md) — accepted fixed one-task-circle, local-sigil, and copied-IPC proof
- [`notebook/Development/2026-09-09 Task Circle IPC and Sigil Log.md`](../Development/2026-09-09%20Task%20Circle%20IPC%20and%20Sigil%20Log.md) — implementation, review, and acceptance evidence for ADR 0014
- [`docs/adr/0015-prove-bounded-preemption-and-user-fault-containment.md`](../../docs/adr/0015-prove-bounded-preemption-and-user-fault-containment.md) — accepted fixed preemption, saved-context, and exact user-fault proof
- [`notebook/Development/2026-09-09 Bounded Scheduling and Fault Containment Log.md`](../Development/2026-09-09%20Bounded%20Scheduling%20and%20Fault%20Containment%20Log.md) — implementation, review, emulator evidence, and claim boundary for ADR 0015
- [`docs/threat-model.md`](../../docs/threat-model.md) — current security gaps and required invariants
