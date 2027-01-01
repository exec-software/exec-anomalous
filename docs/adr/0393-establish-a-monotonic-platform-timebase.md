# ADR 0393 — Establish a monotonic platform timebase

Proposed. [ADR 0398](0398-read-hpet-capabilities-before-calibration.md)
corrects the HPET source and limits live qualification to read-only discovery.
The deadline handoff below remains a proposal.

## Context

`kernel::time` defines a coarse monotonic clock: one tick per PIT interrupt,
at roughly 100 Hz. `program_clock` converts those ticks to milliseconds for
userspace. That is enough for program-clock reads and saturation-safe
arithmetic, but the 10-millisecond quantum bounds every timing proof in the
tree — a sleeping task cannot time out with sub-tick precision, the
scheduler's timeslice is quantized to the interrupt, and the coarse clock
cannot answer "did 100 microseconds pass?" without rounding.

The kernel must establish the timer frequency, TSC behavior, deadline
support and local interrupt route independently before switching sources.

## Decision

Add `kernel::arch::x86_64::clock`, gated behind a `timebase` feature, which
uses HPET to calibrate the TSC frequency and then programs the TSC deadline
timer in place of the PIT for periodic interrupts.

### HPET calibrates the TSC frequency

ACPI describes the HPET register address. Its general capabilities register
holds the period. Calibration would require an owned, running counter and
paired TSC samples. ADR 0398 bounds the sample loop and tests the ratio
with injected readings.

### TSC deadline replaces the PIT as the periodic timer

`IA32_TSC_DEADLINE` (MSR `0x6e0`) arms a timer interrupt at a TSC value.
Programming it requires the LAPIC to be enabled (proposed in ADR 0392)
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

The q35 smoke checks the advertised HPET frequency and the absent-timer
case. It leaves PIT delivery in place. Clock calibration and actual deadline
interrupts have no live qualification.

## Verification

Follow [ADR 0398](0398-read-hpet-capabilities-before-calibration.md) for the
current fixture. A future activation proof must also establish the complete
interrupt handoff, monotonic ticks and recovery after a failed handoff.
