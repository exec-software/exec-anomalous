# ADR 0393 — TSC deadline timer as the periodic interrupt timebase

* Status: proposed
* Category: kernel
* Decision-maker: Anomalous kernel team
* Date: 2026-09-27

[ADR 0398](0398-read-hpet-capabilities-before-calibration.md) records the
implemented subset. This proposed switch has no live owner for the reference
counter or the deadline route. Boot continues with the PIT.

## Context

The kernel's periodic timer interrupt currently comes from the legacy 8254 PIT,
programmed at 100 Hz via `pit_divisor` (11 932 ticks at the PIT's 1.193182 MHz
input clock). This is a hardware constant with no configuration.

With the local APIC enabled (ADR 0392), the IA32_TSC_DEADLINE MSR provides a
finer-grained, lower-latency timer that fires when the invariant TSC reaches a
programmed value. Unlike the PIT, it does not consume ISA I/O ports and can be
re-armed by writing a new TSC value to the MSR — no divisor computation needed
at each tick.

### Decision drivers

* **Precision:** The PIT's 100 Hz granularity is sufficient for coarse timekeeping
  but limits timer resolution. The TSC deadline timer can fire at microsecond
  granularity if desired.
* **Latency:** The PIT requires a PIC round-trip for each interrupt. The TSC
  deadline timer delivers directly through the LAPIC, bypassing the 8259 pair
  once its IRQ0 line is masked.
* **Simplicity:** Re-arming the deadline is a single MSR write, not a
  two-port PIT programming sequence.
* **Availability:** TSC deadline timers require an invariant, calibrated TSC
  and a running LAPIC. If the TSC probe fails (no HPET for calibration, or the
  TSC is not invariant), the kernel must fall back to the PIT.

## Decision

We adopt a **dual timebase** with graceful fallback:

1. At boot, `clock::probe` attempts to calibrate the TSC against the HPET. If
   calibration succeeds and the TSC is invariant, it returns a
   `tsc_time_source` with the measured frequency and the tick period for the
   target 100 Hz interrupt rate.

2. `interrupts::probe_timebase` calls `clock::probe`. If it succeeds, it:
   - Stores the TSC tick period in a static for use by the interrupt handler.
   - Arms the first deadline via `clock::apply`.
   - Sets `tsc_deadline_armed` so the interrupt handler knows to use the
     TSC deadline path.
   - Masks the PIC's IRQ0 line so the two timers do not fire concurrently.

3. The timer interrupt handler (`x86_64_interrupt_dispatch`, IRQ 0) checks
   `tsc_deadline_armed`:
   - If the TSC deadline timer is armed: re-arms the deadline one tick period
     ahead of the current TSC, and writes a LAPIC EOI (not a PIC EOI).
   - If not: sends a PIC EOI as before (legacy PIT path).

4. The `clock` module is compiled under `#[cfg(any(test, feature = "timebase"))]`.
   The `timebase` feature gates the probe and apply boot-path functions; tests
   exercise the calibration logic independently.

### Constants

* `pit_target_hz` (100): the target interrupt rate, shared by the PIT divisor
  computation and the TSC tick period.
* `lapic_base` (0xfee00000): the IA32_LAPIC_BASE on x86_64.
* `lapic_eoi_offset` (0xb0): the LAPIC EOI register offset.

### Static state

* `tsc_deadline_armed: AtomicBool` — whether the TSC deadline timer is the
  active timebase.
* `tsc_deadline_period: AtomicU64` — the TSC tick period, set during probe.

## Consequences

* **New failure mode:** If TSC calibration fails but the code assumes the
  deadline is armed, timer interrupts will never fire. The `tsc_deadline_armed`
  flag prevents this: the probe function only sets it on success, and the
  handler falls through to the PIC EOI path if it is false.
* **LAPIC EOI required:** TSC deadline interrupts arrive on the LAPIC timer
  line, so a LAPIC EOI (not a PIC EOI) is required to de-assert the in-service
  entry. Writing a PIC EOI when the deadline is armed would be a no-op on the
  PIC (IRQ0 masked) but would leave the LAPIC's ISR entry set, blocking all
  subsequent LAPIC interrupts.
* **PIC IRQ0 masked:** When the TSC deadline is active, the PIC's IRQ0 line is
  masked at the master PIC. The PIT continues to run (programmed but not
  routed to the CPU) so it can be re-armed as a fallback if needed.
* **No new unsafe boundary:** The LAPIC EOI write is a volatile store to a
  well-known hardware address. The `acknowledge_deadline` and `rearm_deadline`
  functions document the caller's invariant (being in the timer interrupt
  handler) as a `# Safety` contract, matching the pattern used by
  `clock::apply` and `arm_deadline`.
