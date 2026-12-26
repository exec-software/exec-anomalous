#![forbid(unsafe_code)]
#![cfg_attr(not(test), allow(dead_code))]

//! Pure entry-budget, caller-copy shape and saved-frame helpers.
//! The runtime separately authenticates the task, saved frames and sealed call
//! authority. Result bits carry no Linux interpretation or mapping authority.
use super::interrupts::{pit_divisor, pit_input_hz};
use super::scheduler_test::scheduler_frame;
use crate::time::{boot_timebase, monotonic_instant};

const max_synchronous_entries: u64 = 10_000;
const max_consecutive_timer_entries: u64 = 10_000;

/// Both the retained mapping and the observation array must cover the
/// final held invocation, including transitions after the heap was granted.
pub(super) const echo_last_call: u64 = 36;
pub(super) const cat_last_call: u64 = 41;

/// The scheduler advances one dispatch for each side of each sealed call.
/// Account for intervening replies without relaxing identity or generation.
pub(super) fn follows_mapping(previous: [u64; 4], next: [u64; 4], steps: u64) -> bool {
    previous[..2] == next[..2]
        && previous[2].checked_add(1) == Some(previous[3])
        && steps
            .checked_mul(2)
            .and_then(|n| n.checked_sub(1))
            .and_then(|delta| previous[3].checked_add(delta))
            == Some(next[2])
        && next[2].checked_add(1) == Some(next[3])
}

/// Elapsed boot time at the resolution of the delivered PIT interrupts.
/// Keep the fractional period until the final division to avoid cumulative drift.
pub(super) fn elapsed_nanoseconds(instant: monotonic_instant) -> Option<u64> {
    if instant.timebase() != boot_timebase || instant.is_saturated() {
        return None;
    }
    let elapsed = u128::from(instant.tick())
        .checked_mul(u128::from(pit_divisor))?
        .checked_mul(1_000_000_000)?
        .checked_div(u128::from(pit_input_hz))?;
    u64::try_from(elapsed).ok()
}

/// Separate deterministic guest progress from timer delivery, which varies
/// with guest speed. Each runtime stops on the first exhausted allowance.
#[derive(Default)]
pub(super) struct entry_budget {
    total: u64,
    synchronous: u64,
    consecutive_timers: u64,
}

impl entry_budget {
    pub(super) fn record_synchronous(&mut self) -> bool {
        self.total += 1;
        self.synchronous += 1;
        self.consecutive_timers = 0;
        self.synchronous < max_synchronous_entries
    }

    pub(super) fn record_timer(&mut self) -> bool {
        self.total += 1;
        self.consecutive_timers += 1;
        self.consecutive_timers < max_consecutive_timer_entries
    }

