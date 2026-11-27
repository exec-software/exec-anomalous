//! Inert metadata for a private RW/NX interval beside a retained RX interval.
//!
//! Experimental operation 32 transports exactly 96 copied bytes; it is not a
//! stable ABI. Decoding a complete private copy checks geometry and correlations only;
//! it neither authenticates an owner nor consumes a pending invocation. The
//! previous execute request is public metadata, not evidence of a committed
//! permission transaction. Repeated successful decoding grants no authority.
//!
//! The activation adapter must authenticate the actual immutable source, exclusive
//! destination storage, retained mapping, current caller/service relation and
//! sealed invocation. It must bind a fresh mutation epoch and complete saved
//! frame, preserve RX admission, and retain all owners through uncertainty and
//! withdrawal. Source and destination offsets are independent: the adapter must
//! populate the selected private destination from the immutable source before
//! admitting writable use. The original source and every other destination byte
//! must remain protected. This module performs none of those effects or checks.

use crate::native_status;
use crate::source_mapping::{page_size, user_address_limit};
use crate::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};
use crate::source_mapping_lifetime::source_mapping_handle;
use crate::source_read::source_binding;

/// User-readable and writable, never executable. No other rights are admitted.
pub const user_read_write: u64 = 3;
pub const write_word_count: usize = 12;
pub const write_byte_count: usize = write_word_count * 8;
pub const source_mapping_write_operation: u64 = 32;

/// Bounded service-address transport metadata, never an owner capability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct source_mapping_write_call {
    sequence: u64,
    address: u64,
}

impl source_mapping_write_call {
    pub fn decode(current_sequence: u64, arguments: [u64; 6]) -> Result<Self, native_status> {
        let [
            sequence,
            address,
            length,
            reserved_a,
            reserved_b,
            reserved_c,
        ] = arguments;
        if current_sequence == 0
            || sequence != current_sequence
            || address == 0
            || length != write_byte_count as u64
            || address
                .checked_add(length)
                .is_none_or(|end| end > user_address_limit)
            || reserved_a != 0
            || reserved_b != 0
            || reserved_c != 0
        {
            return Err(native_status::invalid);
        }
        Ok(Self { sequence, address })
    }

    pub const fn sequence(self) -> u64 {
        self.sequence
    }
    pub const fn address(self) -> u64 {
        self.address
    }
    pub const fn arguments(self) -> [u64; 6] {
        [
            self.sequence,
            self.address,
            write_byte_count as u64,
            0,
            0,
            0,
        ]
    }
}

/// Decode an already complete private copy, never a userspace slice or prefix.
pub fn write_words(bytes: [u8; write_byte_count]) -> [u64; write_word_count] {
    let mut words = [0; write_word_count];
    for (word, bytes) in words.iter_mut().zip(bytes.chunks_exact(8)) {
        *word = u64::from_le_bytes(bytes.try_into().expect("eight-byte word"));
    }
    words
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct source_mapping_write_request {
    sequence: u64,
    handle: source_mapping_handle,
    binding: source_binding,
    previous_execute: source_mapping_execute_request,
    base: u64,
    byte_length: u64,
    source_offset: u64,
    destination_offset: u64,
}

impl source_mapping_write_request {
    /// Validate the full copied shape against the supplied observations. Only
    /// complete initialized source and destination pages are eligible, with the
    /// destination outside the prior RX interval. The offsets need not match.
    /// Neither source padding nor the virtual reservation may become writable.
    /// Native sequences are opaque full-width values, independent of Linux.
    pub fn decode(
        current_sequence: u64,
        current_binding: source_binding,
        retained: source_mapping_retained_context,
        previous_execute: source_mapping_execute_request,
        words: [u64; write_word_count],
    ) -> Result<Self, native_status> {
        let [
            sequence,
            generation,
            incarnation,
            grant,
            source_length,
            source_fnv64,
            base,
            byte_length,
            source_offset,
            permissions,
            reserved_a,
            reserved_b,
        ] = words;
        let relative_base = base.checked_sub(retained.creation().base());
        let relative_end = relative_base.and_then(|offset| offset.checked_add(byte_length));
        let source_end = source_offset.checked_add(byte_length);
        let end = base.checked_add(byte_length);
        if current_sequence == 0
            || sequence != current_sequence
            || sequence <= retained.creation().sequence()
            || sequence <= previous_execute.sequence()
            || reserved_a != 0
            || reserved_b != 0
            || byte_length == 0
            || base & (page_size - 1) != 0
            || byte_length & (page_size - 1) != 0
            || source_offset & (page_size - 1) != 0
            || end.is_none_or(|end| end > user_address_limit)
            || relative_end.is_none_or(|end| end > retained.creation().rounded_byte_length())
            || relative_end.is_none_or(|end| end > retained.creation().populated_byte_length())
            || source_end.is_none_or(|end| end > retained.creation().populated_byte_length())
            || permissions != user_read_write
        {
            return Err(native_status::invalid);
        }
        if generation != retained.handle().generation()
            || incarnation != retained.handle().incarnation()
            || current_binding != retained.binding()
            || grant != current_binding.grant()
            || source_length != current_binding.length()
            || source_fnv64 != current_binding.fnv64()
        {
            return Err(native_status::denied);
        }
        // A request incompatible with this retained context cannot supply our
        // RX observation, even if its public handle and source words are equal.
        let canonical_execute = source_mapping_execute_request::decode(
            previous_execute.sequence(),
            current_binding,
            retained,
            previous_execute.words(),
        )?;
        if canonical_execute != previous_execute {
            return Err(native_status::denied);
        }
        let execute_end = previous_execute
            .base()
            .checked_add(previous_execute.byte_length())
            .ok_or(native_status::invalid)?;
        if base < execute_end && end.is_some_and(|end| previous_execute.base() < end) {
            return Err(native_status::invalid);
        }
        Ok(Self {
            sequence,
            handle: retained.handle(),
            binding: current_binding,
            previous_execute,
            base,
            byte_length,
            source_offset,
            destination_offset: relative_base.ok_or(native_status::invalid)?,
        })
    }

    pub const fn sequence(self) -> u64 {
        self.sequence
    }
    pub const fn handle(self) -> source_mapping_handle {
        self.handle
    }
    pub const fn binding(self) -> source_binding {
        self.binding
    }
    pub const fn previous_execute(self) -> source_mapping_execute_request {
        self.previous_execute
    }
    pub const fn base(self) -> u64 {
        self.base
    }
    pub const fn byte_length(self) -> u64 {
        self.byte_length
    }
    pub const fn source_offset(self) -> u64 {
        self.source_offset
    }
    /// Byte offset of the private destination within the retained creation.
    /// This may differ from the immutable source offset transported in word 8.
    pub const fn destination_offset(self) -> u64 {
        self.destination_offset
    }
    pub const fn permissions(self) -> u64 {
        user_read_write
    }
    /// First destination page within the retained creation, not a source page.
    pub const fn first_page(self) -> u64 {
        self.destination_offset / page_size
    }
    pub const fn page_count(self) -> u64 {
        self.byte_length / page_size
    }
    pub const fn words(self) -> [u64; write_word_count] {
        [
            self.sequence,
            self.handle.generation(),
            self.handle.incarnation(),
            self.binding.grant(),
            self.binding.length(),
            self.binding.fnv64(),
            self.base,
            self.byte_length,
            self.source_offset,
            user_read_write,
            0,
            0,
        ]
    }
}

#[cfg(test)]
mod tests;
