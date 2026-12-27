//! Opt-in bounded language-conformance validation of exact raw edition bytes.
//!
//! Missing authored-main intent is permitted only here. Any annotation present
//! still follows the production grammar, placement, uniqueness and size checks.
//! Whole-artifact syntax, references, CFG, authority and resource checks remain
//! mandatory. This API neither accepts nor emits a production envelope.

use super::binary_execution::{self, profile as binary_profile};
use super::{error, parse_profile, program, sha256, validation_purpose, validation_workspace};

/// Evidence of bounded raw language validation for a host experiment.
///
/// This is not an `admitted_program`, and it has no conversion to one. It borrows
/// the exact edition and immutable checked plan for its whole lifetime.
///
/// The fields cannot be supplied by a caller:
///
/// ```compile_fail
/// use anomalous_program_flow::conformance::checked_edition;
/// let unchecked = checked_edition {
///     profile: 4, edition: b"unvalidated", identity: [0; 32], required: 0,
///     granted: 0, plan: todo!(),
/// };
/// ```
///
/// A raw witness cannot be substituted for production admission:
///
/// ```compile_fail
/// use anomalous_program_flow::{admitted_program, conformance::checked_edition};
/// fn substitute<'a, 'w>(raw: checked_edition<'a, 'w>) -> admitted_program<'a, 'w> {
///     raw
/// }
/// ```
pub struct checked_edition<'a, 'w> {
    profile: u32,
    edition: &'a [u8],
    identity: [u8; 32],
    required: u64,
    granted: u64,
    plan: &'w program<'a>,
}

impl<'a> checked_edition<'a, '_> {
    pub const fn profile(&self) -> u32 {
        self.profile
    }
    pub const fn edition(&self) -> &'a [u8] {
        self.edition
    }
    pub const fn identity(&self) -> [u8; 32] {
        self.identity
    }
    pub const fn intent(&self) -> Option<&'a str> {
        if self.plan.intent.is_empty() {
            None
        } else {
            Some(self.plan.intent)
        }
    }
    pub const fn required_services(&self) -> u64 {
        self.required
    }
    pub const fn granted_services(&self) -> u64 {
        self.granted
    }
    pub const fn program(&self) -> &program<'a> {
        self.plan
    }
}

/// Validate raw bytes using the existing bounded scalar grammar and an explicit
/// trusted effect ceiling. This operation cannot publish a production witness.
///
/// A live witness prevents reuse of the validation workspace:
///
/// ```compile_fail
/// use anomalous_program_flow::{conformance::validate_scalar, validation_workspace};
/// fn overwrite<'a>(source: &'a [u8], workspace: &mut validation_workspace<'a>) {
///     let first = validate_scalar(source, 0, workspace).unwrap();
///     let second = validate_scalar(source, 0, workspace).unwrap();
///     assert_eq!(first.identity(), second.identity());
/// }
/// ```
pub fn validate_scalar<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::scalar)
}

/// Validate raw bytes using the explicitly selected profile-4 text grammar.
/// Only absence of main intent differs from production profile-4 admission.
/// This path cannot emit a package or produce a production admission witness.
pub fn validate_text<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::text)
}

/// Validate raw bytes using the explicitly selected profile-5 array grammar.
/// Only absence of main intent differs from production profile-5 admission.
/// This path cannot emit a package or produce a production admission witness.
pub fn validate_array<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::array)
}

/// Validate raw bytes using the explicitly selected profile-6 callable grammar.
/// Only absence of main intent differs from production profile-6 admission.
pub fn validate_callable<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::callable)
}

/// Validate profile-7 raw nominal-record semantics without production admission.
/// Record-scoped context never supplies missing authored main intent.
pub fn validate_record<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::record)
}

/// Validate profile-8 raw module-global and integer-text semantics.
/// Initialization remains an explicit runtime property, not an inferred store.
pub fn validate_globals<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::globals)
}

/// Validate profile-9 nominal unit/i64 enums without production admission.
/// Exact selected-variant extraction shape remains a checked runtime policy.
pub fn validate_enums<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::enums)
}

/// Validate profile-10 descriptive source metadata without production admission.
/// Source paths and lexical bindings never supply intent, types or authority.
pub fn validate_source_debug<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::source_debug)
}

/// Validate profile-11 typed scalar syntax without production admission.
/// Only absence of authored main intent differs from production validation.
pub fn validate_typed_scalars<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::typed_scalars)
}

/// Validate profile-12 nested record syntax without production admission.
/// Only absence of authored main intent differs from production validation.
pub fn validate_nested_records<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::nested_records)
}

