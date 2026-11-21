//! Pure Linux policy for the observed read-only request after the RX return.
//!
//! The retained creation and acknowledged execute observations describe the
//! existing source-prefix composition. This recognizer selects only a scalar
//! result for the exact sequence-13 request; it performs no native operation,
//! mapping change or descriptor publication. The embedding must supply the
//! actual pending invocation, retained source and acknowledged execute request.
//! Matching these public observations does not authenticate any live owner.

use crate::file_service::{
    client_identity, descriptor_handle, file_service, file_snapshot, immutable_file_source,
};
use crate::invocation;
use crate::loader_execute_policy::{
    executable_mapping_base, executable_mapping_length, executable_mapping_offset,
    executable_mapping_sequence,
};
use crate::loader_mapping_policy::{first_mapping_sequence, proof_base};
use crate::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};

// Exact retained glibc 2.39-0ubuntu8.9 request. A different source layout
// requires a separately reviewed Linux policy, not a generic MAP_FIXED reply.
pub const readonly_mapping_sequence: u64 = 13;
pub const readonly_mapping_base: u64 = 0x1_001b_1000;
pub const readonly_mapping_length: u64 = 0x4f000;
pub const readonly_mapping_offset: u64 = 0x1b1000;

/// `previous_execute` is the actual request whose native operation and Linux
/// return were acknowledged. It is inert geometry, not a completion ticket.
/// The kernel independently revalidates the entire current mapping and source
/// under a fresh pending capability; it does not interpret this Linux range.
pub fn readonly_file_mapping<const capacity: usize, source: immutable_file_source + ?Sized>(
    request: invocation,
    retained: source_mapping_retained_context,
    previous_execute: source_mapping_execute_request,
    service: &file_service<'_, capacity, source>,
    owner: client_identity,
    handle: descriptor_handle,
    retained_snapshot: file_snapshot<'_, source>,
) -> Option<u64> {
    let creation = retained.creation();
    let binding = retained.binding();
    let source_end = readonly_mapping_offset.checked_add(readonly_mapping_length)?;
    if request.sequence() != readonly_mapping_sequence
        || request.number() != 9
        || request.arguments()
            != [
                readonly_mapping_base,
                readonly_mapping_length,
                1,
                0x812,
                3,
                readonly_mapping_offset,
            ]
        || creation.sequence() != first_mapping_sequence
        || creation.base() != proof_base
        || creation.base().checked_add(readonly_mapping_offset) != Some(readonly_mapping_base)
        || source_end > creation.populated_byte_length()
        || source_end > creation.rounded_byte_length()
        || source_end > binding.length()
        || previous_execute.sequence() != executable_mapping_sequence
        || previous_execute.base() != executable_mapping_base
        || previous_execute.byte_length() != executable_mapping_length
        || previous_execute.source_offset() != executable_mapping_offset
        || previous_execute
            .base()
            .checked_add(previous_execute.byte_length())
            != Some(readonly_mapping_base)
        || previous_execute.handle() != retained.handle()
        || previous_execute.binding() != binding
        || handle.fd() != 3
        || service.last_sequence() != 10
        || service.open_count() != 1
        || service.is_fenced()
        || service.handle_for_fd(owner, 3).ok() != Some(handle)
        || service.file(owner, handle).ok() != Some(retained_snapshot)
        || service.offset(owner, handle).ok() != Some(832)
        || service.close_on_exec(owner, handle).ok() != Some(true)
        || retained_snapshot.byte_length() != binding.length()
    {
        return None;
    }
    Some(readonly_mapping_base)
}

#[cfg(test)]
mod tests;
