//! Native proposal for one fixed-size, controller-supplied caller write.
//! The observer names the destination only. Ownership, available input and
//! publication on a matching completion remain with the native controller.

use crate::{native_status, source_mapping::user_address_limit};

pub const caller_entropy_stage_operation: u64 = 42;
pub const entropy_bytes: u64 = 40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct entropy_stage_call {
    sequence: u64,
    address: u64,
}

impl entropy_stage_call {
    pub fn decode(current_sequence: u64, arguments: [u64; 6]) -> Result<Self, native_status> {
        let [sequence, address, length, a, b, c] = arguments;
        if current_sequence == 0
            || sequence != current_sequence
            || address == 0
            || address > user_address_limit - entropy_bytes
            || length != entropy_bytes
            || (a | b | c) != 0
        {
            return Err(native_status::invalid);
        }
        Ok(Self { sequence, address })
    }

    pub const fn arguments_for(sequence: u64, address: u64) -> [u64; 6] {
        [sequence, address, entropy_bytes, 0, 0, 0]
    }

    pub const fn sequence(self) -> u64 {
        self.sequence
    }

    pub const fn address(self) -> u64 {
        self.address
    }

    pub const fn byte_length(self) -> u64 {
        entropy_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_user_span_and_full_sequence_round_trip_without_a_payload() {
        assert_eq!(caller_entropy_stage_operation, 42);
        let sequence = (1 << 32) | 8;
        for address in [1, 0x7fff_0000_e8c0, user_address_limit - 40] {
            let args = entropy_stage_call::arguments_for(sequence, address);
            assert_eq!(args, [sequence, address, 40, 0, 0, 0]);
            let call = entropy_stage_call::decode(sequence, args).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.address(), address);
            assert_eq!(call.byte_length(), 40);
        }
    }

    #[test]
    fn rejects_missing_or_stale_sequence_wrong_span_and_reserved_words() {
        assert_eq!(
            entropy_stage_call::decode(0, [0, 4096, 40, 0, 0, 0]),
            Err(native_status::invalid)
        );
        for (field, value) in [
            (0, 7),
            (0, (1 << 32) | 8),
            (1, 0),
            (1, user_address_limit - 39),
            (1, user_address_limit),
            (1, u64::MAX),
            (2, 0),
            (2, 39),
            (2, 41),
            (2, (1 << 32) | 40),
            (3, 1),
            (4, 1 << 32),
            (5, u64::MAX),
        ] {
            let mut args = entropy_stage_call::arguments_for(8, 0x7fff_0000_e8c0);
            args[field] = value;
            assert_eq!(
                entropy_stage_call::decode(8, args),
                Err(native_status::invalid)
            );
        }
    }
}
