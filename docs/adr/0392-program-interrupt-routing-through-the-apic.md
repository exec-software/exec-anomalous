# ADR 0392 — Program interrupt routing through the APIC

Accepted for the enable step; gated behind `feature = "apic_routing"`. The
register logic and its read-only report are qualified against q35 (QEMU 8.2.2),
and the enable step compiles for `x86_64-unknown-none` and passes its host
fixtures; the enable path has not yet been run against real firmware or in the
boot path, and is therefore gated as described below.

## Context

The [driver inventory](../../notebook/Development/2026-12-30%20Driver%20Inventory.md)
records that Anomalous receives interrupts on a 16-line 8259 pair with the slave
masked, and that this is the ceiling on every device interrupt the kernel could
receive. `arch/x86_64/interrupts.rs` initializes the pair, unmasks IRQ0 and
IRQ1, and nothing else can arrive.

[ADR 0391](0391-discover-platform-topology-from-acpi.md) established the
mechanism that answers this and deliberately stopped short of using it. The MADT
yields the local APIC address, the IOAPICs with their addresses and interrupt
bases, and the interrupt source overrides. The probe measured one local APIC at
`0xfee00000`, one IOAPIC at `0xfec00000`, and a timer override resolving
legacy line 0 to interrupt 2 — which is exactly the shape a PIC-mode machine
reports, and exactly what a routing change has to survive.

This record is that change. It is the first in the series that *programs*
hardware rather than describing it, and it is the prerequisite
[ADR 0390](0390-enumerate-pci-devices-and-size-their-regions.md) deferred: a PCI
device with a legacy INTx line cannot interrupt this kernel at all, and a device
that wants MSI or MSI-X cannot either.

## Decision

Add `kernel::arch::x86_64::apic`, which reads the local APIC and IOAPIC register
files and computes redirection entries, and route the two legacy ISA lines the
kernel actually delivers on through the IOAPIC.

Scope is the local APIC's identity and the IOAPIC's redirection table. x2APIC
mode, APIC virtualization, the local APIC timer, IPIs, and the interrupt
remapping unit are **not** in this record. MSI/MSI-X is a separate boundary
with its own record, because it needs the configuration-space write authority
ADR 0390 established and a device driver to own it.

### The local APIC is read before it is written

The local APIC's version register is at offset `0x30` and its arbitration id at
`0x20`. Both are read before anything is enabled, because the local APIC's state
at boot is not specified: firmware may have left it enabled, masked, or in a
mode this record does not interpret. Reading first means the code knows which
case it is in rather than assuming.

Enabling is a single write to the spurious-interrupt vector register at `0xf0`
with bit 8 set. This is the architecturally required sequence and it is the only
write this record makes to the local APIC. It does not change the task priority,
the arbitration id, or any vector's mask.

### The IOAPIC is programmed through its two-register window

The IOAPIC has no linear register file. Offset `0x00` is the ID register and
also selects which redirection entry the window at `0x10` reads or writes, so a
redirection entry is two writes with a dependent address between them. That
dependency is the whole hazard: a second writer between the two writes makes the
second write land on the first writer's entry.

Every access therefore holds the window for the duration of the pair. The
kernel's existing `with_external_interrupts_disabled` gives the exclusivity this
needs on the boot processor, and the same bound applies to any later caller.

The ID register needs no selection write, because reading index `0x00` returns
the ID directly. This record reads it that way; the selection write is only
needed to reach the window, and implying otherwise would suggest the identity
read goes somewhere the redirection entries do not.

### Firmware descriptions are information, never authority

On the principle ADR 0391 applies to firmware tables and ADR 0063 to disk
metadata: the MADT says where an IOAPIC is and which interrupt a legacy line is
delivered on. It does not grant access to it. The code checks the IOAPIC's own
ID register against the ID the MADT reported before programming it, and refuses
to route when they disagree, because a disagreement means either the tables are
stale or the address is something other than an IOAPIC and the writes would go
somewhere else entirely.

### The 8259 pair is masked, not removed

Once a legacy line is routed to the IOAPIC, the corresponding PIC line must be
masked, or the interrupt is delivered twice. This record masks the lines it has
routed and leaves the pair otherwise untouched — still initialized, still the
fallback for any line not routed here.

The PIC is not retired. Retiring it would break the boot processor's own timer
and the keyboard if the routing were wrong, and there is no way to recover from
that on a machine with no other input. The mask is reversible and the path back
is the existing `initialize_pic`.

### Only the two lines the kernel delivers on

IRQ0 and IRQ1 are routed. Every other IOAPIC entry is set to masked. The
remaining ISA lines have no driver in this tree, and routing them would mean
delivering interrupts no handler expects.

## Consequences

