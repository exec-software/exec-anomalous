//! Register-only geometry for a detached anonymous user RW/NX placement.
//!
//! The native controller authenticates the invocation and chooses a base.
//! A successful stage reports the selected base and rounded byte length.
//! Staging acquires no backing and confers no authority to publish pages.

use crate::native_status;
use crate::source_mapping::{page_limit, page_size};
use crate::source_mapping_write::user_read_write;

pub const anonymous_mapping_operation: u64 = 35;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct anonymous_mapping_call {
    sequence: u64,
    byte_length: u64,
}

impl anonymous_mapping_call {
    pub fn decode(current_sequence: u64, arguments: [u64; 6]) -> Result<Self, native_status> {
        let [
            sequence,
            byte_length,
            permissions,
            reserved_a,
            reserved_b,
            reserved_c,
        ] = arguments;
        if current_sequence == 0
            || sequence != current_sequence
            || !(1..=page_limit * page_size).contains(&byte_length)
            || permissions != user_read_write
            || (reserved_a | reserved_b | reserved_c) != 0
        {
            return Err(native_status::invalid);
        }
        Ok(Self {
            sequence,
            byte_length,
        })
    }

    pub const fn arguments_for(sequence: u64, byte_length: u64) -> [u64; 6] {
        [sequence, byte_length, user_read_write, 0, 0, 0]
    }

    pub const fn sequence(self) -> u64 {
        self.sequence
    }

    pub const fn byte_length(self) -> u64 {
        self.byte_length
    }

    pub const fn rounded_byte_length(self) -> u64 {
        self.byte_length.div_ceil(page_size) * page_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_register_geometry_is_bounded_and_rounds_up() {
        for (length, rounded) in [
            (1, page_size),
            (page_size + 1, 2 * page_size),
            (2 * page_size, 2 * page_size),
            (page_limit * page_size, page_limit * page_size),
        ] {
            let sequence = (1 << 32) | 48;
            let arguments = anonymous_mapping_call::arguments_for(sequence, length);
            assert_eq!(arguments, [sequence, length, 3, 0, 0, 0]);
            let call = anonymous_mapping_call::decode(sequence, arguments).unwrap();
            assert_eq!(call.sequence(), sequence);
            assert_eq!(call.byte_length(), length);
            assert_eq!(call.rounded_byte_length(), rounded);
        }
    }

    #[test]
    fn stale_geometry_and_reserved_registers_fail_closed() {
        let good = anonymous_mapping_call::arguments_for(17, 8192);
        assert_eq!(
            anonymous_mapping_call::decode(0, [0, 8192, 3, 0, 0, 0]),
            Err(native_status::invalid)
        );
        for (index, value) in [
            (0, 16),
            (0, (1 << 32) | 17),
            (1, 0),
            (1, page_limit * page_size + 1),
            (1, u64::MAX),
            (2, 1),
            (2, 7),
            (2, (1 << 32) | 3),
            (3, 1),
            (4, 1),
            (5, 1),
        ] {
            let mut arguments = good;
            arguments[index] = value;
            assert_eq!(
                anonymous_mapping_call::decode(17, arguments),
                Err(native_status::invalid)
            );
        }
    }
}
