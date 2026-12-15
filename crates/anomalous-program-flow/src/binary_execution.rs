//! Common executable lowering and admission for the bounded binary profiles.

use super::binary_framing::version;
use super::{
    admit_with_limit, admitted_program, edition_syntax, encode_plan, error,
    genuine_sse_edition_bytes, maximum_edition_bytes, parse_profile, validation_purpose,
    validation_workspace,
};

mod lowering;

#[cfg(test)]
mod admission_tests;

pub const maximum_decoded_bytes: usize = maximum_edition_bytes;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum profile {
    v5,
    v5_typed_faults,
    v5_owned_memory,
    v5_parallel_time,
    v5_fault_ownership,
    v5_context_interop,
    v3,
    v3_integer_text,
    v3_text_bytes,
    v3_immutable_arrays,
    v3_text_array_append,
    v3_typed_record_fields,
    v3_byte_substring,
    v3_event_option,
    v3_text_from_byte,
    v3_sse_process_line,
    v3_sse_feed,
    v3_sse_batch_helpers,
    v3_accept_stream_conditions,
    v3_chat_event_arrays,
    v3_chat_packet_results,
    v3_nildata_request,
    v3_chat_json_decoder,
    v3_genuine_json_sse,
    v3_monotonic_clock,
}

impl profile {
    pub(super) const fn derivation_profile(self) -> u32 {
        match self {
            Self::v5 => 21,
            Self::v5_typed_faults => super::typed_faults::derivation_profile,
            Self::v5_owned_memory => super::owned_memory::derivation_profile,
            Self::v5_parallel_time => super::parallel_time::derivation_profile,
            Self::v5_fault_ownership => super::fault_ownership::derivation_profile,
            Self::v5_context_interop => super::context_interop::derivation_profile,
            Self::v3 => 22,
            Self::v3_integer_text => 23,
            Self::v3_text_bytes => 24,
            Self::v3_immutable_arrays => 25,
            Self::v3_text_array_append => 26,
            Self::v3_typed_record_fields => 27,
            Self::v3_byte_substring => 28,
            Self::v3_event_option => 29,
            Self::v3_text_from_byte => 30,
            Self::v3_sse_process_line => 31,
            Self::v3_sse_feed => 32,
            Self::v3_sse_batch_helpers => 33,
            Self::v3_accept_stream_conditions => 34,
            Self::v3_chat_event_arrays => 35,
            Self::v3_chat_packet_results => 36,
            Self::v3_nildata_request => 37,
            Self::v3_chat_json_decoder => 38,
            Self::v3_genuine_json_sse => 39,
            Self::v3_monotonic_clock => 40,
        }
    }

    const fn wire_version(self) -> version {
        match self {
            Self::v5
            | Self::v5_typed_faults
            | Self::v5_owned_memory
            | Self::v5_parallel_time
            | Self::v5_fault_ownership
            | Self::v5_context_interop => version::v5,
            Self::v3
            | Self::v3_integer_text
            | Self::v3_text_bytes
            | Self::v3_immutable_arrays
            | Self::v3_text_array_append
            | Self::v3_typed_record_fields
            | Self::v3_byte_substring
            | Self::v3_event_option
            | Self::v3_text_from_byte
            | Self::v3_sse_process_line
            | Self::v3_sse_feed
            | Self::v3_sse_batch_helpers
            | Self::v3_accept_stream_conditions
            | Self::v3_chat_event_arrays
            | Self::v3_chat_packet_results
            | Self::v3_nildata_request
            | Self::v3_chat_json_decoder
            | Self::v3_genuine_json_sse
            | Self::v3_monotonic_clock => version::v3,
        }
    }

    const fn owned_memory(self) -> bool {
        matches!(self, Self::v5_owned_memory) || self.parallel_time()
    }

    const fn typed_faults(self) -> bool {
        self.owned_memory() || matches!(self, Self::v5_typed_faults)
    }

    const fn parallel_time(self) -> bool {
        matches!(self, Self::v5_parallel_time) || self.fault_ownership()
    }

    const fn fault_ownership(self) -> bool {
        matches!(self, Self::v5_fault_ownership | Self::v5_context_interop)
    }

    const fn context_interop(self) -> bool {
        matches!(self, Self::v5_context_interop)
    }

