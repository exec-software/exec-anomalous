---
title: "Interrupt, Time, and Input Log — 2026-09-09"
date: 2026-09-09
tags: [development, kernel, interrupts, time, input, privacy, ai]
status: proposed
domain: foundations
---

# Interrupt, Time, and Input Log — 2026-09-09

## Objective

**Proposed:** establish the smallest replaceable mechanism that can receive
external timer and keyboard work, return safely from an IRQ, preserve ordering
and visible loss, and keep private physical input separate from human or AI
semantic authority.

[ADR 0013](../../docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md)
is the proposal checkpoint. No external interrupt, clock, or interrupt-driven
input implementation is claimed by this note.

## Design boundary

The proposed proof is x86-64, BSP-only, fixed-capacity, and allocation-free in
IRQ context. A replaceable `legacy_pc` backend would own only the dual 8259 PIC,
PIT channel 0, and 8042 keyboard hardware needed by the current QEMU and
VirtualBox profile. This temporary selection is necessary because `boot_omen`
does not yet provide ACPI/MADT topology; it is not a permanent platform model.

The boundary would require:

- dedicated returning IRQ assembly and dispatch, separate from fatal exception
  entry and feature-test gates;
- all lines masked until gates, per-source storage, handlers,
  acknowledgement, and fatal fallback are complete;
- only timer and keyboard IRQs armed in this slice, with NMI still masked;
- fixed typed storage for record-producing sources, carrying nonwrapping source
  generation and sequence plus an attributable monotonic timebase generation
  and tick;
- explicit loss ranges that cannot be hidden behind queue overwrite;
- typed physical press/release transitions below a separate provisional layout
  adapter; and
- a fatal `cli` plus privacy-safe diagnostics and `hlt` loop for an impossible
  interrupt state.

The PIT would privately advance ordering, not civil or wall-clock time, and
would not broadcast every periodic tick as a global event. A timebase change
would advance a nonwrapping generation, making `(timebase_generation, tick)` the
monotonic comparison key. Reaching any generation, sequence, tick, or checked
loss-count limit would exhaust the source rather than reuse an identity.

## Human and AI authority separation

A physical key transition says what the device reported. It does not authenticate
a person, authorize an operation, or carry semantic intent. Scan bytes,
physical-key records, derived text, and shell content remain private and must
not enter COM1 telemetry.

The bootstrap shell may temporarily consume the physical stream through a
separate US ASCII mapping adapter so existing interactive development can
continue. That adapter would remain a bring-up aid, not a stable input ABI or
Canticle decision.

Future AI control belongs over authenticated IPC and versioned invocations. An
AI client must never fake the keyboard or have its actions attributed as
physical input. Human UI, shell, accessibility, remote-input, and machine
clients can later share semantic operations and policy while retaining distinct
typed origins and audit provenance. COM1 remains diagnostic output, never a
command or authorization channel.

## Evidence plan

| Boundary | Proposed evidence |
| --- | --- |
| Entry and return | Host frame-layout checks plus QEMU/VirtualBox continuation after real timer and keyboard IRQs |
| Controller ownership | Mock-port tests for PIC masks, spurious handling, EOI order, PIT bounds, and 8042 state transitions |
| Ordering | Exact per-source generations and sequences with monotonic timebase pairs |
| Loss | Feature-only queue pressure with an exact loss record delivered before later source events |
| Input meaning | Tests prove physical make/break decoding is independent of layout and text mapping |
| Privacy | Strict COM1 parser rejects scan bytes, physical keys, derived text, and injected private markers |
| AI separation | Normal image exposes no serial-input or synthetic-key control path; design review traces future AI entry only to authenticated IPC/invocations |
| Isolation | Image inspection rejects all feature hooks, forced-loss settings, terminal markers, and test control in a normal build |
| Regression | Existing check, boot, fault, circle, memory, and shell gates remain green |

The bounded QEMU transcript should prove readiness prerequisites, real periodic
progress, exact injected press and release transitions, return from both source
handlers, deliberate loss and resynchronization state, final masking, and
test-only success. The dedicated VirtualBox VM should reproduce timer progress,
physical transitions, returning execution, and privacy-safe diagnostics before
the normal shell image is restored.

## Explicit non-goals

This proposal does not include:

- ACPI/MADT, APIC/x2APIC, MSI, multiprocessor routing, or NMI enablement;
- HPET/TSC calibration, wall-clock time, deadlines, or general timers;
- threads, task scheduling, preemption policy, or blocking waits;
- a stable kernel ABI, syscall surface, IPC transport, or user-space driver;
- full layouts, Unicode, composition, shortcuts, mouse, touch, accessibility,
  remote input, or secure attention;
- person authentication from a keyboard event;
- AI control, exec-hag, Canticle, shell authority, or permission policy;
- serial input or any hidden debug control surface; or
- production hardware breadth, performance, or recovery claims.

## Open implementation questions

- Select a PIT frequency that is measurable in both emulators without making
  interrupt pressure or timing-based tests brittle.
- Size each fixed queue from an explicit memory budget and force overflow only
  through feature-local configuration.
- Decide whether the normal bootstrap shell drains on each idle iteration or
  uses `hlt` with an interrupt-safe wakeup protocol before a scheduler exists.
- Specify controller reset and source-generation transitions tightly enough
  that stale 8042 prefix or pressed-key state cannot cross recovery.
