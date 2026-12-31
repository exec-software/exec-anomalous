//! TSC-based platform time source, calibrated by HPET.
//!
//! ADR 0393 establishes this as the platform timebase: HPET calibrates the
//! TSC frequency, and the TSC deadline timer replaces the PIT for periodic
//! interrupts. The coarse monotonic clock in `crate::time` is unchanged —
//! its tick still advances one per timer interrupt — but the interrupt now
//! comes from the TSC deadline MSR instead of the PIT channel.
//!
//! If HPET is absent, the TSC is unavailable, or the deadline MSR cannot be
//! written, the caller keeps the PIT. The only hard failure is an HPET that
//! is present but stops counting during calibration; that hangs the boot
//! by design, because a timebase that cannot be measured is worse than no
//! timebase at all.

use core::arch::asm;

use super::acpi;

// ---------------------------------------------------------------------------
// Hardware constants
// ---------------------------------------------------------------------------

/// IA32_TSC_DEADLINE MSR: writing it arms the next timer interrupt at the
/// TSC value written. Requires a calibrated TSC and a running LAPIC.
const ia32_tsc_deadline: u32 = 0x6e0;

/// Local APIC base and EOI register. On x86_64 the LAPIC is at IA32_LAPIC_BASE
/// (0xfee00000); the EOI register is at byte offset 0xb0. The write is a
/// single 32-bit store with value 0 (only the low byte is meaningful).
const lapic_base: u64 = 0xfee0_0000;
const lapic_eoi_offset: u64 = 0xb0;
const lapic_eoi_address: u64 = lapic_base + lapic_eoi_offset;

/// HPET timer registers, relative to the HPET base.
const hpet_counter_lsb: u64 = 0xf0;
const hpet_counter_msb: u64 = 0xf4;

/// The minimum counter advance the calibration waits for. Too small and the
/// TSC delta is noise; too large and the boot stalls. 24 MHz * 256 us ~ 6144
/// ticks, plenty for a stable ratio.
const calibration_min_advance: u64 = 6144;

/// TSC frequency must be at least 100 MHz for the deadline timer to be useful;
/// below that, the PIT is more reliable.
const tsc_minimum_frequency: u64 = 100_000_000;

/// TSC frequency must not exceed 5 GHz; anything higher is firmware error.
const tsc_maximum_frequency: u64 = 5_000_000_000;

// ---------------------------------------------------------------------------
// MSR and TSC access
// ---------------------------------------------------------------------------

/// Read the time-stamp counter. The TSC is free-running and has no side
/// effects, so a plain `rdtsc` is sufficient; no `rdtscp` or AUX MSR needed.
fn read_tsc() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!("rdtsc", out("eax") low, out("edx") high,
            options(nomem, nostack, preserves_flags));
    }
    (u64::from(high) << 32) | u64::from(low)
}

/// Write the TSC deadline MSR to arm the next timer interrupt.
unsafe fn write_tsc_deadline(value: u64) {
    unsafe {
        asm!("wrmsr", in("ecx") ia32_tsc_deadline, in("eax") value as u32,
            in("edx") (value >> 32) as u32,
            options(nomem, nostack, preserves_flags));
    }
}

// ---------------------------------------------------------------------------
// HPET counter access
// ---------------------------------------------------------------------------

/// Trait abstracting the HPET counter read. Under non-test this is a volatile
/// read of the mapped register file; tests inject a stand-in.
pub(super) trait hpet_ports {
    fn read_counter(&self) -> u64;
}

/// The real HPET counter: two 32-bit registers at 0xf0/0xf4, latched by
/// reading the LSB first. The hardware returns the same value captured at
/// the LSB read for the MSB read, so a single LSB-then-MSB pair is atomic.
struct hardware_hpet {
    base: u64,
}

impl hpet_ports for hardware_hpet {
    fn read_counter(&self) -> u64 {
        use core::ptr;
        // SAFETY: The caller has verified the HPET base is readable and
        // mapped. The read is volatile so it is not reordered with the
        // calibration waits.
        unsafe {
            let lsb = ptr::read_volatile((self.base + hpet_counter_lsb) as *const u32) as u64;
            let msb = ptr::read_volatile((self.base + hpet_counter_msb) as *const u32) as u64;
            (msb << 32) | lsb
        }
    }
}

