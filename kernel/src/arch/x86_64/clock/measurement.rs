//! ADR 0404. An admitted q35 counter may be borrowed for one measurement.
//! This module produces only a diagnostic frequency, never a clock source.

use super::{calibrate_window, clock_error, reference_clock};

pub(super) const block_id: u32 = 0x8086_a201;
const period_fs: u32 = 10_000_000;
const configuration: usize = 0x10;
const status: usize = 0x20;
const counter: usize = 0xf0;
const sample_ticks: u32 = 100_000; // 1 ms at the measured 100 MHz

pub(super) type result<T> = Result<T, &'static str>;

pub(super) trait registers {
    fn read(&mut self, offset: usize) -> u32;
    fn enable(&mut self, enabled: bool);
    fn restore_counter(&mut self);
    fn timestamp(&mut self) -> u64;
}

fn matches(io: &mut impl registers, enabled: bool) -> bool {
    if io.read(0) != block_id
        || io.read(4) != period_fs
        || io.read(configuration) != u32::from(enabled)
        || io.read(configuration + 4) != 0
        || io.read(status) != 0
        || io.read(status + 4) != 0
    {
        return false;
    }
    // In QEMU enabling the counter also schedules any configured comparator.
    // Require all three timers in their exact unused state, including routes.
    for base in [0x100, 0x120, 0x140] {
        for (i, expected) in [0x30, 0x00ff_0104, u32::MAX, u32::MAX, 0, 0]
            .into_iter()
            .enumerate()
        {
            if io.read(base + 4 * i) != expected {
                return false;
            }
        }
    }
    true
}

fn idle(io: &mut impl registers) -> bool {
    matches(io, false) && io.read(counter) == 0 && io.read(counter + 4) == 0
}

fn measure(io: &mut impl registers) -> result<u64> {
    let mut frequencies = [0u64; 3];
    for frequency in &mut frequencies {
        if !matches(io, true) {
            return Err("hpet_changed");
        }
        let reference = reference_clock {
            period_fs,
            sample: &mut || {
                // Bracket the serialized TSC read. A low-word rollover
                // between these two reads is valid for a short interval.
                let before = io.read(counter);
                let tsc = io.timestamp();
                let after = io.read(counter);
                (before.wrapping_add(after.wrapping_sub(before) / 2), tsc)
            },
        };
        *frequency = calibrate_window(reference, 100, sample_ticks)
            .map_err(|reason| match reason {
                clock_error::hpet_absent => "hpet_absent",
                clock_error::tsc_unavailable => "tsc_unavailable",
                clock_error::hpet_stopped => "hpet_stopped",
            })?
            .frequency();
    }
    // Preemption can skew one observation. Require a second independent
    // window within two percent of the median before reporting that median.
    frequencies.sort_unstable();
    let [low, middle, high] = frequencies;
    if (middle - low).min(high - middle) > middle / 50 {
        return Err("tsc_unstable");
    }
    Ok(middle)
}

pub(super) fn exercise(io: &mut impl registers) -> result<u64> {
    // This fixture admits only a pristine, frozen main counter. Check before
    // and after inspecting the timer registers. No writes on refusal.
    if !idle(io) || !idle(io) {
        return Err("hpet_busy");
    }
    io.enable(true);
    let outcome = measure(io);

    // Never clear a changed owner's legacy routing bit or write counter
    // halves to a running timer. Always attempt our own disable on a failed
    // sample, and give failed restoration precedence over a frequency.
    if io.read(0) != block_id || io.read(4) != period_fs {
        return Err("restore_failed");
    }
    match io.read(configuration) {
        1 => io.enable(false),
        0 if idle(io) => return Err("enable_failed"),
        _ => return Err("restore_failed"),
    }
    if !matches(io, false) {
        return Err("restore_failed");
    }
    io.restore_counter();
    if !idle(io) {
        return Err("restore_failed");
    }
    outcome
}

#[cfg(test)]
mod tests;
