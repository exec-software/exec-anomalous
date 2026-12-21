//! Translate the pinned echo launch's monotonic sample into a Linux timespec.
//! The native clock returns an elapsed duration, with no caller address.

use crate::{invocation, native_status};

const sequence: u64 = 27;
const nanoseconds_per_second: u64 = 1_000_000_000;

/// Admit only the observed CLOCK_MONOTONIC query after the entropy probe.
pub fn monotonic_destination(request: invocation, acknowledged: u64) -> Option<u64> {
    let [clock, destination, ..] = request.arguments();
    (request.sequence() == sequence
        && acknowledged == sequence - 1
        && request.number() == 228
        && clock == 1
        && destination == 0x7fff_0000_fba0)
        .then_some(destination)
}

/// Linux x86-64 uses two signed, little-endian 64-bit words. Split before
/// converting so every native u64 duration fits, including the final second.
pub fn timespec(status: u64, returned_sequence: u64, elapsed_ns: u64) -> Option<[u8; 16]> {
    if status != native_status::ok as u64 || returned_sequence != sequence {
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
    fn accepts_only_the_echo_clock_and_destination_and_ignores_unused_registers() {
        assert_eq!(crate::caller_monotonic_operation, 41);
        for args in [pinned, [1, pinned[1], u64::MAX, 0, 5, 1]] {
            let query = invocation::new(27, 228, args).unwrap();
            assert_eq!(monotonic_destination(query, 26), Some(pinned[1]));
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
            let query = invocation::new(27, 228, args).unwrap();
            assert_eq!(monotonic_destination(query, 26), None);
        }
    }

    #[test]
    fn requires_the_acknowledged_entropy_probe_and_exact_syscall() {
        for (number, call, acknowledged) in [
            (227, 27, 26),
            ((1 << 32) | 228, 27, 26),
            (228, 26, 25),
            (228, 28, 27),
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
        for status in [1, 2, 3, 4, 5, 6, 7, 1 << 32, u64::MAX] {
            assert_eq!(timespec(status, 27, 123), None);
        }
        for other in [0, 26, 28, (1 << 32) | 27] {
            assert_eq!(timespec(0, other, 123), None);
        }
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
            let bytes = timespec(0, 27, elapsed).unwrap();
            assert_eq!(bytes[..8], seconds.to_le_bytes());
            assert_eq!(bytes[8..], nanos.to_le_bytes());
        }
    }
}
