# ADR 0391 — Discover platform topology from ACPI

Accepted on 2026-12-30 for QEMU q35. Real firmware beyond QEMU is
unqualified; see the limits at the end.

## Context

The [driver inventory](../../notebook/Development/2026-12-30%20Driver%20Inventory.md)
records that Anomalous knows nothing about the machine it boots on beyond what
Threshold's memory map and VBE mode report. There is no ACPI, no local APIC,
no IOAPIC and no memory-mapped PCI configuration access.

Two of those blocks are immediate. [ADR 0390](0390-enumerate-pci-devices-and-size-their-regions.md)
reaches configuration space through the `0xcf8` selector, which
[ADR 0231](0231-separate-display-discovery-from-composition.md) already flagged
as requiring exclusive access and as needing revisiting before a second user or
a second processor; ADR 0390 added that second user and deferred the fix. And a
PCI interrupt cannot be received at all on the 8259 pair with the slave masked,
which is the kernel's current state.

Both are answered by tables the firmware has already built. MCFG gives the
memory-mapped configuration base, which removes the shared selector entirely.
MADT gives the local APIC base, the IOAPICs and the interrupt source overrides
that interrupt routing needs.

## Decision

Add `kernel::arch::x86_64::acpi`, a bounded reader that finds the root system
description pointer, walks the root table, and summarizes MADT and MCFG.

Scope is those two tables. FADT, SSDT, HPET, SRAT and the AML interpreter are
not in this record. An HPET timebase is ADR 0393 and reads its own table there.

### Firmware tables are untrusted input

This is the governing constraint, and the reason the implementation looks the
way it does. Every length, count, offset and address here is supplied by
firmware. The parser therefore checks each one against both the readable
window and its own enclosing structure before using it, and fails closed.

Concretely: a table shorter than its own 36-byte header, or longer than 64 KiB,
is refused before any byte of its body is read. A checksum is verified over the
declared length before a single field is trusted. A variable-length entry must
declare a length of at least two — so a zero length cannot stall the walk — and
that length must not reach past the end of the table the checksum covered. A
root table whose body is not a whole number of entry-width addresses is
refused rather than rounded, and its signature must be the root the anchor
claims — `XSDT` for 64-bit entries, `RSDT` for 32-bit — because otherwise a
mismatched anchor points the walk at any checksummed table at all and its body
is read as a list of addresses. An MCFG bus range that ends before it starts
is refused rather than subtracted.

### The readable window

Threshold's bootstrap page tables identity-map every address strictly below
4 GiB, as `boot/threshold/x86_64/stage_2.S` records, and the kernel already
reaches physical memory that way — the VGA text cell array and the inherited
framebuffer are both plain raw pointers. Discovery runs on those tables, on the
boot processor, before another mapping is installed.

**No new physical-memory window is therefore needed**, which contradicts the
expectation written down when this record was reserved. The window is 4 GiB,
the accessor refuses anything outside it, and the parser checks the same bound
independently before asking, so neither side depends on the other being right.
An address that would wrap is refused. A table above the window is reported as
unreachable, not read; a revision-two anchor whose XSDT lies there falls back
to the 32-bit root rather than failing the boot.

Reads are one byte at a time through a volatile read, so nothing is reordered
or widened across a region the firmware may have mapped to a device.

### Anchor discovery

Under the legacy BIOS path, search the EBDA — whose segment the BIOS data area
holds at physical `0x40e` — for one kilobyte, then `0xe0000` through `0xfffff`,
both on a 16-byte stride, for `"RSD PTR "`. An EBDA segment pointing below the
BIOS data area is firmware nonsense and is ignored, without abandoning the
upper window.

A candidate whose signature matches but whose checksum does not is reported as
a checksum failure rather than skipped, so a corrupted anchor is visible
instead of being silently passed over in favour of a stale one.

Threshold passes no RSDP pointer today. Having it do so would be cleaner than
searching, and is deliberately left out of this record: it changes the boot
protocol, and the search has to exist anyway for a machine whose loader
supplies nothing.

### What is reported

MADT yields the local APIC address, with a type-5 address override applied over
the 32-bit field when present; the count of processor-local APICs the firmware
marks enabled, counting both the xAPIC and x2APIC entry types; the IOAPICs with
their addresses and interrupt bases; the interrupt source overrides, with a
lookup that resolves a legacy ISA line to the interrupt it is delivered on; and
whether an 8259 pair is present and must be masked.

