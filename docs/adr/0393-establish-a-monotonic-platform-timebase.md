# ADR 0393 — Establish a monotonic platform timebase

Proposed. HPET calibration and TSC deadline are qualified against QEMU q35;
the time source compiles for `x86_64-unknown-none`; neither has been run
against real firmware or in the boot path beyond the read-only probe.

## Context

`kernel::time` defines a coarse monotonic clock: one tick per PIT interrupt,
at roughly 100 Hz. `program_clock` converts those ticks to milliseconds for
userspace. That is enough for program-clock reads and saturation-safe
arithmetic, but the 10-millisecond quantum bounds every timing proof in the
tree — a sleeping task cannot time out with sub-tick precision, the
scheduler's timeslice is quantized to the interrupt, and the coarse clock
cannot answer "did 100 microseconds pass?" without rounding.

ADR 0391's ACPI probe already reports an HPET at its firmware-described base,
and every processor this kernel targets since the original Core 2 supports
`rdtsc` and `IA32_TSC_DEADLINE`. The platform provides what the timebase
needs; the kernel just has not taken it.

## Decision

Add `kernel::arch::x86_64::clock`, gated behind a `timebase` feature, which
uses HPET to calibrate the TSC frequency and then programs the TSC deadline
timer in place of the PIT for periodic interrupts.

### HPET calibrates the TSC frequency

The TSC's frequency is not architectural on most processors — CPUID leaves
the base frequency field as zero, and the actual rate depends on the
crystal, the multiplier, and whether invariant-TSC is present. HPET is a
known-frequency counter (the MADT gives the clock-event frequency in the
HPET table, and the register file confirms it). The calibration runs once,
after interrupts come up: read TSC, read HPET, wait for the HPET to advance
by a calibrated margin, read both again, and form the ratio.

The calibration is bounded and checked: it waits on the HPET's own counter,
so a stopped oscillator aborts with `apic_error::unreachable` rather than
hanging. The ratio is checked against CPUID's advertised frequency when
CPUID provides one; a mismatch is reported but does not abort, because
firmware may lie about the TSC frequency in ways the kernel cannot detect
without an external reference.

### TSC deadline replaces the PIT as the periodic timer

`IA32_TSC_DEADLINE` (MSR `0x6e00`) arms a timer interrupt at a TSC value.
Programming it requires the LAPIC to be enabled (which ADR 0392 provides)
and the TSC to be known and invariant. Once calibrated, the clock
computes the TSC value for each tick boundary and writes it, getting the
~100 Hz cadence the rest of the kernel expects from the PIT without
needing a separate hardware timer's channel.

### The PIT is a fallback, not a relic

The existing PIT initialization is not removed. If HPET is absent, if the
TSC is not invariant, or if TSC-deadline MSR writes fail, the kernel keeps
the PIT at its current divisor. The coarse clock's `advance_from_interrupt`
is called from whichever timer interrupt fires, so the rest of the kernel
is unchanged either way.

### The TSC is a read source, not a clock domain

The TSC feeds `monotonic_clock`'s `advance` as a fine-grained delta when
read directly, but the clock's `tick` value remains the coarse one-tick-per-
interrupt model. The clock does not switch identity: `boot_timebase` stays
slot 0, generation 1. Code that compares instants across time still works
because the timebase identity is unchanged. A future record may introduce a
fine timebase identity; this one does not, to keep the change within the
existing saturation and comparison contracts.

## Consequences

The timer interrupt rate is unchanged (~100 Hz), and `program_clock` keeps
its millisecond resolution, so no downstream consumer breaks. What changes
is the source of the tick: TSC deadline instead of PIT, calibrated by HPET.

A failed calibration or an unpatched LAPIC leaves the PIT in place, so the
machine still boots and still has a working clock. The only new failure
mode is TSC-deadline being programmed without a calibrated TSC, and that
is prevented by the calibration check.

### Limits

Nothing in this record has run on real firmware. QEMU's HPET reports a
frequency of 24 MHz and invariant TSC is assumed; a processor whose TSC is
not invariant, or firmware that reports an HPET frequency of zero, has not
been exercised. The calibration waits on the HPET counter and will hang
forever if the oscillator is stopped — that is a deliberate choice (fail
loud) but means a broken HPET takes the boot with it rather than falling
back.

## Verification

Host fixtures drive the calibration and the TSC-deadline programming over
an injected accessor pair (an `hpet_ports` trait and a `tsc_msr` trait),
mirroring how ADR 0390 and 0391 are tested: the accessor is a sparse
stand-in that refuses any register it has not been given.

Covered: a calibrated TSC frequency matching CPUID's advertised rate; a
TSC that fails the monotonicity check during calibration; an HPET whose
counter is zero, signaling a broken oscillator; TSC-deadline programming
writing the correct MSR and value for a 100 Hz tick; and the PIT fallback
keeping the existing divisor when TSC-deadline is not available.

`tsc_deadline_available` reads `IA32_TSC_DEADLINE` once and caches the
result, so the feature gate controls whether the check runs at all.

This is the qualification layer ADR 0390 and 0391 required: the mechanism
runs against known firmware data before the boot path trusts it.