/// Validate profile-13 canonical hygienic local names without production admission.
/// Debug descriptions do not create storage or establish local initialization.
pub fn validate_hygienic_locals<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::hygienic_locals)
}

/// Validate profile-14 indexed integer storage without production admission.
/// Opaque buffers never grant pointer, allocation-service or filesystem authority.
pub fn validate_indexed_storage<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::indexed_storage)
}

/// Validate profile-15 boolean control and f64 builtin output without admission.
/// Mixed local reads still require explicit normalization and output authority.
pub fn validate_boolean_control<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::boolean_control)
}

/// Validate profile-16 cross-book record and console forms without admission.
/// The original edition is retained and the console ceiling is still required.
pub fn validate_cross_book<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::cross_book)
}

/// Validate profile-17 concrete virtual dispatch without production admission.
pub fn validate_cross_language<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::cross_language)
}

/// Validate profile-18 abstract and inherited method calls without admission.
pub fn validate_class_twins<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::class_twins)
}

/// Validate profile-19 disjoint class inheritance without production admission.
pub fn validate_disjoint_classes<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::disjoint_classes)
}

/// Validate profile-20 typed standard-library choices without production admission.
pub fn validate_choice_records<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_profile(edition, ceiling, workspace, parse_profile::choice_records)
}

/// Validate bounded binary NIL v5 with caller-owned decoding storage.
/// Exact original bytes supply the identity and cannot be replaced by decoded text.
pub fn validate_binary_v5<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(edition, ceiling, scratch, workspace, binary_profile::v5)
}

/// Validate the bounded executable subset of binary NIL v3 using caller-owned decoding storage.
/// The witness binds the original binary bytes and has no conversion to production admission.
pub fn validate_binary_v3<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(edition, ceiling, scratch, workspace, binary_profile::v3)
}

/// Validate bounded v3 integer-to-text interop under a caller-owned effect ceiling.
pub fn validate_binary_v3_integer_text<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_integer_text,
    )
}

/// Validate bounded v3 text byte reads and length under a caller-owned effect ceiling.
pub fn validate_binary_v3_text_bytes<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_text_bytes,
    )
}

/// Validate bounded v3 immutable integer and text arrays under an explicit ceiling.
pub fn validate_binary_v3_immutable_arrays<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_immutable_arrays,
    )
}

/// Validate bounded v3 text-array append under an explicit service ceiling.
pub fn validate_binary_v3_text_array_append<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_text_array_append,
    )
}

/// Validate bounded v3 typed record fields under an explicit service ceiling.
pub fn validate_binary_v3_typed_record_fields<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_typed_record_fields,
    )
}

/// Validate bounded v3 byte-preserving substring under an explicit service ceiling.
pub fn validate_binary_v3_byte_substring<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_byte_substring,
    )
}

/// Validate the bounded v3 SSE event Option under an explicit service ceiling.
pub fn validate_binary_v3_event_option<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_event_option,
    )
}

/// Validate bounded v3 text-byte construction under an explicit service ceiling.
pub fn validate_binary_v3_text_from_byte<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_text_from_byte,
    )
}

/// Validate the bounded v3 SSE process-line Result under an explicit service ceiling.
pub fn validate_binary_v3_sse_process_line<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_sse_process_line,
    )
}

/// Validate the bounded v3 SSE batch Result under an explicit service ceiling.
pub fn validate_binary_v3_sse_feed<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_sse_feed,
    )
}

/// Validate the v3 SSE batch Result helpers under an explicit service ceiling.
pub fn validate_binary_v3_sse_batch_helpers<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_sse_batch_helpers,
    )
}

/// Validate the v3 SSE stream conditions under an explicit service ceiling.
pub fn validate_binary_v3_accept_stream_conditions<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_accept_stream_conditions,
    )
}

/// Validate the v3 nominal chat event arrays under an explicit service ceiling.
pub fn validate_binary_v3_chat_event_arrays<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_chat_event_arrays,
    )
}

/// Validate the v3 nominal chat packet Result under an explicit service ceiling.
pub fn validate_binary_v3_chat_packet_results<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_chat_packet_results,
    )
}

/// Validate the v3 NILData request intrinsic under an explicit service ceiling.
pub fn validate_binary_v3_nildata_request<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_nildata_request,
    )
}

/// Validate the v3 chat JSON decoder under an explicit service ceiling.
pub fn validate_binary_v3_chat_json_decoder<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_chat_json_decoder,
    )
}