    pub(super) const fn total(&self) -> u64 {
        self.total
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum reply_error {
    sequence,
    reserved,
    length,
}

/// Native caller-read operation budget, not a pathname or image-size limit.
pub(super) const caller_read_capacity: usize = 4096;

/// Inert op18 arguments. Exact current veil and sealed pending-call authority
/// must be authenticated separately before either checked copy. These addresses
/// are untrusted integers, including when this shape validation succeeds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct caller_read {
    pub(super) sequence: u64,
    pub(super) source: u64,
    pub(super) destination: u64,
    pub(super) length: usize,
}

impl caller_read {
    pub(super) fn decode(
        current_sequence: u64,
        value: scheduler_frame,
    ) -> Result<Self, reply_error> {
        if current_sequence == 0 || value.destination_index != current_sequence {
            return Err(reply_error::sequence);
        }
        // Unlike completion, op18 uses R10 as its byte count, not a stage token.
        if value.register_8 != 0 || value.register_9 != 0 {
            return Err(reply_error::reserved);
        }
        if !(1..=caller_read_capacity as u64).contains(&value.register_10) {
            return Err(reply_error::length);
        }
        Ok(Self {
            sequence: current_sequence,
            source: value.source_index,
            destination: value.data,
            length: value.register_10 as usize,
        })
    }
}

/// The fixed output follows the live return address on the original stack.
/// The caller-copy path independently verifies every translation and lease.
pub(super) fn stack_output_address(
    base: u64,
    bytes: u64,
    rsp: u64,
    address: u64,
    width: u64,
) -> bool {
    stack_output_at_offset(base, bytes, rsp, address, width, 8)
}

/// The caller may place the destination farther up its stack. The offset
/// is chosen by the measured profile, never by the service that stages data.
pub(super) fn stack_output_at_offset(
    base: u64,
    bytes: u64,
    rsp: u64,
    address: u64,
    width: u64,
    offset: u64,
) -> bool {
    width != 0
        && offset >= 8
        && rsp >= base
        && rsp.checked_add(offset) == Some(address)
        && base
            .checked_add(bytes)
            .is_some_and(|end| address.checked_add(width).is_some_and(|limit| limit <= end))
}

/// A short input delivery may populate only a bounded prefix. Validate the
/// caller’s entire requested buffer independently of the proposed result.
pub(super) fn input_delivery_fits(
    base: u64,
    extent: u64,
    address: u64,
    requested: u64,
    delivered: u64,
    capacity: usize,
) -> bool {
    delivered != 0
        && delivered <= capacity as u64
        && delivered <= requested
        && address >= base
        && address
            .checked_add(requested)
            .zip(base.checked_add(extent))
            .is_some_and(|(end, limit)| end <= limit)
}

/// Explicit normalized assembly-frame order; no pointer cast or padding read.
pub(super) fn frame_words(value: scheduler_frame) -> [u64; 22] {
    [
        value.accumulator,
        value.base,
        value.counter,
        value.data,
        value.frame_pointer,
        value.source_index,
        value.destination_index,
        value.register_8,
        value.register_9,
        value.register_10,
        value.register_11,
        value.register_12,
        value.register_13,
        value.register_14,
        value.register_15,
        value.vector,
        value.error_code,
        value.instruction_pointer,
        value.code_segment,
        value.flags,
        value.stack_pointer,
        value.stack_segment,
    ]
}

/// Replace only the result register after separate retained-frame admission.
pub(super) fn returned_frame(mut before: scheduler_frame, result: u64) -> scheduler_frame {
    before.accumulator = result;
    before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_clock_rounds_down_once_after_accumulating_pit_periods() {
        let elapsed = |ticks| elapsed_nanoseconds(monotonic_instant::new(boot_timebase, ticks));
        assert_eq!(elapsed(0), Some(0));
        assert_eq!(elapsed(1), Some(10_000_150));
        assert_eq!(elapsed(2), Some(20_000_301));
        assert_eq!(elapsed(100), Some(1_000_015_085));
        assert_eq!(
            elapsed(u64::from(pit_input_hz)),
            Some(u64::from(pit_divisor) * 1_000_000_000)
        );
    }

    #[test]
    fn boot_clock_checks_the_final_nanosecond_range_after_wide_conversion() {
        // The numerator exceeds u64 even for valid long-running clocks.
        let elapsed = |ticks| elapsed_nanoseconds(monotonic_instant::new(boot_timebase, ticks));
        assert_eq!(elapsed(1 << 32), Some(42_950_320_886_396_207));
        assert_eq!(elapsed(1_844_646_579_563), Some(18_446_744_073_700_169_798));
        assert_eq!(elapsed(1_844_646_579_564), None);
        assert_eq!(elapsed(u64::MAX), None);
    }

    #[test]
    fn boot_clock_refuses_other_timebases_and_saturated_samples() {
        use crate::time::{monotonic_clock, timebase_id};

        for other in [timebase_id::new(0, 2), timebase_id::new(1, 1)] {
            assert_eq!(elapsed_nanoseconds(monotonic_instant::new(other, 0)), None);
        }
        let mut clock = monotonic_clock::new(boot_timebase);
        clock.advance(u64::MAX);
        let saturated = clock.advance(1);
        assert!(saturated.is_saturated());
        assert_eq!(elapsed_nanoseconds(saturated), None);
    }

    #[test]
    fn stack_output_must_follow_the_return_address_and_fit_the_same_stack() {
        let base = 0x7fff_0000_0000;
        let bytes = 65536;
        let end = base + bytes;
        assert!(stack_output_address(base, bytes, end - 24, end - 16, 16));
        assert!(!stack_output_address(base, bytes, end - 23, end - 15, 16));
        assert!(!stack_output_address(base, bytes, base - 8, base, 16));
        assert!(!stack_output_address(base, bytes, base, base + 16, 16));
        assert!(!stack_output_address(base, bytes, base, base + 8, 0));
        assert!(!stack_output_address(base, bytes, base, base + 8, u64::MAX));
        assert!(!stack_output_address(base, u64::MAX, base, base + 8, 16));
        assert!(!stack_output_address(base, bytes, u64::MAX - 7, 0, 16));
    }

    #[test]
    fn retained_mapping_tracks_the_exact_number_of_completed_calls() {
        let mapping = [8, 0, 61, 62];
        let next = [8, 0, 63, 64];
        let later = [8, 0, 65, 66];
        assert!(follows_mapping(mapping, next, 1));
        assert!(follows_mapping(mapping, later, 2));
        assert!(!follows_mapping(mapping, next, 2));
        for steps in [0, 1, 3, u64::MAX] {
            assert!(!follows_mapping(mapping, later, steps));
        }
        for index in 0..4 {
            let mut changed = later;
            changed[index] ^= 1;
            assert!(!follows_mapping(mapping, changed, 2));
            let mut changed = mapping;
            changed[index] ^= 1;
            assert!(!follows_mapping(changed, later, 2));
        }
        assert!(!follows_mapping(
            [8, 0, u64::MAX - 1, u64::MAX],
            [8, 0, 0, 1],
            1
        ));
    }

    #[test]
    fn longer_stack_output_must_fit_in_full_above_the_return_address() {
        let base = 0x7fff_0000_0000;
        let bytes = 65536;
        let last = base + bytes - 144;
        let valid = |rsp, address| stack_output_address(base, bytes, rsp, address, 144);
        assert!(valid(0x7fff_0000_fae8, 0x7fff_0000_faf0));
        assert!(valid(base, base + 8));
        assert!(valid(last - 8, last));
        assert!(!valid(last - 7, last + 1));
        assert!(!valid(last - 8, last - 8));
        assert!(!valid(base - 8, base));
        // The smaller time reply would fit in this tail.
        assert!(stack_output_address(base, bytes, last, last + 8, 16));
        assert!(!valid(last, last + 8));
    }

    #[test]
    fn cat_status_cannot_substitute_the_other_stack_slot() {
        let base = 0x7fff_0000_0000;
        let rsp = base + 0xfa88;
        let output = base + 0xfb30;
        let valid = |sp, address| stack_output_at_offset(base, 65536, sp, address, 144, 0xa8);
        assert!(valid(rsp, output));
        assert!(!valid(rsp, rsp + 8));
        assert!(!stack_output_address(base, 65536, rsp, output, 144));
        assert!(!valid(base - 1, base + 0xa7));
        assert!(!valid(u64::MAX - 0xa7, 0));
        let last = base + 65536 - 144;
        assert!(valid(last - 0xa8, last));
        assert!(!valid(last - 0xa7, last + 1));
        for delta in 0..8 {
            assert!(!stack_output_at_offset(
                base,
                65536,
                rsp,
                rsp + delta,
                144,
                delta
            ));
        }
    }

    #[test]
    fn short_input_still_requires_the_complete_heap_buffer() {
        let base = 6u64 << 30;
        let end = base + (1 << 20);
        let size = 131072;
        let valid = |address, count, result| {
            input_delivery_fits(base, end - base, address, count, result, 144)
        };
        for length in [1, 4, 13, 144] {
            assert!(valid(base + 4096, size, length));
            assert!(valid(end - size, size, length));
            assert!(!valid(end - size + 1, size, length));
            assert!(!valid(base - 1, size, length));
            assert!(!valid(base, length - 1, length));
            assert!(!valid(u64::MAX, size, length));
            assert!(!valid(base, u64::MAX, length));
            assert!(!input_delivery_fits(
                base,
                u64::MAX,
                base,
                size,
                length,
                144
            ));
        }
        for length in [0, 145, u64::MAX] {
            assert!(!valid(base, size, length));
        }
    }

    #[test]
    fn entry_budget_allows_more_than_the_old_total_with_synchronous_progress() {
        let mut budget = entry_budget::default();
        for _ in 1..max_consecutive_timer_entries {
            assert!(budget.record_timer());
        }
        assert!(budget.record_synchronous());
        for _ in 1..max_consecutive_timer_entries {
            assert!(budget.record_timer());
        }
        assert_eq!(budget.total(), 2 * max_consecutive_timer_entries - 1);
        assert!(!budget.record_timer());
    }

    #[test]
    fn entry_budget_never_replenishes_synchronous_entries() {
        let mut budget = entry_budget::default();
        for _ in 1..max_synchronous_entries {
            assert!(budget.record_synchronous());
            assert!(budget.record_timer());
        }
        assert_eq!(budget.total(), 2 * (max_synchronous_entries - 1));
        assert!(!budget.record_synchronous());
    }

    fn distinct_frame() -> scheduler_frame {
        scheduler_frame {
            accumulator: 0x8000,
            base: 0x8001,
            counter: 0x8002,
            data: 0x8003,
            frame_pointer: 0x8004,
            source_index: 0x8005,
            destination_index: 0x8006,
            register_8: 0x8007,
            register_9: 0x8008,
            register_10: 0x8009,
            register_11: 0x800a,
            register_12: 0x800b,
            register_13: 0x800c,
            register_14: 0x800d,
            register_15: 0x800e,
            vector: 0x800f,
            error_code: 0x8010,
            instruction_pointer: 0x8011,
            code_segment: 0x8012,
            flags: 0x8013,
            stack_pointer: 0x8014,
            stack_segment: 0x8015,
        }
    }

    fn reply(sequence: u64, action: u64, result: u64) -> scheduler_frame {
        let mut value = distinct_frame();
        value.destination_index = sequence;
        value.source_index = result;
        value.data = action;
        value.register_8 = 0;
        value.register_9 = 0;
        value.register_10 = 0;
        value
    }

    #[test]
    fn every_saved_word_is_ordered_and_only_the_result_changes() {
        let before = distinct_frame();
        let expected = core::array::from_fn(|index| 0x8000 + index as u64);
        assert_eq!(frame_words(before), expected);
        for result in [0, 1, 0x8000, 0x8000_0000_0000_0000, u64::MAX] {
            let after = frame_words(returned_frame(before, result));
            assert_eq!(after[0], result);
            assert_eq!(after[1..], expected[1..]);
            assert_eq!(frame_words(before), expected);
        }
    }

    fn read_request(sequence: u64, source: u64, destination: u64, length: u64) -> scheduler_frame {
        let mut value = reply(sequence, destination, source);
        value.accumulator = 18;
        value.register_10 = length;
        value
    }

    #[test]
    fn caller_read_accepts_exact_budget_without_conferring_pointer_authority() {
        for length in [1, 255, 256, 257, 4095, 4096] {
            for (source, destination) in [(0, 0), (1, 2), (u64::MAX, u64::MAX)] {
                let value = read_request(u64::MAX, source, destination, length);
                let before = frame_words(value);
                assert_eq!(
                    caller_read::decode(u64::MAX, value),
                    Ok(caller_read {
                        sequence: u64::MAX,
                        source,
                        destination,
                        length: length as usize,
                    })
                );
                assert_eq!(frame_words(value), before);
            }
        }
    }

    #[test]
    fn caller_read_rejects_stale_zero_and_wrong_sequence_without_touching_frame() {
        for (current, supplied) in [
            (0, 0),
            (0, 1),
            (2, 0),
            (2, 1),
            (3, 2),
            (2, 3),
            (4, 3),
            (3, 4),
        ] {
            let value = read_request(supplied, 0x1000, 0x2000, 1);
            let before = frame_words(value);
            assert_eq!(
                caller_read::decode(current, value),
                Err(reply_error::sequence)
            );
            assert_eq!(frame_words(value), before);
        }
    }

    #[test]
    fn caller_read_rejects_zero_oversized_and_each_reserved_argument() {
        for length in [0, 4097, 1 << 32, u64::MAX] {
            let value = read_request(2, 0x1000, 0x2000, length);
            let before = frame_words(value);
            assert_eq!(caller_read::decode(2, value), Err(reply_error::length));
            assert_eq!(frame_words(value), before);
        }
        for register in [8, 9] {
            for bad in [1, u64::MAX] {
                let mut value = read_request(2, 0x1000, 0x2000, 4096);
                if register == 8 {
                    value.register_8 = bad;
                } else {
                    value.register_9 = bad;
                }
                let before = frame_words(value);
                assert_eq!(caller_read::decode(2, value), Err(reply_error::reserved));
                assert_eq!(frame_words(value), before);
            }
        }
    }
}
