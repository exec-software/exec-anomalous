//! Inert geometry for fresh zero-backed RW/NX pages inside a retained mapping.
//!
//! Experimental native operation 34 stages a complete 96-byte private copy.
//! It has its own request geometry and shares the bounded copy envelope with
//! the initialized-source write operation. Source, handle, RX and RW fields
//! are public metadata. The native adapter authenticates actual owners and
//! the sealed invocation before completing any mapping.
//!
//! The complete rounded interval needs fresh backing, including pages that
//! replace existing read-only backing. The owner must preserve the source,
//! prior RX and RW contents/history and displaced storage through uncertainty
//! and verified withdrawal. Every new page, including final-page slack, must
//! initially be zero. This decoder allocates nothing, changes no mapping and
//! grants neither writable access nor authority to resume a caller.

use crate::native_status;
use crate::source_mapping::{page_size, user_address_limit};
use crate::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};
use crate::source_mapping_lifetime::source_mapping_handle;
use crate::source_mapping_write::{source_mapping_write_request, user_read_write};
use crate::source_read::source_binding;

// Both operations use the same validated sequence, pointer, full-copy length
// and zero reserved envelope. Their distinct opcode and body choose the policy.
pub use crate::source_mapping_write::{
    source_mapping_write_call as source_mapping_zero_call, write_words as zero_words,
};
pub const zero_word_count: usize = crate::source_mapping_write::write_word_count;
pub const zero_byte_count: usize = crate::source_mapping_write::write_byte_count;
pub const source_mapping_zero_operation: u64 = 34;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct source_mapping_zero_request {
    sequence: u64,
    handle: source_mapping_handle,
    binding: source_binding,
    previous_execute: source_mapping_execute_request,
    previous_write: source_mapping_write_request,
    base: u64,
    byte_length: u64,
    rounded_byte_length: u64,
    first_page: u64,
    replaced_page_count: u64,
}

impl source_mapping_zero_request {
    /// Validate supplied metadata only. Native sequences are full-width values;
    /// no Linux syscall, flag, descriptor or fixed sequence belongs here.
    /// Remaining read-only pages, absent reservation pages and mixtures of both
    /// are eligible. The rounded interval must avoid both prior admissions.
    pub fn decode(
        current_sequence: u64,
        current_binding: source_binding,
        retained: source_mapping_retained_context,
        previous_execute: source_mapping_execute_request,
        previous_write: source_mapping_write_request,
        words: [u64; zero_word_count],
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
            permissions,
            reserved_a,
            reserved_b,
            reserved_c,
        ] = words;
        let rounded_byte_length = byte_length
            .checked_add(page_size - 1)
            .map(|length| length & !(page_size - 1))
            .ok_or(native_status::invalid)?;
        let relative_base = base.checked_sub(retained.creation().base());
        let relative_end = relative_base.and_then(|offset| offset.checked_add(rounded_byte_length));
        let end = base.checked_add(rounded_byte_length);
        if current_sequence == 0
            || sequence != current_sequence
            || sequence <= retained.creation().sequence()
            || sequence <= previous_execute.sequence()
            || sequence <= previous_write.sequence()
            || base == 0
            || base & (page_size - 1) != 0
            || byte_length == 0
            || end.is_none_or(|end| end > user_address_limit)
            || relative_end.is_none_or(|end| end > retained.creation().rounded_byte_length())
            || permissions != user_read_write
            || reserved_a != 0
            || reserved_b != 0
            || reserved_c != 0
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
        let canonical_execute = source_mapping_execute_request::decode(
            previous_execute.sequence(),
            current_binding,
            retained,
            previous_execute.words(),
        )?;
        let canonical_write = source_mapping_write_request::decode(
            previous_write.sequence(),
            current_binding,
            retained,
            previous_execute,
            previous_write.words(),
        )?;
        if canonical_execute != previous_execute || canonical_write != previous_write {
            return Err(native_status::denied);
        }
        let end = end.ok_or(native_status::invalid)?;
        for (protected_base, protected_length) in [
            (previous_execute.base(), previous_execute.byte_length()),
            (previous_write.base(), previous_write.byte_length()),
        ] {
            let protected_end = protected_base
                .checked_add(protected_length)
                .ok_or(native_status::invalid)?;
            if base < protected_end && protected_base < end {
                return Err(native_status::invalid);
            }
        }
        let first_page = relative_base.ok_or(native_status::invalid)? / page_size;
        let page_count = rounded_byte_length / page_size;
        let replaced_page_count = retained
            .creation()
            .data_pages()
            .saturating_sub(first_page)
            .min(page_count);
        Ok(Self {
            sequence,
            handle: retained.handle(),
            binding: current_binding,
            previous_execute,
            previous_write,
            base,
            byte_length,
            rounded_byte_length,
            first_page,
            replaced_page_count,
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
    pub const fn previous_write(self) -> source_mapping_write_request {
        self.previous_write
    }
    pub const fn base(self) -> u64 {
        self.base
    }
    pub const fn byte_length(self) -> u64 {
        self.byte_length
    }
    pub const fn rounded_byte_length(self) -> u64 {
        self.rounded_byte_length
    }
    pub const fn first_page(self) -> u64 {
        self.first_page
    }
    /// Every selected page needs fresh backing, including replaced pages.
    pub const fn page_count(self) -> u64 {
        self.rounded_byte_length / page_size
    }
    /// Existing source-prefix backing to displace and retain separately.
    pub const fn replaced_page_count(self) -> u64 {
        self.replaced_page_count
    }
    /// Previously absent pages populated within the unchanged reservation.
    pub const fn newly_populated_page_count(self) -> u64 {
        self.page_count() - self.replaced_page_count
    }
    pub const fn words(self) -> [u64; zero_word_count] {
        [
            self.sequence,
            self.handle.generation(),
            self.handle.incarnation(),
            self.binding.grant(),
            self.binding.length(),
            self.binding.fnv64(),
            self.base,
            self.byte_length,
            user_read_write,
            0,
            0,
            0,
        ]
    }
}

#[cfg(test)]
mod tests;