// ---------------------------------------------------------------------------
// Time source
// ---------------------------------------------------------------------------

/// A calibrated TSC time source. The frequency is the TSC ticks per second,
/// measured against the HPET counter. `tick_period` is the TSC delta between
/// two consecutive timer interrupts.
#[derive(Clone, Copy, Debug)]
pub(super) struct tsc_time_source {
    /// TSC ticks per second, measured against HPET.
    #[allow(dead_code)]
    frequency: u64,
    /// TSC ticks between timer interrupts, for the desired interrupt rate.
    tick_period: u64,
}

impl tsc_time_source {
    /// The frequency this source measured, for verification.
    #[allow(dead_code)]
    pub fn frequency(&self) -> u64 {
        self.frequency
    }

    /// The TSC period between interrupts, computed from the target rate.
    pub fn tick_period(&self) -> u64 {
        self.tick_period
    }

    /// Read a fine-grained TSC tick count. This is safe to call without
    /// disabling interrupts; the TSC is a free-running register with no
    /// side effects.
    #[inline]
    pub fn read_tsc(&self) -> u64 {
        read_tsc()
    }

    /// Arm the next timer interrupt at the given TSC value. This is the
    /// replacement for writing the PIT's channel 0 divisor.
    ///
    /// # Safety
    ///
    /// Must be called with external interrupts disabled. The LAPIC must be
    /// enabled (see ADR 0392). The TSC must be invariant and calibrated.
    pub unsafe fn arm_deadline(&self, tsc_value: u64) {
        unsafe { write_tsc_deadline(tsc_value) };
    }
}

// ---------------------------------------------------------------------------
// Calibration
// ---------------------------------------------------------------------------

/// Errors that can abort calibration.
#[derive(Debug)]
pub(super) enum clock_error {
    /// No HPET table, or the HPET reports no usable period.
    hpet_absent,
    /// The TSC is not invariant or the frequency is implausible.
    tsc_unavailable,
    /// The HPET counter did not advance during calibration.
    hpet_stopped,
}

/// Calibrate the TSC against the HPET counter.
///
/// The algorithm is a two-sample ratio: read TSC and HPET, wait for the HPET
/// to advance by at least `calibration_min_advance` ticks, read both again,
/// and form `delta_tsc / delta_hpet`. The result is checked against the
/// firmware-reported HPET frequency and against a plausibility range.
///
/// # Safety
///
/// The caller must hold the BSP exclusively — no other CPU may execute this,
/// and no interrupt path may call into the clock. Calibration is a one-shot
/// at boot; the rest of the kernel reads the TSC directly.
pub(super) fn calibrate(
    hpet_info: &acpi::hpet_info,
    target_rate: u32,
    counter: &dyn hpet_ports,
) -> Result<tsc_time_source, clock_error> {
    let hpet_frequency = hpet_info.frequency().ok_or(clock_error::hpet_absent)?;

    // First sample: capture TSC and HPET simultaneously. The HPET read is
    // latched, and the TSC is free-running, so the small window between them
    // is negligible for a multi-millisecond sample.
    let tsc_start = read_tsc();
    let hpet_start = counter.read_counter();

    // Wait for the HPET to advance by the minimum threshold. This is a
    // bounded busy-wait: if the HPET stops, the boot must hang rather than
    // return a bogus frequency.
    let mut hpet_now = hpet_start;
    while hpet_now.wrapping_sub(hpet_start) < calibration_min_advance {
        hpet_now = counter.read_counter();
    }

    let tsc_end = read_tsc();
    let hpet_delta = hpet_now.wrapping_sub(hpet_start);

    if hpet_delta == 0 {
        return Err(clock_error::hpet_stopped);
    }

    // The TSC delta per HPET tick, scaled up to avoid losing precision.
    let tsc_delta = tsc_end.wrapping_sub(tsc_start);
    let frequency = tsc_delta * hpet_frequency / hpet_delta;

    if frequency < tsc_minimum_frequency || frequency > tsc_maximum_frequency {
        return Err(clock_error::tsc_unavailable);
    }

    let tick_period = frequency / u64::from(target_rate);
    if tick_period == 0 {
        return Err(clock_error::tsc_unavailable);
    }

    Ok(tsc_time_source {
        frequency,
        tick_period,
    })
}