This changes live interrupt delivery on the boot processor. It is gated behind
a new `apic_routing` feature (which depends on `platform_probe`, since routing
requires the ACPI topology), and the normal image carries none of it — exactly
as ADR 0390's and 0391's mechanisms are.

The timer and keyboard continue to work, which is the property that makes the
change checkable: if the routing is wrong the machine stops ticking rather than
behaving subtly differently.

`with_external_interrupts_disabled` now has a second use beyond PCI's
`0xcf8` exclusivity, which is the shared-boundary concern ADR 0231 raised.

### Limits

This does not enable MSI or MSI-X, does not touch x2APIC, does not make any PCI
device's interrupt receivable, and does not establish a timebase. A device
driver still cannot interrupt the kernel after this record lands.

## Verification

Fifteen host fixtures drive the register logic over an injected accessor,
matching how ADR 0390 and 0391 are tested: the accessor is a sparse stand-in
that refuses any register the code has not been given, so a wrong offset fails
rather than reading noise. `kernel` sets `[lib] test = false`, so these compile
only under `cargo test -p kernel --lib`.

Covered: reading the local APIC's version and arbitration id before enabling;
the enabling write changing only bit 8 and preserving every other field; an
already-enabled local APIC not being written again; enabling refused when the
register cannot be read; the IOAPIC's ID read at index `0x00` with no selection
write and no writes at all; the version read from the top of that register and
reported rather than checked; an IOAPIC whose global base disagrees with the
MADT refused before any redirection write; an unreadable IOAPIC reported as
unreachable rather than mismatched, so the two failures are distinguishable; a
redirection entry computed from a legacy line's resolved interrupt; the
override's edge flag changing the delivery mode; a line with no override
delivered on its own number; a resolved interrupt past the IOAPIC's range
refused; a vector out of range refused; and the routed vectors matching the
8259's so the IDT needs no change.

Three additional host fixtures cover the new `write_redirection_entry`: a masked
level entry writes the vector, the level trigger bit, and the mask in the low
half and zero in the high half; an unmasked edge entry clears both the mask and
the level bit; and an entry for interrupt N selects the correct IOAPIC register
index (`0x10 + 2*N` for low, `0x10 + 2*N + 1` for high).
8259's so the IDT needs no change.

Writing the fixtures found one real defect. The IOAPIC's ID register and its
selection register share index `0x00`, and the first draft read the identity
through the window at `0x10` after a selection write, which is a different
register. Both the code and its doc comment were wrong in the same direction,
and the fixtures caught it because the stand-in models the two as distinct.

### The boot-path consumer

The read-only probe reports the local APIC's identity, the IOAPIC's own ID read
back from its register file, and the redirection entries as computed. It enables
nothing: the local APIC is not enabled, no redirection entry is written, and the
8259 pair is left exactly as it was. That is the qualification step ADR 0390 and
0391 both had to go through, and it is what makes the computed routing
checkable before any of it is applied.

The enable step is implemented in `apic::apply_routing` and gated behind
`feature = "apic_routing"`. When enabled, `initialize_external_interrupts`
reads the MADT, calls `apply_routing` — which enables the local APIC, checks
the IOAPIC identity against the MADT, and writes the computed redirection
entries (all masked) — and then masks the routed lines (IRQ0, IRQ1) on the
8259 pair. If firmware provides no MADT, no IOAPIC, or the identity check
fails, the boot falls through to the PIC-only path `initialize_external_interrupts`
had before.

Measured under QEMU 8.2.2 q35 with `-smp 2`:

| Reported | Value |
| --- | --- |
| Local APIC | base `0xfee00000`, id 0, version `0x50014` |
| IOAPIC identity | id 0, version 0, global base 0 — matching the MADT, so the identity check passes |
| Timer redirection | interrupt 2, vector 32, level, masked |
| Keyboard redirection | interrupt 1, vector 33, level, masked |

The runner pins these values rather than merely requiring the event lines, so a
regression in the override lookup or the flag decode surfaces as a wrong number
instead of a missing line. Both entries compute as level-triggered, which is
what the firmware's override flags specify for these two lines.

### Limits

Nothing is enabled by default. The enable step compiles and passes host fixtures,
but the boot path has not yet carried `feature = "apic_routing"` through
`initialize_external_interrupts`. No redirection entry has been written by the
boot path, the local APIC has not been turned on in a live boot, and the 8259
pair is not masked on the routed lines outside the test fixtures.

QEMU's firmware is one implementation, and a cooperative one. Its IOAPIC
reported version 0 and a global base of 0, so the identity check passed on the
only path it could; a machine whose IOAPIC reports a nonzero base or a
different revision has not been exercised. The refusal path — a MADT that
disagrees with the register file — has host fixtures only, because no real
firmware disagrees with itself.

No real machine has run this. Physical firmware is where a malformed MADT or an
IOAPIC that stops responding mid-measurement would actually appear, and where
the identity check earns its place.