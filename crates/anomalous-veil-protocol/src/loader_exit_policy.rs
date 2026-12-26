//! Final userspace boundary for the pinned, single-task x86-64 image.

use crate::{completion, completion_action, invocation};

/// Accept only the observed successful exit after the stack-limit copyout.
/// The other five argument registers have no meaning for exit_group.
pub fn exit_group(request: invocation, acknowledged: u64) -> Option<completion> {
    successful_exit(request, acknowledged, 26)
}

/// Echo finishes only after both output streams have closed.
pub fn echo_exit_group(request: invocation, acknowledged: u64) -> Option<completion> {
    successful_exit(request, acknowledged, 36)
}

/// Cat closes the input and both output streams after its EOF observation.
pub fn cat_exit_group(request: invocation, acknowledged: u64) -> Option<completion> {
    successful_exit(request, acknowledged, 41)
}

fn successful_exit(request: invocation, acknowledged: u64, sequence: u64) -> Option<completion> {
    (request.sequence() == sequence
        && acknowledged == sequence - 1
        && request.number() == 231
        && request.arguments()[0] == 0)
        .then_some(completion {
            result_bits: 0,
            action: completion_action::retire_caller,
            stage_token: 0,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cat_requires_zero_exit_after_all_three_closes() {
        let request = invocation::new(41, 231, [0, 1, u64::MAX, 3, 4, 5]).unwrap();
        assert_eq!(
            cat_exit_group(request, 40),
            Some(completion {
                result_bits: 0,
                action: completion_action::retire_caller,
                stage_token: 0,
            })
        );
        assert_eq!(exit_group(request, 40), None);
        assert_eq!(echo_exit_group(request, 40), None);
        for (seq, number, status, ack) in [
            (26, 231, 0, 25),
            (36, 231, 0, 35),
            (40, 231, 0, 39),
            (42, 231, 0, 41),
            (41 | (1 << 32), 231, 0, 40),
            (41, 60, 0, 40),
            (41, 231 | (1 << 32), 0, 40),
            (41, 231, 1, 40),
            (41, 231, 256, 40),
            (41, 231, 1 << 32, 40),
            (41, 231, 0, 39),
            (41, 231, 0, 41),
            (41, 231, 0, 40 | (1 << 32)),
        ] {
            let request = invocation::new(seq, number, [status, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(cat_exit_group(request, ack), None);
        }
    }

    #[test]
    fn successful_exit_retires_without_a_return_or_staged_effect() {
        let pinned = [
            0,
            (-120i64) as u64,
            231,
            0x7fff_0000_fc4f,
            0x7fff_0000_fcb8,
            0,
        ];
        for args in [pinned, [0, 1, 2, 3, 4, u64::MAX]] {
            let request = invocation::new(26, 231, args).unwrap();
            assert_eq!(
                exit_group(request, 25),
                Some(completion {
                    result_bits: 0,
                    action: completion_action::retire_caller,
                    stage_token: 0,
                })
            );
            assert_eq!(request.arguments(), args);
        }
    }

    #[test]
    fn refuses_other_exits_nonzero_status_and_incomplete_history() {
        for (sequence, number, status, acknowledged) in [
            (25, 231, 0, 24),
            (27, 231, 0, 26),
            ((1 << 32) | 26, 231, 0, 25),
            (26, 60, 0, 25),
            (26, (1 << 32) | 231, 0, 25),
            (26, 231, 1, 25),
            (26, 231, 256, 25),
            (26, 231, 1 << 32, 25),
            (26, 231, 0, 24),
            (26, 231, 0, 26),
            (26, 231, 0, (1 << 32) | 25),
        ] {
            let request = invocation::new(sequence, number, [status, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(exit_group(request, acknowledged), None);
        }
    }

    #[test]
    fn echo_exit_requires_its_last_stream_close_and_zero_status() {
        for args in [[0; 6], [0, 1, u64::MAX, 2, 3, 4]] {
            let request = invocation::new(36, 231, args).unwrap();
            assert_eq!(
                echo_exit_group(request, 35),
                Some(completion {
                    result_bits: 0,
                    action: completion_action::retire_caller,
                    stage_token: 0,
                })
            );
            assert_eq!(exit_group(request, 35), None);
        }
        for (sequence, number, status, acknowledged) in [
            (26, 231, 0, 25),
            (35, 231, 0, 34),
            (37, 231, 0, 36),
            ((1 << 32) | 36, 231, 0, 35),
            (36, 60, 0, 35),
            (36, (1 << 32) | 231, 0, 35),
            (36, 231, 1, 35),
            (36, 231, 256, 35),
            (36, 231, 1 << 32, 35),
            (36, 231, 0, 34),
            (36, 231, 0, 36),
            (36, 231, 0, (1 << 32) | 35),
        ] {
            let request = invocation::new(sequence, number, [status, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(echo_exit_group(request, acknowledged), None);
        }
    }
}
