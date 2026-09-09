---
title: "Anomalous — Current State"
date: 2026-09-08
tags: [status, milestone, boot, kernel, shell]
status: active
domain: foundations
---

# Anomalous — Current State

## Verified today

The repository is at the milestone-0 seed. These are observed capabilities,
not roadmap claims:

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

The seed commit is `ad53279`; the bootstrap-shell checkpoint is `9025a4e`; and
the diagnostic-fault checkpoint is `03b852a`. Generated images, logs,
screenshots, and debug artifacts remain under the ignored `build/` directory.

## Not implemented

The kernel does not yet have an allocator, external interrupt handling,
interrupt-driven input, timer, scheduler, user address spaces, process
isolation, IPC, filesystem, package manager, or secure user shell. All Rust code
currently executes with kernel privilege. Exceptions are fatal rather than
recoverable, NMI remains masked, and the fixed exception stacks have no guard
pages. The polling keyboard path and bootstrap interpreter are bring-up aids,
not a full input stack or Canticle implementation. The boot image is
integrity-checked but not cryptographically verified.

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
2. introduce physical and virtual memory ownership;
3. add interrupts, time, and an input transport;
4. define task, circle, IPC, and sigil primitives;
5. expose semantic rites through one versioned invocation path;
6. place a shell projection and machine client over that same path.

The implemented harness shortens feedback loops, accepts only bounded printable
ASCII, exposes no implied security boundary, and does not implement or freeze
the proposed Canticle syntax or ABI.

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
- [`docs/architecture/kernel.md`](../../docs/architecture/kernel.md) — implemented diagnostic fault path
- [`docs/threat-model.md`](../../docs/threat-model.md) — current security gaps and required invariants
