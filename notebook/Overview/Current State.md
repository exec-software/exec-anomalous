---
title: "Anomalous — Current State"
date: 2026-09-09
tags: [status, milestone, boot, kernel, shell, circle, ring3]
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
- Normal images continue into a bounded bootstrap command loop with polling PS/2
  input, a fixed-capacity editor, framebuffer or VGA-text output, and five
  read-only commands.
- Host tests cover PS/2 decoding, editing, and command classification. The QEMU
  shell smoke test injects real keyboard events, verifies successful and unknown
  dispatch, and proves its privacy marker is absent from serial telemetry.
- The refreshed VirtualBox image accepted all five built-ins, an edited command,
  private `echo` content, and unknown input; it remained running at the next
  prompt while COM1 exposed only static command kinds and structured results.
- The diagnostic-fault refresh of that VM emitted `kernel.fault_path.ready`,
  accepted an injected `version` command, emitted the next prompt, and remained
  running.
- The feature-only first-circle image completes three ring-3 generations under
  both QEMU and VirtualBox: exact supervisor-read error `0x5`, exact NX-stack
  fetch error `0x15`, verified teardown after each generation, and a clean
  terminal generation.
- The strict QEMU validator derives exact fault addresses from the built ELF,
  checks the complete structured lifecycle, and proves the prototype is absent
  from the normal image. The dedicated VirtualBox VM has been restored to the
  normal bootstrap shell and remains running at its prompt.

The seed commit is `ad53279`; the bootstrap-shell checkpoint is `9025a4e`;
the diagnostic-fault checkpoint is `03b852a`; ADR 0011 was proposed at
`603381e`; the first-circle implementation checkpoint is `1d11e3b`; and its
accepted hardening checkpoint is `37fb0b7`.
Generated images, logs, screenshots, and debug artifacts remain under the
ignored `build/` directory.

After a power interruption on 2026-09-09, `git fsck` was clean, local and
remote `main` still matched `37fb0b7`, and the dedicated VirtualBox VM returned
to its normal bootstrap-shell image. This is recovery evidence, not evidence
for the proposed memory ownership slice.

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

## Not implemented

The kernel does not yet have an allocator, external interrupt handling,
interrupt-driven input, timer, scheduler, general user address spaces, process
isolation, IPC, filesystem, package manager, or secure user shell. Outside the
fixed test feature, Rust code executes with kernel privilege and exceptions are
fatal rather than recoverable. NMI remains masked, and the fixed exception
stacks have no guard pages. The polling keyboard path and bootstrap interpreter
are bring-up aids, not a full input stack or Canticle implementation. The boot
image is integrity-checked but not cryptographically verified.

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
3. introduce general physical and virtual memory ownership;
4. add interrupts, time, and an input transport;
5. define task, circle, IPC, and sigil primitives;
6. expose semantic rites through one versioned invocation path;
7. place a shell projection and machine client over that same path.

The implemented harness shortens feedback loops, accepts only bounded printable
ASCII, exposes no implied security boundary, and does not implement or freeze
the proposed Canticle syntax or ABI.

ADR 0012 now proposes the first bounded portion of step 3: reject incomplete
firmware maps, normalize and reserve physical extents, grant generation-checked
frame leases, and prove two owned non-W+X mappings at one virtual address can be
withdrawn and cleared before reuse. It remains proposed and unimplemented until
its host, QEMU, regression, exclusion, and VirtualBox evidence is recorded.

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
- [`docs/architecture/kernel.md`](../../docs/architecture/kernel.md) — implemented fault and fixed isolation paths
- [`docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md`](../../docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md) — accepted fixed isolation proof
- [`notebook/Development/2026-09-09 First Circle Log.md`](../Development/2026-09-09%20First%20Circle%20Log.md) — implementation and evidence trail
- [`docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md`](../../docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md) — proposed bounded frame and mapping ownership proof
- [`notebook/Development/2026-09-09 Memory Ownership Log.md`](../Development/2026-09-09%20Memory%20Ownership%20Log.md) — recovery note and pending evidence plan
- [`docs/threat-model.md`](../../docs/threat-model.md) — current security gaps and required invariants
