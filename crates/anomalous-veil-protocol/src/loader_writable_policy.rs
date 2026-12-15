//! Pure Linux recognition of the observed writable request after the RO reply.
//!
//! This module produces inert native geometry only. It performs no native call,
//! permission change, Linux return, file publication or descriptor mutation. The
//! embedding must supply the actual retained mapping/source and acknowledged
//! history under the fresh pending invocation; matching public words cannot
//! authenticate that history or establish any live authority.

use crate::file_service::{
    client_identity, descriptor_handle, file_service, file_snapshot, immutable_file_source,
};
use crate::invocation;
use crate::loader_readonly_policy::{readonly_file_mapping, readonly_mapping_sequence};
use crate::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};
use crate::source_mapping_write::{source_mapping_write_request, user_read_write};

pub const writable_mapping_sequence: u64 = 14;
pub const writable_mapping_base: u64 = 0x1_0020_0000;
pub const writable_mapping_length: u64 = 0x6000;
// The pinned libc's file offset precedes the destination offset by one page.
// It is not an identity-offset permission overlay of the initial private copy.
pub const writable_mapping_offset: u64 = 0x1ff000;

/// Public observations of earlier operations, never a completion receipt or
/// proof that any mapping was committed. The embedding must retain the actual
/// acknowledged operations. Construction intentionally authenticates nothing;
/// even a successful policy check leaves scheduler freshness and owner binding
/// to the native adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct writable_mapping_history {
    execute: source_mapping_execute_request,
    readonly: invocation,
    readonly_result: u64,
    acknowledged_sequence: u64,
}

impl writable_mapping_history {
    pub const fn new(
        execute: source_mapping_execute_request,
        readonly: invocation,
        readonly_result: u64,
        acknowledged_sequence: u64,
    ) -> Self {
        Self {
            execute,
            readonly,
            readonly_result,
            acknowledged_sequence,
        }
    }
}

pub fn writable_file_mapping<const capacity: usize, source: immutable_file_source + ?Sized>(
    request: invocation,
    retained: source_mapping_retained_context,
    history: writable_mapping_history,
    service: &file_service<'_, capacity, source>,
    owner: client_identity,
    handle: descriptor_handle,
    retained_snapshot: file_snapshot<'_, source>,
) -> Option<source_mapping_write_request> {
    if request.sequence() != writable_mapping_sequence
        || request.number() != 9
        || request.arguments()
            != [
                writable_mapping_base,
                writable_mapping_length,
                3,
                0x812,
                3,
                writable_mapping_offset,
            ]
        || history.acknowledged_sequence != readonly_mapping_sequence
        || history.readonly.sequence() != history.acknowledged_sequence
        || history.acknowledged_sequence.checked_add(1) != Some(request.sequence())
        || readonly_file_mapping(
            history.readonly,
            retained,
            history.execute,
            service,
            owner,
            handle,
            retained_snapshot,
        ) != Some(history.readonly_result)
        || history.readonly.arguments()[0].checked_add(history.readonly.arguments()[1])
            != Some(writable_mapping_base)
    {
        return None;
    }
    let binding = retained.binding();
    source_mapping_write_request::decode(
        request.sequence(),
        binding,
        retained,
        history.execute,
        [
            request.sequence(),
            retained.handle().generation(),
            retained.handle().incarnation(),
            binding.grant(),
            binding.length(),
            binding.fnv64(),
            writable_mapping_base,
            writable_mapping_length,
            writable_mapping_offset,
            user_read_write,
            0,
            0,
        ],
    )
    .ok()
}

#[cfg(test)]
mod tests;
