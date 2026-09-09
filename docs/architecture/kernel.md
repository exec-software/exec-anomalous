# Kernel foundation architecture

## Status

This document separates mechanisms observed in the current x86-64 kernel from
the intended circle and vessel architecture. The diagnostic fault spine and
the fixed, feature-only experiment accepted by ADR 0011 are implemented, as is
the bounded bootstrap memory ownership slice accepted by ADR 0012. General user
address spaces, external interrupts, scheduling, IPC, sigils, and supervision
remain designs.

## Diagnostic fault spine

The kernel takes ownership of descriptor state immediately after COM1 is
initialized and before it follows addresses carried by `boot_omen`:

1. construct and load a kernel GDT with 64-bit code, data, and TSS descriptors;
2. load the task register from the kernel-owned TSS;
3. populate interrupt-stack-table entries backed by fixed 16 KiB stacks for
   double faults and non-maskable interrupts;
4. install interrupt gates for all 32 architectural CPU exception vectors; and
5. emit `kernel.fault_path.ready` with the installed-vector and stack state.

The TSS also carries a separate fixed 16 KiB ring-transition stack. Normal
images do not enter ring 3. The `circle_test` image uses and clears this stack
for its bounded transition proof; its presence is not evidence of a general
circle or vessel.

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
kernel stack. The normal dispatcher is fatal: it never attempts to resume the
interrupted context. A nested entry emits a minimal fatal event and halts. The
accepted `circle_test` experiment adds only a feature-local, exact-match escape
from two known user faults; it must not become implicit production recovery.
General recovery belongs later with task, circle, and supervisor lifecycle
semantics.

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

## Fixed circle experiment

[ADR 0011](../adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md)
specifies the implemented bounded x86-64 proof. A `circle_test` image builds a
separate page-table root, retains supervisor-only kernel identity mappings, and
maps one fixed ring-3 window with RX code, RW+NX scratch and stack pages, and
absent guards. It enables and reads back NX and supervisor write protection
before user entry.

The proof uses three clean generations:

1. enter ring 3, report through one numeric test-only gate, and prove that a
   present supervisor canary read fails with the exact user-read protection
   fault;
2. rebuild from cleared storage, enter ring 3 again, and prove that instruction
   fetch from the present NX stack fails with the exact fetch fault; and
3. rebuild once more, observe clean scratch, make a terminal report, and tear
   the generation down.

Containment is valid only when the lifecycle phase, faulting instruction,
address, selectors, stack bounds, processor error code, and scratch marker all
match. After each generation, the original CR3 must be restored before its
private page tables and code, data, stack, and privilege-stack residue are
cleared with volatile writes and verified as zero.

Host checks, strict `make circle-smoke` validation, normal-image exclusion,
regression boots, and a complete VirtualBox trace passed on 2026-09-09.
VirtualBox saves the page-fault resume flag while QEMU does not, so the exact
matcher permits only that single architectural difference. Its fixed
addresses, vector, reports, mappings, and recovery trampoline remain removable
test machinery, not ABI.

## Bounded bootstrap memory ownership

The normal bootstrap processor copies Threshold's complete version-2 memory
map and normalizes it into a fixed two-bit ledger covering 4 KiB frames below
four GiB. Usable records align inward; blockers and reservations align outward;
enabled non-usable overlap always wins. The manager reserves everything below
one MiB, the linker-defined kernel memory extent, and the validated framebuffer
aperture. It refuses publication unless every linked kernel frame is covered by
exact enabled volatile type-1 memory and the framebuffer is disjoint from low
and kernel memory.

An opaque `frame_lease` carries a nonwrapping allocator-instance identity,
fixed record slot, nonwrapping generation, extent, and data-or-page-table
purpose. Allocation is deterministic lowest-fit with power-of-two frame
alignment. Foreign, bound, stale, altered, duplicate, and inactive leases
cannot release frames. Allocation and release both volatile-clear and verify
their complete extent; a failed release remains owned rather than exposing
residue as free memory. Those operations and the raw clearing primitive require
an explicit unsafe authority contract over the complete physical extent.

Shared x86-64 paging code enables and reads back `EFER.NXE` and `CR0.WP` during
normal boot. The feature-only address-space owner borrows the existing
supervisor low branch and owns a four-frame high mapping branch. It rejects
writable-plus-executable leaves, requires exact table walks before activation
and teardown, tolerates only processor-maintained accessed/dirty changes, and
will not withdraw or destroy the active root. Mapping consumes the noncopyable
data lease; only successful unmapping returns it, preventing a caller from
releasing a frame while the page tables still name it.

`make memory-smoke` boots one feature image at 96 MiB and 320 MiB. At each size
it allocates distinct data and table leases, maps one fixed virtual address to
different supervisor RW+NX frames in two roots, switches A-to-B-to-A, restores
the original CR3, destroys both roots, and reacquires the same data frames as
verified zero. The trace also explicitly records rejection of virtual overlap,
duplicate physical binding, and active-root destruction. A strict event parser
requires complete ordered boot prerequisites, the exact eight-record ownership
evidence set (`kernel.memory.ready` plus seven feature-test records), no error
or fatal record, and full free-count restoration;
normal-image inspection rejects the test namespace, symbols, and markers.

QEMU reported 24,162 free frames at 96 MiB and 81,506 at 320 MiB, an exact
57,344-frame increase. The dedicated 512 MiB VirtualBox VM completed the same
lifecycle with 130,675 free frames and no error or fatal record. The normal
image was restored with 130,686 free frames and remains running after
`boot.ready` and `bootstrap_shell.ready`. ADR 0012 is accepted on this evidence.

This manager is BSP-only, fixed-capacity, single-publication, and kernel-private.
It is not a heap, stable allocator ABI, general mapper, user address-space
service, or circle. Threshold's original supervisor identity map still aliases
all physical memory below four GiB writable and executable, so the proof
establishes bookkeeping and lifecycle correctness rather than isolation from
compromised ring 0. Firmware remains trusted to describe physical memory
truthfully after structural validation.

## Deliberate limits

The kernel foundation, including both feature proofs, does not:

- add a heap or general allocator/mapping API;
- replace Threshold's transition GDT or cover faults before Rust kernel entry;
- install external interrupt vectors or enable maskable interrupts;
- unmask NMI;
- provide guard pages for the fixed exception stacks;
- symbolize faults in the kernel;
- provide general exception recovery; or
- create general unprivileged execution, circle, or vessel facilities.

The fixed experiment is not a task model, scheduler, syscall surface, IPC
transport, loader, supervisor, or vessel. It establishes narrow
hardware-boundary evidence only; a later ADR must still define general circles
and their ownership and lifecycle semantics.
