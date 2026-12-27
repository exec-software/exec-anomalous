//! Translate the pinned programs' monotonic samples into a Linux timespec.
//! The native clock returns an elapsed duration, with no caller address.

use crate::{invocation, native_status};

const nanoseconds_per_second: u64 = 1_000_000_000;

/// The two observed CLOCK_MONOTONIC calls share a destination. Each one
/// requires the immediate predecessor to have committed.
pub fn monotonic_destination(request: invocation, acknowledged: u64) -> Option<u64> {
    destination_at(request, acknowledged, 0x7fff_0000_fba0)
}

/// Cat runs libc's same fallback path with a different active stack frame.
pub fn cat_monotonic_destination(request: invocation, acknowledged: u64) -> Option<u64> {
    destination_at(request, acknowledged, 0x7fff_0000_f990)
}

fn destination_at(request: invocation, acknowledged: u64, expected: u64) -> Option<u64> {
    let [clock, destination, ..] = request.arguments();
    (matches!(request.sequence(), 27 | 28)
        && acknowledged == request.sequence() - 1
        && request.number() == 228
        && clock == 1
        && destination == expected)
        .then_some(destination)
}

/// Linux x86-64 uses two signed, little-endian 64-bit words. Split before
/// converting so every native u64 duration fits, including the final second.
pub fn timespec(
    pending_sequence: u64,
    status: u64,
    returned_sequence: u64,
    elapsed_ns: u64,
) -> Option<[u8; 16]> {
    if !matches!(pending_sequence, 27 | 28)
        || status != native_status::ok as u64
        || returned_sequence != pending_sequence
    {
        return None;
    }
    let seconds = i64::try_from(elapsed_ns / nanoseconds_per_second).ok()?;
    let nanos = i64::try_from(elapsed_ns % nanoseconds_per_second).ok()?;
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&seconds.to_le_bytes());
    bytes[8..].copy_from_slice(&nanos.to_le_bytes());
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [1, 0x7fff_0000_fba0, 1, 0x1_001a_7e80, 0, 0];

    #[test]
    fn cat_clock_requires_its_own_stack_buffer_and_the_current_predecessor() {
        let cat = [1, 0x7fff_0000_f990, 1, 0x1_001a_7f50, 0, 0];
        for seq in [27, 28] {
            let query = invocation::new(seq, 228, cat).unwrap();
            assert_eq!(cat_monotonic_destination(query, seq - 1), Some(cat[1]));
            assert_eq!(monotonic_destination(query, seq - 1), None);
            for ack in [seq, seq - 2, (1 << 32) | (seq - 1)] {
                assert_eq!(cat_monotonic_destination(query, ack), None);
            }
            for args in [pinned, [1, cat[1] + 1, 0, 0, 0, 0], [0, cat[1], 0, 0, 0, 0]] {
                let wrong = invocation::new(seq, 228, args).unwrap();
                assert_eq!(cat_monotonic_destination(wrong, seq - 1), None);
            }
        }
    }

    #[test]
    fn accepts_only_the_echo_clock_and_destination_and_ignores_unused_registers() {
        assert_eq!(crate::caller_monotonic_operation, 41);
        for args in [pinned, [1, pinned[1], u64::MAX, 0, 5, 1]] {
            for call in [27, 28] {
                let query = invocation::new(call, 228, args).unwrap();
                assert_eq!(monotonic_destination(query, call - 1), Some(pinned[1]));
            }
        }
        for (index, value) in [
            (0, 0),
            (0, 2),
            (0, (1 << 32) | 1),
            (1, 0),
            (1, 0x7fff_0000_fa90),
            (1, pinned[1] + 1),
            (1, pinned[1] - 8),
            (1, pinned[1] & 0xffff_ffff),
        ] {
            let mut args = pinned;
            args[index] = value;
            for call in [27, 28] {
                let query = invocation::new(call, 228, args).unwrap();
                assert_eq!(monotonic_destination(query, call - 1), None);
            }
        }
    }

    #[test]
    fn requires_the_acknowledged_predecessor_and_exact_syscall() {
        for (number, call, acknowledged) in [
            (227, 27, 26),
            ((1 << 32) | 228, 27, 26),
            (228, 26, 25),
            (228, 28, 26),
            (228, 28, 28),
            (228, 29, 28),
            (228, (1 << 32) | 27, 26),
            (228, 27, 25),
            (228, 27, 27),
            (228, 27, (1 << 32) | 26),
        ] {
            let query = invocation::new(call, number, pinned).unwrap();
            assert_eq!(monotonic_destination(query, acknowledged), None);
        }
    }

    #[test]
    fn only_a_successful_matching_sample_can_be_encoded() {
        for call in [27, 28] {
            for status in [1, 2, 3, 4, 5, 6, 7, 1 << 32, u64::MAX] {
                assert_eq!(timespec(call, status, call, 123), None);
            }
            for other in [0, 26, 29, (1 << 32) | call] {
                assert_eq!(timespec(call, 0, other, 123), None);
                assert_eq!(timespec(other, 0, other, 123), None);
            }
        }
    }

    #[test]
    fn consecutive_reads_cannot_exchange_samples_even_when_the_tick_is_equal() {
        let first = timespec(27, 0, 27, 123).unwrap();
        assert_eq!(timespec(28, 0, 28, 123), Some(first));
        assert_eq!(timespec(28, 0, 27, 123), None);
        assert_eq!(timespec(27, 0, 28, 123), None);
    }

    #[test]
    fn splits_native_nanoseconds_into_signed_little_endian_linux_words() {
        for (elapsed, seconds, nanos) in [
            (0, 0i64, 0i64),
            (1, 0, 1),
            (999_999_999, 0, 999_999_999),
            (1_000_000_000, 1, 0),
            (1_000_000_001, 1, 1),
            (u64::MAX, 18_446_744_073, 709_551_615),
        ] {
            let bytes = timespec(27, 0, 27, elapsed).unwrap();
            assert_eq!(bytes[..8], seconds.to_le_bytes());
            assert_eq!(bytes[8..], nanos.to_le_bytes());
        }
    }
}
