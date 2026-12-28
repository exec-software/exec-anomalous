//! Recognize the pinned Linux and Android anonymous mapping requests.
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

// Bionic's x86-64 wrapper writes the unused descriptor through R8D,
// zero-extending it. Keep every argument and the immediate receipt in
// the comparison, including the unrounded byte count of the second call.
#[inline(never)]
fn android_mapping(
    request: &invocation,
    acknowledged_sequence: u64,
    sequence: u64,
    byte_length: u64,
) -> Option<anonymous_mapping_intent> {
    let [0, length, 3, 0x22, 0xffff_ffff, 0] = request.arguments() else {
        return None;
    };
    (acknowledged_sequence == sequence - 1
        && request.sequence() == sequence
        && request.number() == 9
        && length == byte_length)
        .then_some(anonymous_mapping_intent {
            sequence,
            byte_length,
        })
}

/// Bionic allocates three pages for temporary TLS after the gettid reply.
pub fn android_thread_storage(
    request: invocation,
    acknowledged_sequence: u64,
) -> Option<anonymous_mapping_intent> {
    android_mapping(&request, acknowledged_sequence, 4, 12_288)
}

/// The random state uses 1,104 bytes of a page after getrandom.
pub fn android_second_mapping(
    request: invocation,
    acknowledged_sequence: u64,
) -> Option<anonymous_mapping_intent> {
    android_mapping(&request, acknowledged_sequence, 9, 1104)
}

/// The ordinary policy reply precedes the 48 KiB additional stacks.
pub fn android_stack_mapping(
    request: invocation,
    acknowledged_sequence: u64,
) -> Option<anonymous_mapping_intent> {
    android_mapping(&request, acknowledged_sequence, 12, 49_152)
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
    fn android_tls_requires_the_exact_call_after_gettid() {
        let arguments = [0, 12_288, 3, 0x22, 0xffff_ffff, 0];
        let mapping = invocation::new(4, 9, arguments).unwrap();
        let intent = android_thread_storage(mapping, 3).unwrap();
        assert_eq!(intent.sequence(), 4);
        assert_eq!(intent.byte_length(), 12_288);
        assert_eq!(
            intent.permissions(),
            anonymous_mapping_permissions::user_read_write_no_execute
        );
        assert_eq!(anonymous_mapping(mapping, 16), None);
        assert_eq!(android_thread_storage(request(), 3), None);
        for prior in [0, 2, 4, (1 << 32) | 3] {
            assert_eq!(android_thread_storage(mapping, prior), None);
        }
        for (seq, nr) in [
            (3, 9),
            (5, 9),
            ((1 << 32) | 4, 9),
            (4, 218),
            (4, (1 << 32) | 9),
        ] {
            let changed = invocation::new(seq, nr, arguments).unwrap();
            assert_eq!(android_thread_storage(changed, 3), None);
        }
        for index in 0..arguments.len() {
            for bit in 0..64 {
                let mut changed = arguments;
                changed[index] ^= 1 << bit;
                let query = invocation::new(4, 9, changed).unwrap();
                assert_eq!(android_thread_storage(query, 3), None);
            }
        }
    }

    #[test]
    fn android_second_mapping_requires_getrandom_and_preserves_the_requested_length() {
        let args = [0, 1104, 3, 0x22, 0xffff_ffff, 0];
        let request = invocation::new(9, 9, args).unwrap();
        let intent = android_second_mapping(request, 8).unwrap();
        assert_eq!(intent.sequence(), 9);
        assert_eq!(intent.byte_length(), 1104);
        assert_eq!(
            intent.permissions(),
            anonymous_mapping_permissions::user_read_write_no_execute
        );
        assert_eq!(android_thread_storage(request, 3), None);
        for (sequence, number, ack) in [
            (4, 9, 3),
            (8, 9, 8),
            (10, 9, 8),
            (9 | (1 << 32), 9, 8),
            (9, 318, 8),
            (9, 9 | (1 << 32), 8),
            (9, 9, 7),
            (9, 9, 9),
            (9, 9, 8 | (1 << 32)),
        ] {
            let changed = invocation::new(sequence, number, args).unwrap();
            assert_eq!(android_second_mapping(changed, ack), None);
        }
        for length in [0, 1103, 1105, 4096, 12_288] {
            let mut changed = args;
            changed[1] = length;
            let query = invocation::new(9, 9, changed).unwrap();
            assert_eq!(android_second_mapping(query, 8), None);
        }
        for index in 0..args.len() {
            for bit in 0..64 {
                let mut changed = args;
                changed[index] ^= 1 << bit;
                let query = invocation::new(9, 9, changed).unwrap();
                assert_eq!(android_second_mapping(query, 8), None);
            }
        }
    }

    #[test]
    fn android_additional_stacks_require_the_scheduler_receipt_and_exact_mapping() {
        let args = [0, 49_152, 3, 0x22, 0xffff_ffff, 0];
        let request = invocation::new(12, 9, args).unwrap();
        let intent = android_stack_mapping(request, 11).unwrap();
        assert_eq!(intent.sequence(), 12);
        assert_eq!(intent.byte_length(), 49_152);
        assert_eq!(
            intent.permissions(),
            anonymous_mapping_permissions::user_read_write_no_execute
        );
        assert_eq!(android_thread_storage(request, 3), None);
        assert_eq!(android_second_mapping(request, 8), None);
        for (sequence, number, acknowledgement) in [
            (4, 9, 3),
            (9, 9, 8),
            (11, 9, 11),
            (13, 9, 11),
            (12 | 1 << 32, 9, 11),
            (12, 10, 11),
            (12, 9 | 1 << 32, 11),
            (12, 9, 10),
            (12, 9, 12),
            (12, 9, 11 | 1 << 32),
        ] {
            let changed = invocation::new(sequence, number, args).unwrap();
            assert_eq!(android_stack_mapping(changed, acknowledgement), None);
        }
        for length in [1104, 12_288, 16_384, 32_768, 49_151, 49_153] {
            let mut changed = args;
            changed[1] = length;
            assert_eq!(
                android_stack_mapping(invocation::new(12, 9, changed).unwrap(), 11),
                None
            );
        }
        for index in 0..args.len() {
            for bit in 0..64 {
                let mut changed = args;
                changed[index] ^= 1 << bit;
                let query = invocation::new(12, 9, changed).unwrap();
                assert_eq!(android_stack_mapping(query, 11), None);
            }
        }
    }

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
