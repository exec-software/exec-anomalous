# Kernel foundation architecture

## Status

This document separates mechanisms observed in the current x86-64 kernel from
the intended circle and vessel architecture. The diagnostic fault spine is
implemented. Memory ownership, external interrupts, scheduling, user address
spaces, IPC, sigils, and supervision remain designs.

## Diagnostic fault spine

The kernel takes ownership of descriptor state immediately after COM1 is
initialized and before it follows addresses carried by `boot_omen`:

1. construct and load a kernel GDT with 64-bit code, data, and TSS descriptors;
2. load the task register from the kernel-owned TSS;
3. populate interrupt-stack-table entries backed by fixed 16 KiB stacks for
   double faults and non-maskable interrupts;
4. install interrupt gates for all 32 architectural CPU exception vectors; and
5. emit `kernel.fault_path.ready` with the installed-vector and stack state.

The TSS also carries a separate fixed 16 KiB ring-transition stack. It is
reserved scaffolding: no ring-3 transition exists yet, and its presence is not
evidence of a circle or vessel.

NMI remains masked after the IDT is installed. Its gate and dedicated stack are
prepared, but unmasking waits for deterministic NMI injection, nested-fault
behavior, and VirtualBox evidence. Maskable external interrupts also remain
disabled until controller ownership and acknowledgement exist.

## Exception-entry contract

Narrow assembly stubs normalize CPU frames by placing a vector and error code
at fixed offsets. Stubs for exceptions that already receive a processor error
code do not synthesize a second one. The common entry clears the direction flag,
saves every general-purpose register, aligns the stack for the System V ABI,
and calls one non-returning Rust dispatcher.

Double fault uses IST 1 and NMI uses IST 2. Other exceptions use the current
kernel stack. The current dispatcher is fatal: it never attempts to resume the
interrupted context. A nested entry emits a minimal fatal event and halts.
Recovery belongs later with task, circle, and supervisor lifecycle semantics.

The structured `kernel.exception` record contains:

- vector and a static exception name;
- processor error code;
- instruction, interrupted stack, code-segment, and flags state;
- kernel or user origin derived from the saved selector;
- disposition; and
- for page faults, CR2 plus decoded access-cause bits.

Addresses make early bring-up failures attributable with `build/kernel.debug`.
They are security-sensitive diagnostic data once address randomization, secret
workloads, persistence, or remote telemetry exist; later oracle policy must
govern their disclosure and retention.

## Deterministic evidence

The `fault_test` feature implies the existing QEMU smoke-test transport and is
absent from normal images. It arms one exact tuple—invalid-opcode vector,
instruction address, and kernel code selector—then executes a dedicated `ud2`.
Only a frame matching that tuple can emit `kernel.fault_test.passed` and request
the test-only QEMU success exit. Any other exception takes the fatal path.

`make fault-smoke` requires all of these observations within the bounded QEMU
deadline:

- the ordinary `boot.ready` event;
- `kernel.fault_path.ready`;
- an attributed `kernel.exception` for vector 6; and
- the exact `kernel.fault_test.passed` event.

The regular boot and shell smoke tests run separately, proving that test-only
fault injection did not enter the normal image.

## Deliberate limits

This slice does not:

- add an allocator or validate ownership of physical pages;
- replace Threshold's transition GDT or cover faults before Rust kernel entry;
- install external interrupt vectors or enable maskable interrupts;
- unmask NMI;
- provide guard pages for the fixed exception stacks;
- symbolize faults in the kernel;
- recover from an exception; or
- create an unprivileged execution or security boundary.

The next kernel slice can use this diagnostic base to construct a fixed,
test-only ring-3 protection-domain probe. That work must define the first circle
boundary in an ADR before it becomes architecture.