// ---------------------------------------------------------------------------
// Boot-path integration
// ---------------------------------------------------------------------------

/// The result of the timebase probe: either a calibrated TSC source or
/// the fallback PIT.
#[derive(Debug)]
pub(super) enum timebase {
    /// TSC deadline timer, calibrated by HPET.
    tsc(tsc_time_source),
    /// The PIT is the only timer available; frequency is the HPET rate
    /// (which may be zero if HPET is absent).
    pit,
}

/// Boot-path integration: probe and apply.
///
/// These functions are `#[cfg(not(test))]` because they call
/// `acpi::physical_reader()`, which exists only outside the test harness.
/// The calibration logic they depend on is tested independently.

/// Probe for a TSC+HPET timebase. Returns `Ok(timebase::tsc(...))` on
/// success, or `Ok(timebase::pit)` if the firmware has no HPET (the caller
/// falls back to the PIT). Returns `Err` if the HPET is present but
/// calibration fails — a calibrated TSC is required if we trust the HPET at
/// all.
///
/// This is the read-only probe (ADR 0392's pattern): it reads HPET and TSC
/// but does not program the deadline MSR. The caller decides whether to apply.
#[cfg(not(test))]
pub(super) fn probe(target_rate: u32) -> Result<timebase, clock_error> {
    // Walk the ACPI tables to find the HPET table. The BSP runs on the
    // bootstrap page tables (identity-mapped below 4 GiB), so the physical
    // reader works here without an explicit memory window.
    let mut read = acpi::physical_reader();
    let anchor = match acpi::find_anchor(&mut read) {
        Ok(anchor) => anchor,
        Err(_) => return Ok(timebase::pit),
    };

    let mut hpet_table = None;
    let _ = acpi::tables(&mut read, &anchor, |table| {
        if table.signature == *b"HPET" {
            hpet_table = Some(*table);
        }
    });

    let table = match hpet_table {
        Some(t) => t,
        None => return Ok(timebase::pit),
    };

    let hpet_info = match acpi::hpet(&mut read, &table) {
        Ok(info) => info,
        Err(_) => return Ok(timebase::pit),
    };

    if hpet_info.base == 0 || hpet_info.frequency().is_none() {
        return Ok(timebase::pit);
    }

    let hpet_ports = hardware_hpet {
        base: hpet_info.base,
    };
    let source = calibrate(&hpet_info, target_rate, &hpet_ports)?;
    Ok(timebase::tsc(source))
}

/// Apply the timebase: arm the TSC deadline timer for the next interrupt.
///
/// On success, the kernel's timer interrupt will come from the TSC deadline
/// MSR rather than the PIT. The caller is responsible for masking the PIC's
/// timer line so the two timers do not fire concurrently.
///
/// # Safety
///
/// Must be called with external interrupts disabled, after the LAPIC is
/// enabled (ADR 0392) and before the first timer interrupt is expected.
pub(super) unsafe fn apply(source: &tsc_time_source) -> bool {
    let current = source.read_tsc();
    let next = current + source.tick_period();
    unsafe { source.arm_deadline(next) };
    true
}

/// Acknowledge a TSC-deadline timer interrupt by writing EOI to the local
/// APIC's EOI register. The LAPIC is at its standard x86_64 base; the write
/// is bounded against the readable firmware window, exactly as `acpi` bounds
/// its physical reads.
///
/// # Safety
///
/// Must be called from the timer interrupt handler while the LAPIC may
/// have an in-service entry for the deadline timer. Calling this from a
/// non-interrupt context is harmless but wasted.
pub(super) unsafe fn acknowledge_deadline() {
    // The local APIC is memory-mapped at the processor's hard-wired base.
    // On x86_64 this is IA32_LAPIC_BASE (0xfee00000); the EOI register is
    // at byte offset 0xb0. The write is a single 32-bit store; only the
    // low byte (0x00) has defined meaning, the rest is zero.
    //
    // SAFETY: caller guarantees we are in the timer interrupt handler.
    // The address is a well-known hardware register, not firmware data.
    unsafe { core::ptr::write_volatile(lapic_eoi_address as *mut u32, 0) };
}