    const fn integer_text_ops(self) -> bool {
        matches!(
            self,
            Self::v3_integer_text
                | Self::v3_text_bytes
                | Self::v3_immutable_arrays
                | Self::v3_text_array_append
                | Self::v3_typed_record_fields
                | Self::v3_byte_substring
                | Self::v3_event_option
                | Self::v3_text_from_byte
                | Self::v3_sse_process_line
                | Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn text_byte_ops(self) -> bool {
        matches!(
            self,
            Self::v3_text_bytes
                | Self::v3_immutable_arrays
                | Self::v3_text_array_append
                | Self::v3_typed_record_fields
                | Self::v3_byte_substring
                | Self::v3_event_option
                | Self::v3_text_from_byte
                | Self::v3_sse_process_line
                | Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn array_ops(self) -> bool {
        matches!(
            self,
            Self::v3_immutable_arrays
                | Self::v3_text_array_append
                | Self::v3_typed_record_fields
                | Self::v3_byte_substring
                | Self::v3_event_option
                | Self::v3_text_from_byte
                | Self::v3_sse_process_line
                | Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn event_option(self) -> bool {
        matches!(
            self,
            Self::v3_event_option
                | Self::v3_text_from_byte
                | Self::v3_sse_process_line
                | Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn sse_process_line(self) -> bool {
        matches!(
            self,
            Self::v3_sse_process_line
                | Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn sse_feed(self) -> bool {
        matches!(
            self,
            Self::v3_sse_feed
                | Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn sse_batch_helpers(self) -> bool {
        matches!(
            self,
            Self::v3_sse_batch_helpers
                | Self::v3_accept_stream_conditions
                | Self::v3_chat_event_arrays
                | Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn chat_packet_results(self) -> bool {
        matches!(
            self,
            Self::v3_chat_packet_results
                | Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn nildata_request(self) -> bool {
        matches!(
            self,
            Self::v3_nildata_request
                | Self::v3_chat_json_decoder
                | Self::v3_genuine_json_sse
                | Self::v3_monotonic_clock
        )
    }

    const fn chat_json_decoder(self) -> bool {
        matches!(
            self,
            Self::v3_chat_json_decoder | Self::v3_genuine_json_sse | Self::v3_monotonic_clock
        )
    }

    const fn edition_bytes(self) -> usize {
        match self {
            Self::v3_genuine_json_sse | Self::v3_monotonic_clock => genuine_sse_edition_bytes,
            _ => maximum_edition_bytes,
        }
    }

    const fn edition_syntax(self) -> edition_syntax {
        match self {
            Self::v5_typed_faults => edition_syntax::binary_typed_faults,
            Self::v5_owned_memory => edition_syntax::binary_owned_memory,
            Self::v5_parallel_time => edition_syntax::binary_parallel_time,
            Self::v5_fault_ownership => edition_syntax::binary_fault_ownership,
            Self::v5_context_interop => edition_syntax::binary_context_interop,
            Self::v3_text_bytes => edition_syntax::binary_text_bytes,
            Self::v3_immutable_arrays => edition_syntax::binary_immutable_arrays,
            Self::v3_text_array_append => edition_syntax::binary_text_array_append,
            Self::v3_typed_record_fields => edition_syntax::binary_typed_record_fields,
            Self::v3_byte_substring | Self::v3_event_option => {
                edition_syntax::binary_byte_substring
            }
            Self::v3_text_from_byte => edition_syntax::binary_text_from_byte,
            Self::v3_sse_process_line => edition_syntax::binary_sse_process_line,
            Self::v3_sse_feed => edition_syntax::binary_sse_feed,
            Self::v3_sse_batch_helpers => edition_syntax::binary_sse_batch_helpers,
            Self::v3_accept_stream_conditions => edition_syntax::binary_accept_stream_conditions,
            Self::v3_chat_event_arrays | Self::v3_chat_packet_results => {
                edition_syntax::binary_chat_event_arrays
            }
            Self::v3_nildata_request => edition_syntax::binary_nildata_request,
            Self::v3_chat_json_decoder => edition_syntax::binary_chat_json_decoder,
            Self::v3_genuine_json_sse => edition_syntax::binary_genuine_json_sse,
            Self::v3_monotonic_clock => edition_syntax::binary_monotonic_clock,
            Self::v5 | Self::v3 | Self::v3_integer_text => edition_syntax::binary,
        }
    }
}

pub(super) fn encode<'a>(
    edition: &[u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    profile: profile,
) -> Result<usize, error> {
    workspace.reset();
    parse(
        edition,
        scratch,
        workspace,
        profile,
        validation_purpose::production,
    )?;
    encode_plan(
        edition,
        output,
        &workspace.plan,
        profile.derivation_profile(),
    )
}

pub(super) fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
    profile: profile,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with_limit(
        image,
        ceiling,
        workspace,
        profile.derivation_profile(),
        profile.edition_bytes(),
        |workspace, edition| {
            parse(
                edition,
                scratch,
                workspace,
                profile,
                validation_purpose::production,
            )
        },
    )
}

pub(super) fn parse<'a>(
    edition: &[u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    profile: profile,
    purpose: validation_purpose,
) -> Result<(), error> {
    let decoded = lowering::lower(edition, scratch, profile)?;
    workspace.parse_with_syntax(
        decoded,
        parse_profile::choice_records,
        purpose,
        profile.edition_syntax(),
    )
}
