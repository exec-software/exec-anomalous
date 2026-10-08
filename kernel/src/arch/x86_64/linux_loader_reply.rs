#![forbid(unsafe_code)]
#![cfg_attr(not(test), allow(dead_code))]

//! Pure completion shape checks for the bounded two-boundary controller.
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
            (2, 1) => 2,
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
    fn accepts_both_phases_without_interpreting_result_bits() {
        for result in [0, 1, 0x8000_0000_0000_0000, u64::MAX] {
            for (raw_calls, returns, action) in [(1, 0, 0), (2, 1, 2)] {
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
        for (current, supplied) in [(0, 0), (0, 1), (2, 0), (2, 1), (1, 2), (1, u64::MAX)] {
            let value = reply(supplied, 2, 7);
            let before = frame_words(value);
            assert_eq!(
                completion::decode(current, 2, 1, value),
                Err(reply_error::sequence)
            );
            assert_eq!(frame_words(value), before);
        }
    }

    #[test]
    fn invalid_phase_and_action_are_rejected_without_wrapping() {
        for calls in [0, 1, 2, 3, u64::MAX] {
            for returns in [0, 1, 2, u64::MAX] {
                if matches!((calls, returns), (1, 0) | (2, 1)) {
                    continue;
                }
                assert_eq!(
                    completion::decode(1, calls, returns, reply(1, 0, 0)),
                    Err(reply_error::phase)
                );
            }
        }
        for (calls, returns, accepted) in [(1, 0, 0), (2, 1, 2)] {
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
        for (calls, returns, action) in [(1, 0, 0), (2, 1, 2)] {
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
}
