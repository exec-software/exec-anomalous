//! Pure Linux recognition of the observed anonymous request after the RW reply.
//!
//! Recognition produces inert native geometry. It makes no native call, reads
//! no source bytes, changes no descriptor or mapping and selects no Linux reply.
//! The embedding must separately authenticate the pending caller, actual owners
//! and acknowledged history. These public observations are not that authority.

use crate::file_service::{
    client_identity, descriptor_handle, file_service, file_snapshot, immutable_file_source,
};
use crate::invocation;
use crate::loader_writable_policy::{
    writable_file_mapping, writable_mapping_history, writable_mapping_sequence,
};
use crate::source_mapping_execute::source_mapping_retained_context;
use crate::source_mapping_write::{source_mapping_write_request, user_read_write};
use crate::source_mapping_zero::source_mapping_zero_request;

pub const zero_mapping_sequence: u64 = 15;
pub const zero_mapping_base: u64 = 0x1_0020_6000;
pub const zero_mapping_length: u64 = 0xcd90;
const libc_mapping_length: u64 = 2_174_352;
const libc_file_length: u64 = 2_129_424;

/// Supplied predecessor observations, never an authenticated completion ticket.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct zero_mapping_history {
    writable_history: writable_mapping_history,
    writable: invocation,
    write: source_mapping_write_request,
    writable_result: u64,
    acknowledged_sequence: u64,
}

impl zero_mapping_history {
    pub const fn new(
        writable_history: writable_mapping_history,
        writable: invocation,
        write: source_mapping_write_request,
        writable_result: u64,
        acknowledged_sequence: u64,
    ) -> Self {
        Self {
            writable_history,
            writable,
            write,
            writable_result,
            acknowledged_sequence,
        }
    }
}

pub fn zero_backed_mapping<const capacity: usize, source: immutable_file_source + ?Sized>(
    request: invocation,
    retained: source_mapping_retained_context,
    history: zero_mapping_history,
    service: &file_service<'_, capacity, source>,
    owner: client_identity,
    handle: descriptor_handle,
    retained_snapshot: file_snapshot<'_, source>,
) -> Option<source_mapping_zero_request> {
    if request.sequence() != zero_mapping_sequence
        || request.number() != 9
        || request.arguments()
            != [
                zero_mapping_base,
                zero_mapping_length,
                3,
                0x32,
                0x0000_0000_ffff_ffff,
                0,
            ]
        || retained.creation().byte_length() != libc_mapping_length
        || retained.binding().length() != libc_file_length
        || history.acknowledged_sequence != writable_mapping_sequence
        || history.writable.sequence() != history.acknowledged_sequence
        || history.acknowledged_sequence.checked_add(1) != Some(request.sequence())
        || history.writable_result != history.write.base()
        || writable_file_mapping(
            history.writable,
            retained,
            history.writable_history,
            service,
            owner,
            handle,
            retained_snapshot,
        ) != Some(history.write)
        || history
            .write
            .base()
            .checked_add(history.write.byte_length())
            != Some(zero_mapping_base)
    {
        return None;
    }
    let binding = retained.binding();
    source_mapping_zero_request::decode(
        request.sequence(),
        binding,
        retained,
        history.write.previous_execute(),
        history.write,
        [
            request.sequence(),
            retained.handle().generation(),
            retained.handle().incarnation(),
            binding.grant(),
            binding.length(),
            binding.fnv64(),
            zero_mapping_base,
            zero_mapping_length,
            user_read_write,
            0,
            0,
            0,
        ],
    )
    .ok()
}

#[cfg(test)]
mod tests;
