extern crate std;

use super::*;
use crate::arch::x86_64::clock::calibration_poll_limit;

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
enum fault {
    #[default]
    none,
    refused_enable,
    refused_stop,
    lost_low_write,
    frozen,
    legacy_changed,
    pending,
    unstable_before_enable,
}

struct model {
    words: [u32; 0x158 / 4],
    time: u64,
    reads: usize,
    step: [u64; 3],
    writes: std::vec::Vec<(usize, u32)>,
    failure: fault,
}

impl model {
    fn new(failure: fault) -> Self {
        let mut words = [0; 0x158 / 4];
        words[0] = block_id;
        words[1] = period_fs;
        for base in [0x100, 0x120, 0x140] {
            words[base / 4..base / 4 + 4].copy_from_slice(&[0x30, 0x00ff_0104, u32::MAX, u32::MAX]);
        }
        Self {
            words,
            time: 41,
            reads: 0,
            step: [2_400_000; 3],
            writes: std::vec::Vec::new(),
            failure,
        }
    }
}

impl registers for model {
    fn read(&mut self, offset: usize) -> u32 {
        assert!(offset.is_multiple_of(4));
        let value = self.words[offset / 4];
        if self.failure == fault::unstable_before_enable && offset == counter + 4 {
            self.words[0x140 / 4] |= 4;
        }
        value
    }

    fn enable(&mut self, enabled: bool) {
        assert_eq!(self.words[configuration / 4], u32::from(!enabled));
        self.writes.push((configuration, u32::from(enabled)));
        if !matches!(
            (enabled, self.failure),
            (true, fault::refused_enable) | (false, fault::refused_stop)
        ) {
            self.words[configuration / 4] = u32::from(enabled);
        }
    }

    fn restore_counter(&mut self) {
        assert_eq!(self.words[configuration / 4], 0, "write while running");
        self.writes.extend([(counter, 0), (counter + 4, 0)]);
        if self.failure != fault::lost_low_write {
            self.words[counter / 4] = 0;
        }
        self.words[(counter + 4) / 4] = 0;
    }

    fn timestamp(&mut self) -> u64 {
        assert_eq!(self.words[configuration / 4], 1);
        if self.failure == fault::frozen {
            self.reads += 1;
            return self.time;
        }
        self.time += self.step[self.reads / 2];
        self.words[counter / 4] += sample_ticks;
        self.reads += 1;
        if self.reads == 2 {
            match self.failure {
                fault::legacy_changed => self.words[configuration / 4] |= 2,
                fault::pending => self.words[status / 4] = 1,
                _ => {}
            }
        }
        self.time
    }
}

#[test]
fn the_median_needs_two_agreeing_measurements_and_complete_retirement() {
    for (rates, expected) in [
        ([2_400_000, 2_400_000, 2_400_000], Ok(2_400_000_000)),
        ([3_600_000, 2_399_000, 2_400_000], Ok(2_400_000_000)),
        ([2_000_000, 2_400_000, 3_200_000], Err("tsc_unstable")),
        ([2_400_000, 0, 2_400_000], Err("tsc_unavailable")),
    ] {
        let mut io = model::new(fault::none);
        let initial = io.words;
        io.step = rates;
        assert_eq!(exercise(&mut io), expected);
        if expected.is_ok() {
            assert_eq!(io.reads, 6);
        }
        assert_eq!(io.words, initial);
        assert_eq!(
            io.writes,
            [
                (configuration, 1),
                (configuration, 0),
                (counter, 0),
                (counter + 4, 0)
            ]
        );
    }
}

#[test]
fn active_or_foreign_timers_and_changed_counter_refuse_before_writing() {
    for offset in [
        0, 4, 0x10, 0x14, 0x20, 0x24, 0xf0, 0xf4, 0x100, 0x104, 0x108, 0x10c, 0x110, 0x114, 0x120,
        0x124, 0x128, 0x12c, 0x130, 0x134, 0x140, 0x144, 0x148, 0x14c, 0x150, 0x154,
    ] {
        let mut io = model::new(fault::none);
        io.words[offset / 4] ^= 1;
        assert_eq!(exercise(&mut io), Err("hpet_busy"), "{offset:x}");
        assert_eq!(io.reads, 0);
        assert!(io.writes.is_empty());
    }
    let mut changed = model::new(fault::unstable_before_enable);
    assert_eq!(exercise(&mut changed), Err("hpet_busy"));
    assert!(changed.writes.is_empty());
}

#[test]
fn the_poll_budget_applies_even_after_a_successful_enable() {
    let mut io = model::new(fault::frozen);
    let initial = io.words;
    assert_eq!(exercise(&mut io), Err("hpet_stopped"));
    assert_eq!(io.reads, calibration_poll_limit + 1);
    assert_eq!(io.words, initial);
}

#[test]
fn failed_handoffs_cannot_return_a_frequency_or_write_a_live_counter() {
    for (failure, expected, writes) in [
        (fault::refused_enable, "enable_failed", 1),
        (fault::refused_stop, "restore_failed", 2),
        (fault::lost_low_write, "restore_failed", 4),
        (fault::legacy_changed, "restore_failed", 1),
        (fault::pending, "restore_failed", 2),
    ] {
        let mut io = model::new(failure);
        assert_eq!(exercise(&mut io), Err(expected), "{failure:?}");
        assert_eq!(io.writes.len(), writes, "{failure:?}");
    }
}