/// Validate the v3 JSON and SSE pipeline under an explicit service ceiling.
pub fn validate_binary_v3_genuine_json_sse<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_genuine_json_sse,
    )
}

/// Validate the v3 monotonic clock read under an explicit service ceiling.
pub fn validate_binary_v3_monotonic_clock<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_binary(
        edition,
        ceiling,
        scratch,
        workspace,
        binary_profile::v3_monotonic_clock,
    )
}

/// Validate a textual NIL or binary v5 edition with bounded typed faults.
pub fn validate_typed_faults<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::typed_faults::derivation_profile,
        |workspace, edition| {
            crate::typed_faults::parse(edition, scratch, workspace, validation_purpose::conformance)
        },
    )
}

/// Validate bounded program-owned memory under an explicit service ceiling.
pub fn validate_owned_memory<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::owned_memory::derivation_profile,
        |workspace, edition| {
            crate::owned_memory::parse(edition, scratch, workspace, validation_purpose::conformance)
        },
    )
}

/// Validate ordered integer maps and scoped time operations against a service ceiling.
pub fn validate_parallel_time<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::parallel_time::derivation_profile,
        |workspace, edition| {
            crate::parallel_time::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate typed faults and scoped owned storage against a service ceiling.
pub fn validate_fault_ownership<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::fault_ownership::derivation_profile,
        |workspace, edition| {
            crate::fault_ownership::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate bounded context declarations and console interop against a service ceiling.
pub fn validate_context_interop<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::context_interop::derivation_profile,
        |workspace, edition| {
            crate::context_interop::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded SDK core catalogue and active contract edition.
pub fn validate_bundled_contracts<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_contracts::derivation_profile,
        |workspace, edition| {
            crate::bundled_contracts::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded standard-library map edition against an explicit service ceiling.
pub fn validate_bundled_stdlib_map<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_stdlib_map::derivation_profile,
        |workspace, edition| {
            crate::bundled_stdlib_map::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded byte and character access edition against an explicit service ceiling.
pub fn validate_bundled_byte_access<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_byte_access::derivation_profile,
        |workspace, edition| {
            crate::bundled_byte_access::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded extensions edition against an explicit service ceiling.
pub fn validate_bundled_extensions<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_extensions::derivation_profile,
        |workspace, edition| {
            crate::bundled_extensions::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded guide-constructs edition against an explicit service ceiling.
pub fn validate_bundled_guide_constructs<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_guide_constructs::derivation_profile,
        |workspace, edition| {
            crate::bundled_guide_constructs::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded telemetry-relay edition against an explicit service ceiling.
pub fn validate_telemetry_relay<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::telemetry_relay::derivation_profile,
        |workspace, edition| {
            crate::telemetry_relay::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded bundled entropy edition against an explicit service ceiling.
pub fn validate_bundled_entropy<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_entropy::derivation_profile,
        |workspace, edition| {
            crate::bundled_entropy::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

/// Validate the bounded bundled file time edition against an explicit service ceiling.
pub fn validate_bundled_file_time<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        crate::bundled_file_time::derivation_profile,
        |workspace, edition| {
            crate::bundled_file_time::parse(
                edition,
                scratch,
                workspace,
                validation_purpose::conformance,
            )
        },
    )
}

fn validate_binary<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
    profile: binary_profile,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        profile.derivation_profile(),
        |workspace, edition| {
            binary_execution::parse(
                edition,
                scratch,
                workspace,
                profile,
                validation_purpose::conformance,
            )
        },
    )
}

fn validate_profile<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
    profile: parse_profile,
) -> Result<checked_edition<'a, 'w>, error> {
    validate_with(
        edition,
        ceiling,
        workspace,
        profile.tag(),
        |workspace, edition| workspace.parse(edition, profile, validation_purpose::conformance),
    )
}

fn validate_with<'a, 'w>(
    edition: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
    profile: u32,
    validate: impl FnOnce(&mut validation_workspace<'a>, &'a [u8]) -> Result<(), error>,
) -> Result<checked_edition<'a, 'w>, error> {
    workspace.reset();
    if ceiling & !super::allowed_authority(profile) != 0 {
        return Err(error::ceiling);
    }
    validate(workspace, edition)?;
    let required = workspace.plan.authority;
    if required & !ceiling != 0 {
        return Err(error::ceiling);
    }
    Ok(checked_edition {
        profile,
        edition,
        identity: sha256(edition),
        required,
        granted: required & ceiling,
        plan: &workspace.plan,
    })
}

#[cfg(test)]
mod tests;
