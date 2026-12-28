//! Nonblocking getrandom probes in the pinned Linux and Android profiles.
//! Echo and cat still receive ENOSYS. Bionic can propose a fixed caller span
//! without supplying or receiving any entropy bytes through this policy.

use crate::invocation;

const enosys: u64 = (-38i64) as u64;

/// Match only the query following the committed stack-limit reply.
pub fn unsupported_getrandom(request: invocation, acknowledged: u64) -> Option<u64> {
    let [destination, length, flags, ..] = request.arguments();
    (request.sequence() == 26
        && acknowledged == 25
        && request.number() == 318
        && destination == 0x1_0020_b178
        && length == 8
        && flags == 1)
        .then_some(enosys)
}

/// Only Bionic's exact stack request after the accepted faccessat reply.
/// The controller separately authenticates the writable caller extent.
pub fn android_getrandom(request: invocation, acknowledged: u64) -> Option<u64> {
    let [destination, length, flags, ..] = request.arguments();
    (acknowledged == 7
        && request.sequence() == 8
        && request.number() == 318
        && destination == 0x7fff_0000_e8c0
        && length == 40
        && flags == 1)
        .then_some(destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [0x1_0020_b178, 8, 1, 0x1_001a_7e80, 0, 0];

    #[test]
    fn android_matches_only_the_nonblocking_stack_request_after_access() {
        let args = [0x7fff_0000_e8c0, 40, 1, 0xffff_ffff, 1, 0x6019_c8b8];
        for unused in [[0; 3], [u64::MAX; 3], [args[3], args[4], args[5]]] {
            let mut words = args;
            words[3..].copy_from_slice(&unused);
            let request = invocation::new(8, 318, words).unwrap();
            assert_eq!(android_getrandom(request, 7), Some(args[0]));
            assert_eq!(unsupported_getrandom(request, 7), None);
        }
        for (sequence, number, acknowledged) in [
            (7, 318, 7),
            (9, 318, 7),
            (8 | (1 << 32), 318, 7),
            (8, 269, 7),
            (8, 318 | (1 << 32), 7),
            (8, 318, 6),
            (8, 318, 8),
            (8, 318, 7 | (1 << 32)),
        ] {
            let request = invocation::new(sequence, number, args).unwrap();
            assert_eq!(android_getrandom(request, acknowledged), None);
        }
        for index in 0..3 {
            for bit in 0..64 {
                let mut changed = args;
                changed[index] ^= 1 << bit;
                let request = invocation::new(8, 318, changed).unwrap();
                assert_eq!(android_getrandom(request, 7), None);
            }
        }
    }

    #[test]
    fn the_observed_echo_probe_gets_a_full_width_error() {
        let mut other = pinned;
        other[3..].copy_from_slice(&[0, u64::MAX, 1]);
        for args in [pinned, other] {
            let query = invocation::new(26, 318, args).unwrap();
            assert_eq!(
                unsupported_getrandom(query, 25),
                Some(0xffff_ffff_ffff_ffda)
            );
        }
    }

    #[test]
    fn require_the_stack_reply_and_exact_successor() {
        for (sequence, number, acknowledged) in [
            (25, 318, 24),
            (27, 318, 26),
            ((1 << 32) | 26, 318, 25),
            (26, 231, 25),
            (26, (1 << 32) | 318, 25),
            (26, 318, 24),
            (26, 318, 26),
            (26, 318, (1 << 32) | 25),
        ] {
            let query = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(unsupported_getrandom(query, acknowledged), None);
        }
    }

    #[test]
    fn reject_a_changed_buffer_size_or_flag_word() {
        for (slot, value) in [
            (0, 0),
            (0, pinned[0] - 8),
            (0, pinned[0] + 1),
            (0, pinned[0] & 0xffff_ffff),
            (1, 0),
            (1, 7),
            (1, 9),
            (1, (1 << 32) | 8),
            (2, 0),
            (2, 3),
            (2, (1 << 32) | 1),
        ] {
            let mut args = pinned;
            args[slot] = value;
            let query = invocation::new(26, 318, args).unwrap();
            assert_eq!(unsupported_getrandom(query, 25), None);
        }
    }
}
