//! Address-only proposal for retaining a caller's robust-list head.
//!
//! The native controller checks the live writable extent and binds the
//! proposal to a pending request. Staging copies no result to the caller
//! and neither follows list links nor grants authority over their targets.

use crate::native_status;
use crate::source_mapping::user_address_limit;

pub const caller_robust_list_stage_operation: u64 = 37;
pub const robust_list_bytes: u64 = 24;
const head_alignment: u64 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct robust_list_stage_call {
    sequence: u64,
    address: u64,
}

impl robust_list_stage_call {
    pub fn decode(current_sequence: u64, arguments: [u64; 6]) -> Result<Self, native_status> {
        let [
            sequence,
            address,
            reserved_a,
            reserved_b,
            reserved_c,
            reserved_d,
        ] = arguments;
        if current_sequence == 0
            || sequence != current_sequence
            || address == 0
            || !address.is_multiple_of(head_alignment)
            || address > user_address_limit - robust_list_bytes
            || (reserved_a | reserved_b | reserved_c | reserved_d) != 0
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
    fn accepts_a_complete_aligned_head_and_full_width_sequence() {
        let sequence = (1 << 32) | 20;
        for address in [8, 0x1_4000_1460, user_address_limit - 24] {
            let args = robust_list_stage_call::arguments_for(sequence, address);
            assert_eq!(args, [sequence, address, 0, 0, 0, 0]);
            let call = robust_list_stage_call::decode(sequence, args).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.address(), address);
        }
    }

    #[test]
    fn rejects_stale_partial_unaligned_or_extended_proposals() {
        assert_eq!(
            robust_list_stage_call::decode(0, [0, 8, 0, 0, 0, 0]),
            Err(native_status::invalid)
        );
        for (index, value) in [
            (0, 19),
            (0, (1 << 32) | 20),
            (1, 0),
            (1, 0x1_4000_1464),
            (1, user_address_limit - 16),
            (1, user_address_limit),
            (1, u64::MAX - 7),
            (2, 24),
            (3, 1),
            (4, 1),
            (5, 1 << 63),
        ] {
            let mut args = robust_list_stage_call::arguments_for(20, 0x1_4000_1460);
            args[index] = value;
            assert_eq!(
                robust_list_stage_call::decode(20, args),
                Err(native_status::invalid)
            );
        }
    }
}
