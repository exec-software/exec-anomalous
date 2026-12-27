//! Proposals to remove write access from fixed spans of caller pages.
//! Only the controller can establish mapping ownership and commit the change.

use crate::native_status;
use crate::source_mapping::{page_size, user_address_limit};

pub const caller_readonly_stage_operation: u64 = 38;
pub const caller_executable_readonly_stage_operation: u64 = 39;
pub const caller_interpreter_readonly_stage_operation: u64 = 40;
pub const readonly_pages: u64 = 4;
pub const readonly_bytes: u64 = readonly_pages * page_size;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct readonly_stage_call {
    sequence: u64,
    address: u64,
}

impl readonly_stage_call {
    pub fn decode(current_sequence: u64, arguments: [u64; 6]) -> Result<Self, native_status> {
        Self::decode_span(current_sequence, arguments, readonly_bytes)
    }

    pub fn decode_executable(
        current_sequence: u64,
        arguments: [u64; 6],
    ) -> Result<Self, native_status> {
        Self::decode_span(current_sequence, arguments, page_size)
    }

    pub fn decode_interpreter(
        current_sequence: u64,
        arguments: [u64; 6],
    ) -> Result<Self, native_status> {
        Self::decode_span(current_sequence, arguments, 2 * page_size)
    }

    fn decode_span(
        current_sequence: u64,
        arguments: [u64; 6],
        bytes: u64,
    ) -> Result<Self, native_status> {
        let [sequence, address, a, b, c, d] = arguments;
        if current_sequence == 0
            || sequence != current_sequence
            || address == 0
            || !address.is_multiple_of(page_size)
            || address > user_address_limit - bytes
            || (a | b | c | d) != 0
        {
            return Err(native_status::invalid);
        }
        Ok(Self { sequence, address })
    }

    pub const fn arguments_for(sequence: u64, address: u64) -> [u64; 6] {
        [sequence, address, 0, 0, 0, 0]
    }

    pub const fn sequence(self) -> u64 {
        self.sequence
    }

    pub const fn address(self) -> u64 {
        self.address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_a_complete_page_aligned_user_span() {
        assert_eq!(readonly_bytes, 16384);
        let sequence = (1 << 32) | 22;
        for address in [
            page_size,
            0x1_0020_0000,
            user_address_limit - readonly_bytes,
        ] {
            let arguments = readonly_stage_call::arguments_for(sequence, address);
            assert_eq!(arguments, [sequence, address, 0, 0, 0, 0]);
            let call = readonly_stage_call::decode(sequence, arguments).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.address(), address);
        }
    }

    #[test]
    fn executable_proposal_covers_exactly_one_complete_user_page() {
        assert_eq!(caller_executable_readonly_stage_operation, 39);
        let sequence = (1 << 32) | 23;
        for address in [page_size, 0x4000_5000, user_address_limit - page_size] {
            let arguments = readonly_stage_call::arguments_for(sequence, address);
            let call = readonly_stage_call::decode_executable(sequence, arguments).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.address(), address);
        }
        let last = readonly_stage_call::arguments_for(sequence, user_address_limit - page_size);
        assert_eq!(
            readonly_stage_call::decode(sequence, last),
            Err(native_status::invalid)
        );
    }

    #[test]
    fn interpreter_proposal_covers_exactly_two_complete_user_pages() {
        assert_eq!(caller_interpreter_readonly_stage_operation, 40);
        let sequence = (1 << 32) | 24;
        for address in [page_size, 0x6003_6000, user_address_limit - 2 * page_size] {
            let arguments = readonly_stage_call::arguments_for(sequence, address);
            let call = readonly_stage_call::decode_interpreter(sequence, arguments).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.address(), address);
        }
        let last = readonly_stage_call::arguments_for(sequence, user_address_limit - page_size);
        assert_eq!(
            readonly_stage_call::decode_interpreter(sequence, last),
            Err(native_status::invalid)
        );
    }

    #[test]
    fn rejects_stale_unaligned_overflowing_and_extended_requests() {
        assert_eq!(
            readonly_stage_call::decode(0, [0, page_size, 0, 0, 0, 0]),
            Err(native_status::invalid)
        );
        assert_eq!(
            readonly_stage_call::decode_executable(0, [0, page_size, 0, 0, 0, 0]),
            Err(native_status::invalid)
        );
        assert_eq!(
            readonly_stage_call::decode_interpreter(0, [0, page_size, 0, 0, 0, 0]),
            Err(native_status::invalid)
        );
        let short = readonly_stage_call::arguments_for(22, user_address_limit - 3 * page_size);
        assert_eq!(
            readonly_stage_call::decode(22, short),
            Err(native_status::invalid)
        );
        for (index, value) in [
            (0, 21),
            (0, (1 << 32) | 22),
            (1, 0),
            (1, page_size + 1),
            (1, user_address_limit),
            (1, u64::MAX - page_size + 1),
            (2, readonly_bytes),
            (3, 1),
            (4, page_size),
            (5, 1 << 63),
        ] {
            let mut arguments = readonly_stage_call::arguments_for(22, 0x1_0020_0000);
            arguments[index] = value;
            assert_eq!(
                readonly_stage_call::decode(22, arguments),
                Err(native_status::invalid)
            );
            assert_eq!(
                readonly_stage_call::decode_executable(22, arguments),
                Err(native_status::invalid)
            );
            assert_eq!(
                readonly_stage_call::decode_interpreter(22, arguments),
                Err(native_status::invalid)
            );
        }
    }
}