MCFG yields each configuration allocation's base, segment and bus range.

Both report whether a bound was hit, so a clipped list is never mistaken for a
complete one. An entry type this record does not interpret is skipped by its
declared length, which is what makes the length checks load-bearing rather
than decorative.

## Consequences

This programs nothing. It does not enable the local APIC, write an IOAPIC
redirection entry, mask the PIC, switch PCI configuration access to MCFG, or
change interrupt delivery in any way. The kernel still routes IRQ0 and IRQ1
through the 8259 pair exactly as before.

It has no boot-path consumer. Like ADR 0390 it is a mechanism established ahead
of the work that uses it, and like ADR 0390 it is unqualified against real
firmware until something drives it. The two records are now the same shape: a
reader, host fixtures, and no claim about a live machine.

ADR 0392 consumes the MADT summary to route interrupts. ADR 0390's `0xcf8`
dependency is resolved by consuming the MCFG summary, which is a change to that
record's mechanism rather than to this one.

Firmware descriptions are information, never authority, on the same principle
ADR 0063 applies to disk metadata and ADR 0390 to device descriptions. A
processor count from the MADT does not admit a processor; an IOAPIC address
does not grant access to it.

## Verification

Twenty-three host fixtures drive the reader over a sparse stand-in for physical
memory that refuses any byte it does not hold, matching how the real accessor
refuses anything outside the identity-mapped window. `kernel` sets
`[lib] test = false`, so these compile only under `cargo test -p kernel --lib`.

Covered: an anchor found through the EBDA segment pointer; one found in the
upper BIOS window with no EBDA at all; an implausible EBDA segment ignored
without abandoning the window; no anchor anywhere; a matched signature with a
bad checksum reported rather than skipped; a revision-two anchor preferring its
extended root; one falling back when that root is past the window; a
revision-two anchor with neither root, and a revision-one anchor with none; a
root whose signature contradicts the anchor, both as a table that is no root at
all and as a real RSDT an anchor claims is extended;
a table refused for a bad checksum, for a length below its header and for a
length past the bound; a root walk that visits the one valid table and counts a
miscomputed, an absent and an unmapped entry; a root body that is not a whole
number of entries; a full MADT with two enabled processors, one disabled, two
IOAPICs and two overrides, including the legacy-line lookup; a type-5 address
override replacing the 32-bit base; a zero-length entry; an entry reaching past
the table; an unknown entry type skipped by its length; more IOAPICs than the
bound, reported as truncated; a non-MADT table refused by both summarizers; an
MCFG with two allocations and their spans; an MCFG with a partial allocation
and one with an inverted bus range; and the window boundary itself, including
an address that wraps.

Three of these are the ones to re-check on any change, because they are what
keep firmware input from reaching past what was validated: the zero-length
entry, the entry reaching past the table end, and the readable-window boundary.

### Measured on QEMU q35

`make platform-probe-smoke` runs the reader on real firmware through the
read-only report described in ADR 0390's consumer section. Under QEMU 8.2.2
with `-machine q35 -smp 2`, every value this record predicted was confirmed:

| Reported | Value |
| --- | --- |
| Anchor | revision 0, root `0x0ffe1430`, 32-bit |
| Tables | 5 accepted, 0 rejected |
| Local APIC | `0xfee00000` |
| Enabled processors | 2, matching `-smp 2` |
| IOAPIC | one, id 0, `0xfec00000`, interrupt base 0 |
| Interrupt overrides | 5; timer resolves to interrupt 2, keyboard to 1 |
| 8259 pair | reported present |
| Configuration space | one allocation, `0xb0000000`, segment 0, buses 0-255, 256 MiB |

The runner pins these values rather than merely requiring the event lines, so
a parser regression surfaces as a wrong number instead of a missing line. The
enabled-processor count is why the runner passes `-smp 2`: on a uniprocessor
machine that path reads one whether or not it works.

### Limits

QEMU's firmware is one implementation, and a cooperative one. It produced a
revision-0 anchor, so the revision-two path, the extended checksum and the
XSDT walk have host-fixture coverage only. No real machine has run this. The
reference AMD board, which reports several processors and more than one
interrupt override, remains the next evidence to gather, and physical firmware
is where malformed input is actually likely.