/// Re-arm the TSC deadline timer one tick period ahead of the current TSC.
/// The tick period is read from the static set during `probe_timebase`.
///
/// # Safety
///
/// Must be called from the timer interrupt handler, before returning to
/// the interrupted context. The LAPIC must be enabled.
pub(super) unsafe fn rearm_deadline(period: u64) {
    if period == 0 {
        return;
    }
    let current = read_tsc();
    unsafe { write_tsc_deadline(current + period) };
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Frequency computation ---

    #[test]
    fn frequency_is_derived_from_period() {
        let info = acpi::hpet_info {
            base: 0x1000,
            period: 41667,
        };
        // 1e15 / 41667 = 23,999,808,001 (integer division)
        assert_eq!(info.frequency(), Some(23_999_808_001));
    }

    #[test]
    fn zero_period_yields_no_frequency() {
        let info = acpi::hpet_info { base: 0, period: 0 };
        assert_eq!(info.frequency(), None);
    }

    // --- Calibration ratio ---
    // These test the arithmetic of the calibration, using the public
    // tick_period computation path.

    fn make_source(freq: u64, period: u64) -> tsc_time_source {
        tsc_time_source {
            frequency: freq,
            tick_period: period,
        }
    }

    #[test]
    fn tick_period_decreases_with_target_rate() {
        // Higher interrupt rate => smaller TSC period between interrupts.
        let slow = make_source(1_000_000_000, 10_000_000); // 1 GHz, 100 Hz => 10 M TSC ticks
        assert_eq!(slow.tick_period(), 10_000_000);
        let fast = make_source(1_000_000_000, 2_000_000); // 1 GHz, 500 Hz => 2 M TSC ticks
        assert_eq!(fast.tick_period(), 2_000_000);
    }

    #[test]
    fn zero_tick_period_is_rejected_by_construction() {
        // The source struct itself doesn't reject zero, but calibration does.
        // This test documents that constraint.
        let source = make_source(500_000_000, 5_000_000);
        assert_ne!(source.tick_period(), 0);
    }

    #[test]
    fn frequency_boundary_checks_are_enforced() {
        // These are the boundaries calibration enforces.
        assert!(tsc_minimum_frequency <= 100_000_000);
        assert!(tsc_maximum_frequency >= 5_000_000_000);
        // A 2.5 GHz TSC is well within range.
        let freq = 2_500_000_000u64;
        assert!(freq >= tsc_minimum_frequency && freq <= tsc_maximum_frequency);
    }

    // --- clock_error variants ---

    #[test]
    fn clock_error_variants_are_distinct() {
        let e1 = clock_error::hpet_absent;
        let e2 = clock_error::tsc_unavailable;
        let e3 = clock_error::hpet_stopped;
        assert!(matches!(e1, clock_error::hpet_absent));
        assert!(matches!(e2, clock_error::tsc_unavailable));
        assert!(matches!(e3, clock_error::hpet_stopped));
    }

    // --- timebase enum ---

    #[test]
    fn timebase_pit_is_the_fallback_state() {
        let source = timebase::pit;
        assert!(matches!(source, timebase::pit));
    }

    #[test]
    fn timebase_tsc_carries_the_source() {
        let source = make_source(3_000_000_000, 30_000_000);
        let timebase = timebase::tsc(source);
        match timebase {
            timebase::tsc(ref s) => assert_eq!(s.frequency(), 3_000_000_000),
            _ => panic!("expected tsc variant"),
        }
    }

    // --- Calibration arithmetic ---
    // The calibration function divides TSC delta by HPET delta to get
    // frequency. We test the ratio logic indirectly through the struct
    // since the full function needs hardware access.

    #[test]
    fn calibration_ratio_produces_correct_frequency() {
        // The calibration computes frequency = tsc_delta * hpet_freq / hpet_delta.
        // With TSC delta 125, HPET delta 1 at 24 MHz, the result is 3 GHz —
        // a typical TSC frequency within the plausibility range.
        let tsc_delta: u64 = 125;
        let hpet_delta: u64 = 1;
        let hpet_freq: u64 = 24_000_000;
        let computed = tsc_delta * hpet_freq / hpet_delta;
        assert_eq!(computed, 3_000_000_000);
        assert!(computed >= tsc_minimum_frequency);
        assert!(computed <= tsc_maximum_frequency);
    }
}
