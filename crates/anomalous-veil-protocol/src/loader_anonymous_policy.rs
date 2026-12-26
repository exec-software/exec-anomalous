//! Recognize the pinned loader and libc fallback anonymous mappings.
//!
//! The embedding authenticates caller identity and the last committed reply.
//! Only the native owner can publish backing and complete a scheduler reply.

use crate::invocation;

pub const anonymous_mapping_sequence: u64 = 17;
const close_sequence: u64 = 16;
const mapping_length: u64 = 8192;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum anonymous_mapping_permissions {
    user_read_write_no_execute,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct anonymous_mapping_intent {
    sequence: u64,
    byte_length: u64,
}

impl anonymous_mapping_intent {
    pub const fn sequence(self) -> u64 {
        self.sequence
    }

    pub const fn byte_length(self) -> u64 {
        self.byte_length
    }

    pub const fn permissions(self) -> anonymous_mapping_permissions {
        anonymous_mapping_permissions::user_read_write_no_execute
    }
}

pub fn anonymous_mapping(
    request: invocation,
    acknowledged_sequence: u64,
) -> Option<anonymous_mapping_intent> {
    if acknowledged_sequence != close_sequence
        || request.sequence() != anonymous_mapping_sequence
        || request.number() != 9
        || request.arguments() != [0, mapping_length, 3, 0x22, u64::from(u32::MAX), 0]
    {
        return None;
    }
    Some(anonymous_mapping_intent {
        sequence: request.sequence(),
        byte_length: mapping_length,
    })
}

/// After the refused brk growth, libc requests one MiB of private RW data.
/// Propose the pinned address only for the observed fallback. The kernel
/// must commit its zero-filled, non-executable backing before resumption.
pub fn fallback_heap_mapping(request: invocation, acknowledged_sequence: u64) -> Option<u64> {
    (acknowledged_sequence == 30
        && request.sequence() == 31
        && request.number() == 9
        && request.arguments() == [0, 1 << 20, 3, 0x22, u64::from(u32::MAX), 0])
    .then_some(6 << 30)
}

/// Retain the original name for callers of the echo-only proof.
pub use fallback_heap_mapping as echo_heap_mapping;

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> invocation {
        invocation::new(17, 9, [0, 8192, 3, 34, 4294967295, 0]).unwrap()
    }

    const fallback_arguments: [u64; 6] = [0, 1_048_576, 3, 34, 0xffff_ffff, 0];

    #[test]
    fn only_the_exact_libc_fallback_proposes_the_heap_base() {
        let packet = invocation::new(31, 9, fallback_arguments).unwrap().encode();
        let echo = invocation::decode(&packet).unwrap();
        assert_eq!(fallback_heap_mapping(echo, 30), Some(0x1_8000_0000));
        assert_eq!(anonymous_mapping(echo, 30), None);
        assert_eq!(fallback_heap_mapping(request(), 16), None);
        for acknowledged in [0, 16, 29, 31, (1 << 32) | 30, u64::MAX] {
            assert_eq!(fallback_heap_mapping(echo, acknowledged), None);
        }
        for (sequence, number) in [
            (17, 9),
            (30, 9),
            (32, 9),
            ((1 << 32) | 31, 9),
            (31, 12),
            (31, (1 << 32) | 9),
        ] {
            let changed = invocation::new(sequence, number, fallback_arguments).unwrap();
            assert_eq!(fallback_heap_mapping(changed, 30), None);
        }
    }

    #[test]
    fn libc_fallback_checks_every_argument_at_full_width() {
        for index in 0..fallback_arguments.len() {
            for bit in 0..64 {
                let mut arguments = fallback_arguments;
                arguments[index] ^= 1 << bit;
                let changed = invocation::new(31, 9, arguments).unwrap();
                assert_eq!(fallback_heap_mapping(changed, 30), None);
            }
        }
        for (slot, value) in [(0, 0x1_8000_0000), (1, 8192), (3, 0x32), (4, u64::MAX)] {
            let mut arguments = fallback_arguments;
            arguments[slot] = value;
            let changed = invocation::new(31, 9, arguments).unwrap();
            assert_eq!(fallback_heap_mapping(changed, 30), None);
        }
    }

    #[test]
    fn exact_pinned_packet_proposes_unplaced_user_data() {
        let packet = request().encode();
        let intent = anonymous_mapping(invocation::decode(&packet).unwrap(), 16).unwrap();
        assert_eq!(intent.sequence(), 17);
        assert_eq!(intent.byte_length(), 8192);
        assert_eq!(
            intent.permissions(),
            anonymous_mapping_permissions::user_read_write_no_execute
        );
    }

    #[test]
    fn mismatched_request_and_acknowledgement_remain_unsupported() {
        for acknowledgement in [0, 15, 17, (1 << 32) | 16, u64::MAX] {
            assert_eq!(anonymous_mapping(request(), acknowledgement), None);
        }
        for (sequence, number) in [(16, 9), (18, 9), (17, 3), (17, (1 << 32) | 9)] {
            let changed = invocation::new(sequence, number, request().arguments()).unwrap();
            assert_eq!(anonymous_mapping(changed, 16), None);
        }
    }

    #[test]
    fn every_foreign_argument_is_exact() {
        for (index, value) in [
            (0, 1),
            (0, 0x1_0020_6000),
            (1, 0),
            (1, 8191),
            (1, 8193),
            (1, u64::MAX),
            (2, 1),
            (2, 7),
            (2, (1 << 32) | 3),
            (3, 2),
            (3, 0x32),
            (3, (1 << 32) | 0x22),
            (4, 3),
            (4, 0xffff_fffe),
            (4, 0x1_ffff_ffff),
            (4, u64::MAX),
            (5, 1),
            (5, 4096),
        ] {
            let mut arguments = request().arguments();
            arguments[index] = value;
            let changed = invocation::new(17, 9, arguments).unwrap();
            assert_eq!(anonymous_mapping(changed, 16), None);
        }
    }
}
