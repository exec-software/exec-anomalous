//! HPET counter frequency and bounded TSC calibration (ADRs 0398 and 0404).
//!
//! Discovery reads capabilities only. An explicit q35 opt-in permits a
//! temporary measurement, independent of the PIT interrupt source. A
//! calibration sample can never arm the deadline timer.

#[cfg(all(feature = "timebase", not(test)))]
mod hardware;
#[cfg(any(feature = "timebase", test))]
mod measurement;
#[cfg(all(feature = "timebase", not(test)))]
pub(super) use hardware::report_calibration;

#[cfg(feature = "timebase")]
use core::arch::asm;

/// IA-PC HPET 1.0a §2.3.4. Bits 63..32 of General Capabilities give the
/// counter period in femtoseconds. A conforming counter runs at least 10 MHz.
pub(super) fn hpet_frequency(period_fs: u32) -> Option<u64> {
    (1..=100_000_000)
        .contains(&period_fs)
        .then(|| 1_000_000_000_000_000 / u64::from(period_fs))
}

/// IA32_TSC_DEADLINE MSR: writing it arms the next timer interrupt at the
/// TSC value written. Requires a calibrated TSC and a running LAPIC.
#[cfg(feature = "timebase")]
const ia32_tsc_deadline: u32 = 0x6e0;

/// xAPIC default MMIO location for the experimental deadline route.
/// The route must be established and verified before use.
#[cfg(feature = "timebase")]
const lapic_base: u64 = 0xfee0_0000;
#[cfg(feature = "timebase")]
const lapic_eoi_offset: u64 = 0xb0;
#[cfg(feature = "timebase")]
const lapic_eoi_address: u64 = lapic_base + lapic_eoi_offset;

/// The minimum counter advance the calibration waits for. Too small and the
/// TSC delta is noise; too large and the boot stalls. 24 MHz * 256 us ~ 6144
/// ticks, plenty for a stable ratio.
#[cfg(any(feature = "timebase", test))]
const calibration_min_advance: u32 = 6144;
#[cfg(any(feature = "timebase", test))]
const calibration_poll_limit: usize = 65_536;

/// TSC frequency must be at least 100 MHz for the deadline timer to be useful;
/// below that, the PIT is more reliable.
#[cfg(any(feature = "timebase", test))]
const tsc_minimum_frequency: u64 = 100_000_000;

/// This experiment accepts samples through 5 GHz.
#[cfg(any(feature = "timebase", test))]
const tsc_maximum_frequency: u64 = 5_000_000_000;

// ---------------------------------------------------------------------------
// MSR and TSC access
// ---------------------------------------------------------------------------

/// Read the time-stamp counter. The TSC is free-running and has no side
/// effects, so a plain `rdtsc` is sufficient; no `rdtscp` or AUX MSR needed.
#[cfg(feature = "timebase")]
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
#[cfg(feature = "timebase")]
unsafe fn write_tsc_deadline(value: u64) {
    unsafe {
        asm!("wrmsr", in("ecx") ia32_tsc_deadline, in("eax") value as u32,
            in("edx") (value >> 32) as u32,
            options(nomem, nostack, preserves_flags));
    }
}

/// A calibrated TSC time source. The frequency is the TSC ticks per second,
/// measured against the HPET counter. `tick_period` is the TSC delta between
/// two consecutive timer interrupts.
#[cfg(any(feature = "timebase", test))]
#[derive(Clone, Copy, Debug)]
pub(super) struct tsc_time_source {
    /// TSC ticks per second, measured against HPET.
    #[allow(dead_code)]
    frequency: u64,
    /// TSC ticks between timer interrupts, for the desired interrupt rate.
    tick_period: u64,
}

#[cfg(any(feature = "timebase", test))]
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
    #[cfg(all(feature = "timebase", not(test)))]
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
    #[cfg(all(feature = "timebase", not(test)))]
    pub unsafe fn arm_deadline(&self, tsc_value: u64) {
        unsafe { write_tsc_deadline(tsc_value) };
    }
}

// ---------------------------------------------------------------------------
// Calibration
// ---------------------------------------------------------------------------

#[cfg(any(feature = "timebase", test))]
#[derive(Debug, PartialEq, Eq)]
pub(super) enum clock_error {
    hpet_absent,
    tsc_unavailable,
    hpet_stopped,
}

