//! Recognize the pinned loader's anonymous mapping with OS-selected placement.
//!
//! The embedding authenticates caller identity, the close acknowledgement and
//! the absence of a live descriptor. This intent carries no placement or
//! authority to publish backing or complete a scheduler reply.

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

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> invocation {
        invocation::new(17, 9, [0, 8192, 3, 34, 4294967295, 0]).unwrap()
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
