//! Register geometry for proposing a task-owned exit word.
//!
//! A stage receipt carries the pending sequence as its token and zero copy
//! length. The controller authenticates the live writable extent and retains
//! the proposal for an exact completion. No memory write follows from staging.

use crate::native_status;
use crate::source_mapping::user_address_limit;

pub const caller_exit_word_stage_operation: u64 = 36;
pub const exit_word_bytes: u64 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct exit_word_stage_call {
    sequence: u64,
    address: u64,
}

impl exit_word_stage_call {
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
            || !address.is_multiple_of(exit_word_bytes)
            || address > user_address_limit - exit_word_bytes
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
    fn admits_complete_aligned_words_with_full_width_sequence() {
        let sequence = (1 << 32) | 19;
        for address in [4, 0x1_4000_1450, user_address_limit - 4] {
            let good = exit_word_stage_call::arguments_for(sequence, address);
            let proposal = exit_word_stage_call::decode(sequence, good).unwrap();
            assert_eq!(good, [sequence, address, 0, 0, 0, 0]);
            assert_eq!(proposal.sequence(), sequence);
            assert_eq!(proposal.address(), address);
        }
    }

    #[test]
    fn rejects_absent_misaligned_or_out_of_range_words_and_reserved_fields() {
        assert_eq!(
            exit_word_stage_call::decode(0, [0, 4, 0, 0, 0, 0]),
            Err(native_status::invalid)
        );
        for (index, value) in [
            (0, 18),
            (0, (1 << 32) | 19),
            (1, 0),
            (1, 0x1_4000_1451),
            (1, user_address_limit),
            (1, u64::MAX),
            (2, 1),
            (3, 1),
            (4, 1),
            (5, 1),
        ] {
            let mut arguments = exit_word_stage_call::arguments_for(19, 0x1_4000_1450);
            arguments[index] = value;
            assert_eq!(
                exit_word_stage_call::decode(19, arguments),
                Err(native_status::invalid)
            );
        }
    }
}