/// The caller owns a coherent sample of the low HPET dword and the TSC.
/// The low dword exists on both 32-bit and 64-bit counters. No split-register
/// latching or unbounded retry is assumed.
#[cfg(any(feature = "timebase", test))]
struct reference_clock<'a> {
    period_fs: u32,
    sample: &'a mut dyn FnMut() -> (u32, u64),
}

#[cfg(any(feature = "timebase", test))]
fn calibrate(
    reference: reference_clock<'_>,
    target_rate: u32,
) -> Result<tsc_time_source, clock_error> {
    calibrate_window(reference, target_rate, calibration_min_advance)
}

#[cfg(any(feature = "timebase", test))]
fn calibrate_window(
    reference: reference_clock<'_>,
    target_rate: u32,
    minimum_advance: u32,
) -> Result<tsc_time_source, clock_error> {
    let hpet_hz = hpet_frequency(reference.period_fs).ok_or(clock_error::hpet_absent)?;
    if target_rate == 0 || minimum_advance < calibration_min_advance {
        return Err(clock_error::tsc_unavailable);
    }
    let (start, tsc_start) = (reference.sample)();
    let mut last = 0;
    let mut last_tsc = tsc_start;
    for _ in 0..calibration_poll_limit {
        let (counter, tsc) = (reference.sample)();
        if tsc < last_tsc {
            return Err(clock_error::tsc_unavailable);
        }
        last_tsc = tsc;
        let delta = counter.wrapping_sub(start);
        // Allow a single low-word rollover. A backwards or ambiguous
        // half-range jump is outside this short calibration interval.
        if delta < last || delta > i32::MAX as u32 {
            return Err(clock_error::hpet_stopped);
        }
        last = delta;
        if delta < minimum_advance {
            continue;
        }
        let elapsed = tsc - tsc_start;
        let measured = u128::from(elapsed) * u128::from(hpet_hz) / u128::from(delta);
        let frequency = u64::try_from(measured).map_err(|_| clock_error::tsc_unavailable)?;
        if !(tsc_minimum_frequency..=tsc_maximum_frequency).contains(&frequency) {
            return Err(clock_error::tsc_unavailable);
        }
        let tick_period = frequency / u64::from(target_rate);
        if tick_period == 0 {
            return Err(clock_error::tsc_unavailable);
        }
        return Ok(tsc_time_source {
            frequency,
            tick_period,
        });
    }
    Err(clock_error::hpet_stopped)
}

#[cfg(any(feature = "timebase", test))]
#[derive(Debug)]
pub(super) enum timebase {
    tsc(tsc_time_source),
    pit,
}

#[cfg(any(feature = "timebase", test))]
fn select_timebase(
    target_rate: u32,
    reference: Option<reference_clock<'_>>,
) -> Result<timebase, clock_error> {
    match reference {
        Some(clock) => calibrate(clock, target_rate).map(timebase::tsc),
        None => Ok(timebase::pit),
    }
}

