#![forbid(unsafe_code)]
#![cfg_attr(not(test), allow(dead_code))]

//! Pure completion shape checks for the bounded four-boundary controller.
//! The runtime separately authenticates the task, saved frames and sealed call
//! authority. Result bits carry no Linux interpretation or mapping authority.
use super::scheduler_test::scheduler_frame;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum reply_error {
    sequence,
    phase,
    action,
    stage,
    reserved,
    length,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct completion {
    pub(super) action: u64,
    pub(super) sequence: u64,
    pub(super) result_bits: u64,
}

impl completion {
    pub(super) fn decode(
        current_sequence: u64,
        raw_calls: u64,
        caller_returns: u64,
        value: scheduler_frame,
    ) -> Result<Self, reply_error> {
        if current_sequence == 0 || value.destination_index != current_sequence {
            return Err(reply_error::sequence);
        }
        let expected_action = match (raw_calls, caller_returns) {
            (1, 0) => 0,
            (2, 1) => 0,
            (3, 2) => 0,
            (4, 3) => 2,
            _ => return Err(reply_error::phase),
        };
        if value.data != expected_action {
            return Err(reply_error::action);
        }
        if value.register_10 != 0 {
            return Err(reply_error::stage);
        }
        if value.register_8 != 0 || value.register_9 != 0 {
            return Err(reply_error::reserved);
        }
        Ok(Self {
            action: value.data,
            sequence: current_sequence,
            result_bits: value.source_index,
        })
    }
}

/// Native caller-read operation budget, not a pathname or image-size limit.
pub(super) const caller_read_capacity: usize = 4096;

/// Copy observations are admitted only while one of the three path-probe
/// invocations is suspended. This phase check supplies no caller authority.
pub(super) fn caller_read_phase(raw_calls: u64, caller_returns: u64) -> bool {
    matches!((raw_calls, caller_returns), (2, 1) | (3, 2) | (4, 3))
}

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
    fn caller_reads_require_an_unreturned_path_probe() {
        let admitted = [(2, 1), (3, 2), (4, 3)];
        for calls in [0, 1, 2, 3, 4, 5, u64::MAX] {
            for returns in [0, 1, 2, 3, 4, 5, u64::MAX] {
                assert_eq!(
                    caller_read_phase(calls, returns),
                    admitted.contains(&(calls, returns)),
                    "calls={calls}, returns={returns}"
                );
            }
        }
        // In particular, the first brk request and an already returned fourth
        // invocation cannot acquire the caller-copy path.
        assert!(!caller_read_phase(1, 0));
        assert!(!caller_read_phase(4, 4));
        assert!(!caller_read_phase(0, u64::MAX));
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

    #[test]
    fn accepts_four_phases_without_interpreting_result_bits() {
        for result in [0, 1, 0x8000_0000_0000_0000, u64::MAX] {
            for (raw_calls, returns, action) in [(1, 0, 0), (2, 1, 0), (3, 2, 0), (4, 3, 2)] {
                assert_eq!(
                    completion::decode(
                        u64::MAX,
                        raw_calls,
                        returns,
                        reply(u64::MAX, action, result)
                    ),
                    Ok(completion {
                        action,
                        sequence: u64::MAX,
                        result_bits: result
                    })
                );
            }
        }
    }

    #[test]
    fn stale_and_zero_sequences_do_not_change_the_supplied_frame() {
        for (calls, returns, action) in [(1, 0, 0), (2, 1, 0), (3, 2, 0), (4, 3, 2)] {
            for (current, supplied) in [
                (0, 0),
                (0, 1),
                (1, 0),
                (1, 2),
                (2, 1),
                (2, 3),
                (3, 2),
                (3, 4),
                (4, 3),
                (4, 5),
                (u64::MAX, 0),
                (u64::MAX, u64::MAX - 1),
            ] {
                let value = reply(supplied, action, 7);
                let before = frame_words(value);
                assert_eq!(
                    completion::decode(current, calls, returns, value),
                    Err(reply_error::sequence)
                );
                assert_eq!(frame_words(value), before);
            }
        }
    }

    #[test]
    fn invalid_phase_and_action_are_rejected_without_wrapping() {
        for calls in [0, 1, 2, 3, 4, 5, u64::MAX] {
            for returns in [0, 1, 2, 3, 4, u64::MAX] {
                if matches!((calls, returns), (1, 0) | (2, 1) | (3, 2) | (4, 3)) {
                    continue;
                }
                assert_eq!(
                    completion::decode(1, calls, returns, reply(1, 0, 0)),
                    Err(reply_error::phase)
                );
            }
        }
        for (calls, returns, accepted) in [(1, 0, 0), (2, 1, 0), (3, 2, 0), (4, 3, 2)] {
            for action in [0, 1, 2, 3, u64::MAX] {
                if action != accepted {
                    assert_eq!(
                        completion::decode(2, calls, returns, reply(2, action, 0)),
                        Err(reply_error::action)
                    );
                }
            }
        }
    }

    #[test]
    fn every_staged_or_reserved_word_rejects_without_changing_frame() {
        for (calls, returns, action) in [(1, 0, 0), (2, 1, 0), (3, 2, 0), (4, 3, 2)] {
            for field in 0..3 {
                for bad in [1, u64::MAX] {
                    let mut value = reply(2, action, 0xfedc_ba98_7654_3210);
                    let error = match field {
                        0 => {
                            value.register_10 = bad;
                            reply_error::stage
                        }
                        1 => {
                            value.register_8 = bad;
                            reply_error::reserved
                        }
                        _ => {
                            value.register_9 = bad;
                            reply_error::reserved
                        }
                    };
                    let before = frame_words(value);
                    assert_eq!(completion::decode(2, calls, returns, value), Err(error));
                    assert_eq!(frame_words(value), before);
                }
            }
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
