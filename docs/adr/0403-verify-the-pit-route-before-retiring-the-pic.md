# 0403 Verify the PIT route before retiring the PIC

## Problem

The first implementation in ADR 0392 used the value of IOREGSEL as the
controller identity. A selector of zero appeared to match a global interrupt
base of zero. The probe missed the hardware version and pin count. It also
interpreted conforming ISA trigger flags as level, tried to enable the local
controller through the I/O controller page, and masked the PIC while every
replacement remained masked. A compiled profile could therefore lose its
clock. The old host fixture reproduced that register model.

## Decision

Require a single intact MADT with supported ISA overrides, fixed controller
pages, the bootstrap CPU and an enabled xAPIC base. Map supervisor UC pages
after checking PAT. Read ID and version through the indirect data window and
restore the selector even after refusal. The global interrupt base belongs
to firmware. Subtract it from the GSI and check the pin against IOAPICVER.
Check both two-bit MPS INTI fields independently. Reject reserved encodings,
missing pins, truncated tables, aliases and duplicate overrides. Never
substitute a vector of zero for an invalid route.

Discovery has no delivery side effect. In a distinct QEMU TCG image use a
bounded firmware selector shared with the DMA and timer tests. Only the exact
`opt/anomalous/apic` value `q35-timer-v1` authorizes the temporary transfer.
This identifies the disposable fixture and is not a device grant.

1. Reserve the spurious gate during IDT initialization. Preserve the PIC masks on the sole BSP with IF clear. Check the
   hardware masks against the published state. Mask delivery, then stage
   only an inert, masked pin 2. Program its destination before the low word.
2. Enable the local controller on its own
   page, and unmask only the timer route. Its diagnostic vector 37 is
   separate from the PIC timer vector. A masked IRQ5 cannot prove delivery.
3. Require eight actual ISR bit observations, LAPIC EOI writes and cleared
   ISR readbacks. Each valid interrupt advances the ordinary monotonic clock.
   Spin with an iteration limit so a missing interrupt does not hang a halt.
4. Re-mask the pin, retire both halves, drain any outstanding edge, restore
   the local controller, selector, mappings and PIC masks. Require three
   further completions through the ordinary timer handler before success.
   A latched PIC edge can contribute to the count, so this proves delivery
   without asserting elapsed time. A failed route restoration is terminal with IF clear. A normal refusal
   retains PIC service. No keyboard interrupt is transferred in this test.

## Tradeoffs

The spare vector and bounded poll counts suit the diagnostic only. The
spurious return gate remains installed in that image. This establishes
interrupt delivery and return for the emulated PIT. The default image
continues to use the PIC. Persistent routing needs IRQ ownership in input
containment, scheduler masking, shutdown and every other masking client.
No secondary CPU, x2APIC or MSI-X vector is enabled here. The existing Rust
image runner checks the protocol because it already owns QEMU lifetime,
boot status and normal-image exclusion.

## Verification

Run `cargo test -p kernel --lib --features apic_routing`,
`make apic-routing-smoke`, `make interrupt-smoke` and
`make platform-probe-smoke`. Require version 32 with 24 pins, active-high
edge plans for both ISA sources, the exact delivery record, and independent
refusals for missing PAT and absent opt-in. On ordinary discovery images a
delivery record is an error. Host fixtures use disjoint local and indirect
register files and test failure after partial programming.

See [ACPI 6.5, interrupt source overrides](https://uefi.org/specs/ACPI/6.5/05_ACPI_Software_Programming_Model.html#interrupt-source-override-structure),
[QEMU 8.2.2 I/O APIC register handling](https://github.com/qemu/qemu/blob/v8.2.2/hw/intc/ioapic.c)
and [x86 local APIC registers](https://github.com/torvalds/linux/blob/master/arch/x86/include/asm/apicdef.h).