/// ACPI describes an address, never a grant to access a running counter.
/// The temporary measurement is retired before the report, with no deadline
/// route or long-lived clock authority. Always retain PIT delivery here.
#[cfg(any(feature = "timebase", test))]
pub(super) fn probe(target_rate: u32) -> Result<timebase, clock_error> {
    select_timebase(target_rate, None)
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
#[cfg(all(feature = "timebase", not(test)))]
pub(super) unsafe fn apply(source: &tsc_time_source) -> bool {
    let current = source.read_tsc();
    let Some(next) = current.checked_add(source.tick_period()) else {
        return false;
    };
    unsafe { source.arm_deadline(next) };
    true
}

/// Acknowledge a TSC-deadline timer interrupt by writing EOI to the local
/// APIC's EOI register.
///
/// # Safety
///
/// The caller must own the in-service timer interrupt, with xAPIC enabled
/// and the EOI register mapped at its verified default address.
#[cfg(feature = "timebase")]
pub(super) unsafe fn acknowledge_deadline() {
    // SAFETY: The caller owns the current interrupt and the xAPIC mapping.
    unsafe { core::ptr::write_volatile(lapic_eoi_address as *mut u32, 0) };
}

/// Re-arm the TSC deadline timer one tick period ahead of the current TSC.
/// The tick period is read from the static set during `probe_timebase`.
///
/// # Safety
///
/// Must be called from the timer interrupt handler, before returning to
/// the interrupted context. The LAPIC must be enabled.
#[cfg(feature = "timebase")]
pub(super) unsafe fn rearm_deadline(period: u64) {
    if period == 0 {
        return;
    }
    let current = read_tsc();
    if let Some(next) = current.checked_add(period) {
        unsafe { write_tsc_deadline(next) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_period_has_femtosecond_units_and_specification_limits() {
        assert_eq!(hpet_frequency(0), None);
        assert_eq!(hpet_frequency(1), Some(1_000_000_000_000_000));
        assert_eq!(hpet_frequency(10_000_000), Some(100_000_000));
        assert_eq!(hpet_frequency(100_000_000), Some(10_000_000));
        assert_eq!(hpet_frequency(100_000_001), None);
        assert_eq!(hpet_frequency(u32::MAX), None);
    }

    #[test]
    fn firmware_discovery_alone_leaves_the_pit_selected() {
        assert!(matches!(probe(100), Ok(timebase::pit)));
    }

    #[test]
    fn the_calibration_ratio_survives_a_low_counter_rollover() {
        let mut samples = [(u32::MAX - 511, 100), (0, 15_460), (5_632, 184_420)].into_iter();
        let reference = reference_clock {
            period_fs: 10_000_000,
            sample: &mut || samples.next().unwrap(),
        };
        let timebase::tsc(source) = select_timebase(100, Some(reference)).unwrap() else {
            panic!("expected calibrated sample")
        };
        assert_eq!(source.frequency(), 3_000_000_000);
        assert_eq!(source.tick_period(), 30_000_000);
    }

    #[test]
    fn a_frozen_counter_returns_after_the_exact_poll_budget() {
        let mut calls = 0;
        let reference = reference_clock {
            period_fs: 10_000_000,
            sample: &mut || {
                calls += 1;
                (123, 456)
            },
        };
        assert_eq!(
            calibrate(reference, 100).unwrap_err(),
            clock_error::hpet_stopped
        );
        assert_eq!(calls, 1 + calibration_poll_limit);
    }

    #[test]
    fn an_invalid_period_or_rate_cannot_start_sampling() {
        for (period_fs, rate, error) in [
            (0, 100, clock_error::hpet_absent),
            (100_000_001, 100, clock_error::hpet_absent),
            (10_000_000, 0, clock_error::tsc_unavailable),
        ] {
            let reference = reference_clock {
                period_fs,
                sample: &mut || panic!("unexpected read"),
            };
            assert_eq!(calibrate(reference, rate).unwrap_err(), error);
        }
    }

    #[test]
    fn failed_or_implausible_samples_never_select_a_deadline() {
        for (end, rate, error) in [
            ((99, 300_100), 100, clock_error::hpet_stopped),
            ((10_100, 99), 100, clock_error::tsc_unavailable),
            ((10_100, 10_099), 100, clock_error::tsc_unavailable),
            ((10_100, 500_101), 100, clock_error::tsc_unavailable),
            ((10_100, u64::MAX), 100, clock_error::tsc_unavailable),
            ((10_100, 300_100), u32::MAX, clock_error::tsc_unavailable),
        ] {
            let mut samples = [(100, 100), end].into_iter();
            let reference = reference_clock {
                period_fs: 10_000_000,
                sample: &mut || samples.next().unwrap(),
            };
            assert_eq!(select_timebase(rate, Some(reference)).unwrap_err(), error);
        }
    }

    #[test]
    fn a_backwards_intermediate_sample_aborts_before_the_threshold() {
        for (sample, error) in [
            ((101, 300), clock_error::hpet_stopped),
            ((103, 199), clock_error::tsc_unavailable),
        ] {
            let mut samples = [(100, 100), (102, 200), sample].into_iter();
            let reference = reference_clock {
                period_fs: 10_000_000,
                sample: &mut || samples.next().unwrap(),
            };
            assert_eq!(calibrate(reference, 100).unwrap_err(), error);
        }
    }

    #[test]
    fn both_supported_tsc_frequency_limits_are_inclusive() {
        for frequency in [100_000_000, 5_000_000_000] {
            let mut samples = [(0, 0), (100_000_000, frequency)].into_iter();
            let reference = reference_clock {
                period_fs: 10_000_000,
                sample: &mut || samples.next().unwrap(),
            };
            assert_eq!(calibrate(reference, 100).unwrap().frequency(), frequency);
        }
    }
}
