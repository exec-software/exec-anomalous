#![no_std]
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Bounded profile-2 and explicitly selected profile-3 through profile-61 admission.
//! All syntax and references are checked before
//! reachable CFG validation; even dead instructions contribute authority.
//! The immutable plan is accessible only through a complete validation witness.
//! The opt-in host conformance path does not create production admission.

#[cfg(all(feature = "host_conformance", target_os = "none"))]
compile_error!("host_conformance is unavailable for freestanding targets");

pub use anomalous_program_manifest::{
    authority, error, image_header_bytes, manifest_header_bytes, maximum_edition_bytes,
    maximum_image_bytes, maximum_intent_bytes, sha256,
};

#[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
mod validation_storage;
#[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
use validation_storage::validation_scratch;

pub const derivation_profile: u32 = 2;
pub const maximum_functions: usize = 64;
pub const maximum_constants: usize = 128;
pub const maximum_instructions: usize = 4096;
pub const maximum_locals: usize = 128;
pub const maximum_stack_values: usize = 256;
pub const maximum_array_literal_values: usize = maximum_stack_values;
pub const maximum_parameters: usize = 8;
pub const maximum_basic_blocks: usize = 256;
pub const maximum_validation_transfers: usize = 1 << 20;
pub const maximum_name_bytes: usize = 128;
pub const maximum_record_layouts: usize = 64;
pub const maximum_record_fields: usize = 32;
pub const maximum_declared_record_fields: usize = 256;
pub const maximum_global_slots: usize = 128;
pub const maximum_enum_layouts: usize = 64;
pub const maximum_enum_variants: usize = 32;
pub const maximum_declared_enum_variants: usize = 256;
const signature_i64: u8 = 1;
const signature_void: u8 = 5;

#[cfg(not(target_os = "none"))]
pub const maximum_fault_regions: usize = 8;
#[cfg(not(target_os = "none"))]
pub const maximum_fault_slots: usize = 16;
#[cfg(not(target_os = "none"))]
pub const maximum_owned_scopes: usize = 1;

#[cfg(not(target_os = "none"))]
const genuine_sse_edition_bytes: usize = 128 * 1024;
#[cfg(not(target_os = "none"))]
const genuine_sse_decoded_bytes: usize = 160 * 1024;
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const expanded_function_slots: usize = 80;
#[cfg(not(target_os = "none"))]
const genuine_sse_basic_blocks: usize = 512;

#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const function_slots: usize = expanded_function_slots;
#[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
const function_slots: usize = maximum_functions;
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const desktop_basic_blocks: usize = 640;
#[cfg(not(target_os = "none"))]
const validation_block_slots: usize = desktop_basic_blocks;
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const constant_slots: usize = 136;
#[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
const constant_slots: usize = maximum_constants;
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const label_slots: usize = 320;
#[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
const label_slots: usize = maximum_basic_blocks;
#[cfg(target_os = "none")]
const validation_block_slots: usize = maximum_basic_blocks;

const generated_fallthrough_marker: &str = "$ny.generated.nonvoid-fallthrough";
const chat_event: &str = "antimatter::local_chat::Chat_event";

#[derive(Clone, Copy, Eq, PartialEq)]
enum parse_profile {
    flow,
    scalar,
    text,
    array,
    callable,
    record,
    globals,
    enums,
    source_debug,
    typed_scalars,
    nested_records,
    hygienic_locals,
    indexed_storage,
    boolean_control,
    cross_book,
    cross_language,
    class_twins,
    disjoint_classes,
    choice_records,
}

#[derive(Clone, Copy)]
enum validation_purpose {
    production,
    #[cfg(feature = "host_conformance")]
    conformance,
}

#[derive(Clone, Copy)]
enum edition_syntax {
    text,
    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
    text_setup_response(setup_response::metadata),
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    text_preference_response(setup_response::metadata, preference_kind),
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    text_conversation_save(setup_response::metadata),
    #[cfg(not(target_os = "none"))]
    binary,
    #[cfg(not(target_os = "none"))]
    binary_text_bytes,
    #[cfg(not(target_os = "none"))]
    binary_immutable_arrays,
    #[cfg(not(target_os = "none"))]
    binary_text_array_append,
    #[cfg(not(target_os = "none"))]
    binary_typed_record_fields,
    #[cfg(not(target_os = "none"))]
    binary_byte_substring,
    #[cfg(not(target_os = "none"))]
    binary_text_from_byte,
    #[cfg(not(target_os = "none"))]
    binary_sse_process_line,
    #[cfg(not(target_os = "none"))]
    binary_sse_feed,
    #[cfg(not(target_os = "none"))]
    binary_sse_batch_helpers,
    #[cfg(not(target_os = "none"))]
    binary_accept_stream_conditions,
    #[cfg(not(target_os = "none"))]
    binary_chat_event_arrays,
    #[cfg(not(target_os = "none"))]
    binary_nildata_request,
    #[cfg(not(target_os = "none"))]
    binary_chat_json_decoder,
    #[cfg(not(target_os = "none"))]
    binary_genuine_json_sse,
    #[cfg(not(target_os = "none"))]
    binary_monotonic_clock,
    #[cfg(not(target_os = "none"))]
    binary_typed_faults,
    #[cfg(not(target_os = "none"))]
    binary_owned_memory,
    #[cfg(not(target_os = "none"))]
    binary_parallel_time,
    #[cfg(not(target_os = "none"))]
    binary_fault_ownership,
    #[cfg(not(target_os = "none"))]
    binary_context_interop,
    #[cfg(not(target_os = "none"))]
    text_bundled_contracts,
    #[cfg(not(target_os = "none"))]
    text_bundled_stdlib_map,
    #[cfg(not(target_os = "none"))]
    text_bundled_byte_access,
    #[cfg(not(target_os = "none"))]
    text_bundled_extensions,
    #[cfg(not(target_os = "none"))]
    text_bundled_guide_constructs,
    #[cfg(not(target_os = "none"))]
    text_telemetry_relay,
    #[cfg(not(target_os = "none"))]
    text_bundled_entropy,
    #[cfg(not(target_os = "none"))]
    text_bundled_file_time,
}

impl edition_syntax {
    #[cfg(not(target_os = "none"))]
    const fn typed_faults(self) -> bool {
        self.owned_memory() || matches!(self, Self::binary_typed_faults)
    }

    #[cfg(not(target_os = "none"))]
    const fn owned_memory(self) -> bool {
        matches!(self, Self::binary_owned_memory) || self.parallel_time()
    }

    #[cfg(not(target_os = "none"))]
    const fn parallel_time(self) -> bool {
        matches!(self, Self::binary_parallel_time) || self.fault_ownership()
    }

    #[cfg(not(target_os = "none"))]
    const fn fault_ownership(self) -> bool {
        matches!(self, Self::binary_fault_ownership) || self.context_interop()
    }

    #[cfg(not(target_os = "none"))]
    const fn context_interop(self) -> bool {
        matches!(self, Self::binary_context_interop)
            || self.telemetry_relay()
            || self.bundled_contracts()
    }

    const fn telemetry_relay(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::text_telemetry_relay => true,
            _ => false,
        }
    }

    #[cfg(not(target_os = "none"))]
    const fn bundled_entropy(self) -> bool {
        matches!(self, Self::text_bundled_entropy)
    }

    const fn bundled_file_time(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_file_time => true,
            _ => false,
        }
    }

    #[cfg(not(target_os = "none"))]
    const fn verifies_catalogue(self) -> bool {
        self.bundled_contracts() || self.bundled_entropy() || self.bundled_file_time()
    }

    #[cfg(not(target_os = "none"))]
    const fn bundled_contracts(self) -> bool {
        matches!(
            self,
            Self::text_bundled_contracts
                | Self::text_bundled_stdlib_map
                | Self::text_bundled_byte_access
                | Self::text_bundled_extensions
                | Self::text_bundled_guide_constructs
        )
    }

    const fn bundled_stdlib_map(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_stdlib_map => true,
            _ => false,
        }
    }

    fn map_builtin(self, name: &str, arguments: usize) -> Option<operation> {
        #[cfg(not(target_os = "none"))]
        if self.bundled_stdlib_map() {
            return match (name, arguments) {
                ("array__set", 3) => Some(operation::array_set_record),
                ("array__push", 2) => Some(operation::array_push_text_or_record),
                ("panic", 1) => Some(operation::program_panic),
                _ => None,
            };
        }
        let _ = (self, name, arguments);
        None
    }

    fn map_field(self, record: &str, field: &str, field_type: &str) -> bool {
        #[cfg(not(target_os = "none"))]
        {
            self.bundled_stdlib_map() && bundled_stdlib_map::map_field(record, field, field_type)
        }
        #[cfg(target_os = "none")]
        {
            let _ = (self, record, field, field_type);
            false
        }
    }

    const fn decoded_limit(self) -> usize {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(_) => {
                preference_response::conversation_save::maximum_edition_bytes
            }
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_file_time => bundled_file_time::file_time_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_entropy => bundled_entropy::entropy_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_telemetry_relay => telemetry_relay::telemetry_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_guide_constructs => bundled_guide_constructs::guide_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_extensions => bundled_extensions::maximum_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_byte_access => bundled_byte_access::maximum_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_stdlib_map => bundled_stdlib_map::maximum_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::text_bundled_contracts => bundled_contracts::maximum_edition_bytes,
            #[cfg(not(target_os = "none"))]
            Self::binary_genuine_json_sse | Self::binary_monotonic_clock => {
                genuine_sse_decoded_bytes
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => {
                preference_response::desktop::maximum_edition_bytes
            }
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::text_preference_response(_, preference_kind::sidebar) => {
                preference_response::sidebar::maximum_edition_bytes
            }
            _ => maximum_edition_bytes,
        }
    }

    const fn function_limit(self) -> usize {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_genuine_json_sse | Self::binary_monotonic_clock => expanded_function_slots,
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => expanded_function_slots,
            _ => maximum_functions,
        }
    }

    const fn desktop_preference(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => true,
            _ => false,
        }
    }

    const fn conversation_save(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(_) => true,
            _ => false,
        }
    }

    const fn conversation_preference(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            Self::text_preference_response(_, preference_kind::conversation) => true,
            _ => false,
        }
    }

    const fn sidebar_preference(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::text_preference_response(_, preference_kind::sidebar) => true,
            _ => false,
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    fn preference_wrapper_at(self, slot: usize, line: usize) -> bool {
        if self.desktop_preference()
            || (self.conversation_preference()
                && slot == preference_response::desktop::convert_slot)
        {
            return self
                .setup_metadata()
                .is_some_and(|metadata| metadata.wrapper_at(slot, line));
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        if self.sidebar_preference() || self.conversation_save() {
            return preference_response::sidebar::wrapper_slot(slot).is_some_and(|slot| {
                self.setup_metadata()
                    .is_some_and(|metadata| metadata.wrapper_at(slot, line))
            });
        }
        false
    }

    const fn constant_limit(self) -> usize {
        if self.desktop_preference() {
            constant_slots
        } else {
            maximum_constants
        }
    }

    const fn label_limit(self) -> usize {
        if self.desktop_preference() {
            label_slots
        } else {
            maximum_basic_blocks
        }
    }

    const fn partition_checks(self) -> bool {
        cfg!(all(
            target_os = "none",
            feature = "native_desktop_preferences"
        )) && (self.desktop_preference() || self.sidebar_preference() || self.conversation_save())
    }

    const fn block_limit(self) -> usize {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(_) => desktop_basic_blocks,
            #[cfg(not(target_os = "none"))]
            Self::binary_genuine_json_sse | Self::binary_monotonic_clock => {
                genuine_sse_basic_blocks
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => desktop_basic_blocks,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::text_preference_response(_, preference_kind::sidebar) => {
                preference_response::sidebar::maximum_blocks
            }
            _ => maximum_basic_blocks,
        }
    }

    const fn text_byte_ops(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_text_bytes
            | Self::binary_immutable_arrays
            | Self::binary_text_array_append
            | Self::binary_typed_record_fields
            | Self::binary_byte_substring
            | Self::binary_text_from_byte
            | Self::binary_sse_process_line
            | Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn array_push(self) -> Option<operation> {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(_) => Some(operation::array_push_text_or_record),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => {
                Some(operation::array_push_text)
            }
            #[cfg(not(target_os = "none"))]
            Self::binary_immutable_arrays => None,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::text_preference_response(_, preference_kind::sidebar) => {
                Some(operation::array_push_text_or_record)
            }
            #[cfg(not(target_os = "none"))]
            Self::binary_text_array_append
            | Self::binary_typed_record_fields
            | Self::binary_byte_substring
            | Self::binary_text_from_byte
            | Self::binary_sse_process_line => Some(operation::array_push_text),
            #[cfg(not(target_os = "none"))]
            Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => Some(operation::array_push_text_or_record),
            _ => Some(operation::array_push),
        }
    }

    fn typed_record_field(self, field: &str) -> Option<kind> {
        match (self, field) {
            #[cfg(not(target_os = "none"))]
            (Self::text_telemetry_relay, "i32") => Some(kind::integer),
            #[cfg(not(target_os = "none"))]
            (Self::text_telemetry_relay, "array<i64>") => Some(kind::array_integer),
            #[cfg(not(target_os = "none"))]
            (
                Self::binary_typed_record_fields
                | Self::binary_byte_substring
                | Self::binary_text_from_byte
                | Self::binary_sse_process_line
                | Self::binary_sse_feed
                | Self::binary_sse_batch_helpers
                | Self::binary_accept_stream_conditions
                | Self::binary_chat_event_arrays
                | Self::binary_nildata_request
                | Self::binary_chat_json_decoder
                | Self::binary_genuine_json_sse
                | Self::binary_monotonic_clock,
                "text",
            ) => Some(kind::text),
            #[cfg(not(target_os = "none"))]
            (
                Self::binary_typed_record_fields
                | Self::binary_byte_substring
                | Self::binary_text_from_byte
                | Self::binary_sse_process_line
                | Self::binary_sse_feed
                | Self::binary_sse_batch_helpers
                | Self::binary_accept_stream_conditions
                | Self::binary_chat_event_arrays
                | Self::binary_nildata_request
                | Self::binary_chat_json_decoder
                | Self::binary_genuine_json_sse
                | Self::binary_monotonic_clock,
                "bool",
            ) => Some(kind::boolean),
            #[cfg(not(target_os = "none"))]
            (
                Self::binary_typed_record_fields
                | Self::binary_byte_substring
                | Self::binary_text_from_byte
                | Self::binary_sse_process_line
                | Self::binary_sse_feed
                | Self::binary_sse_batch_helpers
                | Self::binary_accept_stream_conditions
                | Self::binary_chat_event_arrays
                | Self::binary_nildata_request
                | Self::binary_chat_json_decoder
                | Self::binary_genuine_json_sse
                | Self::binary_monotonic_clock,
                "array<text>" | "array<String>",
            ) => Some(kind::array_text),
            _ => None,
        }
    }

    const fn byte_substring(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::text_preference_response(_, preference_kind::desktop) => true,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::text_preference_response(_, preference_kind::sidebar) => true,
            #[cfg(not(target_os = "none"))]
            Self::binary_byte_substring
            | Self::binary_text_from_byte
            | Self::binary_sse_process_line
            | Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn text_from_byte(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_text_from_byte
            | Self::binary_sse_process_line
            | Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn sse_process_line(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_sse_process_line
            | Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn sse_feed(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_sse_feed
            | Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn sse_batch_helpers(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_sse_batch_helpers
            | Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn accept_stream_conditions(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_accept_stream_conditions
            | Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn chat_event_arrays(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_chat_event_arrays
            | Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn setup_response(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(_) => true,
            #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
            Self::text_setup_response(_) => true,
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            Self::text_preference_response(_, _) => true,
            _ => false,
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
    const fn setup_metadata(self) -> Option<setup_response::metadata> {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::text_conversation_save(metadata) => Some(metadata),
            Self::text_setup_response(metadata) => Some(metadata),
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            Self::text_preference_response(metadata, _) => Some(metadata),
            _ => None,
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    fn setup_completion(self) -> bool {
        matches!(
            self,
            Self::text_setup_response(metadata) if metadata.completion()
        )
    }

    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    const fn appearance_preference(self) -> bool {
        matches!(
            self,
            Self::text_preference_response(_, preference_kind::appearance)
        )
    }

    const fn nildata_request(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_nildata_request
            | Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    const fn chat_json_decoder(self) -> bool {
        match self {
            #[cfg(not(target_os = "none"))]
            Self::binary_chat_json_decoder
            | Self::binary_genuine_json_sse
            | Self::binary_monotonic_clock => true,
            _ => false,
        }
    }

    #[cfg(not(target_os = "none"))]
    const fn monotonic_clock(self) -> bool {
        matches!(self, Self::binary_monotonic_clock)
    }

    fn chat_event_array_field(self, record: &str, field: &str, field_type: &str) -> bool {
        self.chat_event_arrays()
            && record == "antimatter::local_chat::Chat_turn"
            && field == "events"
            && field_type == "array<antimatter::local_chat::Chat_event>"
    }
}

impl validation_purpose {
    const fn requires_intent(self) -> bool {
        match self {
            Self::production => true,
            #[cfg(feature = "host_conformance")]
            Self::conformance => false,
        }
    }
}

impl parse_profile {
    const fn tag(self) -> u32 {
        match self {
            Self::flow => derivation_profile,
            Self::scalar => scalar::derivation_profile,
            Self::text => text::derivation_profile,
            Self::array => array::derivation_profile,
            Self::callable => callable::derivation_profile,
            Self::record => record::derivation_profile,
            Self::globals => globals::derivation_profile,
            Self::enums => enums::derivation_profile,
            Self::source_debug => source_debug::derivation_profile,
            Self::typed_scalars => typed_scalars::derivation_profile,
            Self::nested_records => nested_records::derivation_profile,
            Self::hygienic_locals => hygienic_locals::derivation_profile,
            Self::indexed_storage => indexed_storage::derivation_profile,
            Self::boolean_control => boolean_control::derivation_profile,
            Self::cross_book => cross_book::derivation_profile,
            Self::cross_language => cross_language::derivation_profile,
            Self::class_twins => class_twins::derivation_profile,
            Self::disjoint_classes => disjoint_classes::derivation_profile,
            Self::choice_records => choice_records::derivation_profile,
        }
    }

    const fn scalar_forms(self) -> bool {
        matches!(
            self,
            Self::scalar
                | Self::text
                | Self::array
                | Self::callable
                | Self::record
                | Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn text_forms(self) -> bool {
        matches!(
            self,
            Self::text
                | Self::array
                | Self::callable
                | Self::record
                | Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn array_forms(self) -> bool {
        matches!(
            self,
            Self::array
                | Self::callable
                | Self::record
                | Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn callable_forms(self) -> bool {
        matches!(
            self,
            Self::callable
                | Self::record
                | Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn record_forms(self) -> bool {
        matches!(
            self,
            Self::record
                | Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn global_forms(self) -> bool {
        matches!(
            self,
            Self::globals
                | Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn enum_forms(self) -> bool {
        matches!(
            self,
            Self::enums
                | Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn typed_scalar_forms(self) -> bool {
        matches!(
            self,
            Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn nested_record_forms(self) -> bool {
        matches!(
            self,
            Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn hygienic_local_forms(self) -> bool {
        matches!(
            self,
            Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn indexed_storage_forms(self) -> bool {
        matches!(
            self,
            Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn source_debug_forms(self) -> bool {
        matches!(
            self,
            Self::source_debug
                | Self::typed_scalars
                | Self::nested_records
                | Self::hygienic_locals
                | Self::indexed_storage
                | Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn boolean_control_forms(self) -> bool {
        matches!(
            self,
            Self::boolean_control
                | Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn cross_book_forms(self) -> bool {
        matches!(
            self,
            Self::cross_book
                | Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn class_dispatch_forms(self) -> bool {
        matches!(
            self,
            Self::cross_language
                | Self::class_twins
                | Self::disjoint_classes
                | Self::choice_records
        )
    }

    const fn abstract_class_forms(self) -> bool {
        matches!(
            self,
            Self::class_twins | Self::disjoint_classes | Self::choice_records
        )
    }

    const fn choice_record_forms(self) -> bool {
        matches!(self, Self::choice_records)
    }

    const fn disjoint_class_forms(self) -> bool {
        matches!(self, Self::disjoint_classes | Self::choice_records)
    }
}

/// Explicit opt-in for bounded compiler temporary locals and integer ADD.
/// Profile 2 retains its original grammar and never selects this parser policy.
pub mod scalar {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 3;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::scalar)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::scalar)
    }
}

/// Explicit opt-in for signed hexadecimal integers and text/text concatenation.
/// Existing profile-2 and profile-3 entry points retain their original grammar.
pub mod text {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 4;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::text)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::text)
    }
}

/// Explicit opt-in for immutable, typed integer/text array literals and reads.
/// Existing entry points retain their original grammar and signature types.
pub mod array {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 5;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::array)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::array)
    }
}

/// Explicit opt-in for typed references to declared internal functions.
/// Earlier entry points retain their original grammar and call resolution.
pub mod callable {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 6;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::callable)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::callable)
    }
}

/// Explicit opt-in for nominal mutable records with declared i64 fields.
pub mod record {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 7;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::record)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::record)
    }
}

/// Explicit opt-in for module i64 globals and integer-to-text conversion.
pub mod globals {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 8;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::globals)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::globals)
    }
}

/// Explicit opt-in for nominal unit/i64 enums with checked extraction shape.
pub mod enums {
    use super::{admitted_program, error, parse_profile, validation_workspace};

    pub const derivation_profile: u32 = 9;

    /// Validates completely before publishing any output bytes.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        super::encode_profile(edition, output, workspace, parse_profile::enums)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        super::admit_profile(image, ceiling, workspace, parse_profile::enums)
    }
}

/// Explicit profile-10 source locations and lexical bindings; descriptive only.
pub mod source_debug;

/// Explicit profile-11 boolean, byte and finite binary64 scalar values.
pub mod typed_scalars;

/// Explicit profile-12 nested records and bounded concrete generic identities.
pub mod nested_records;

/// Explicit profile-13 canonical compiler-generated local storage identities.
pub mod hygienic_locals;

/// Explicit profile-14 integer indexed writes, array extension and opaque buffers.
pub mod indexed_storage;

/// Explicit profile-15 boolean control, normalized local joins and f64 builtin output.
pub mod boolean_control;

/// Explicit profile-16 text fields, concrete class markers and boolean builtin output.
pub mod cross_book;

/// Explicit profile-17 single-level inheritance and virtual method calls.
pub mod cross_language;

/// Explicit profile-18 abstract slots, nonvirtual methods, and transitive views.
pub mod class_twins;

/// Explicit profile-19 inheritance from two disjoint, unambiguous branches.
pub mod disjoint_classes;

/// Explicit profile-20 typed standard-library choices in records.
pub mod choice_records;

/// Explicit admission for the bounded setup response edition.
#[cfg(any(not(target_os = "none"), feature = "native_setup"))]
pub mod setup_response;

/// Explicit read-only Antimatter renderer preference profiles.
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub mod preference_response;
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub use preference_response::preference_kind;

/// Explicit profile-21 bounded binary NIL v5 admission.
#[cfg(not(target_os = "none"))]
pub mod binary_v5;

#[cfg(not(target_os = "none"))]
mod binary_framing;

#[cfg(not(target_os = "none"))]
mod binary_execution;

#[cfg(not(target_os = "none"))]
mod typed_fault_flow;

#[cfg(not(target_os = "none"))]
mod owned_memory_flow;

#[cfg(not(target_os = "none"))]
mod parallel_time_flow;

#[cfg(not(target_os = "none"))]
mod context_interop_flow;

#[cfg(not(target_os = "none"))]
mod contracts_catalogue;

/// Explicit profile-46 host admission for a verified bundled core catalogue.
#[cfg(not(target_os = "none"))]
pub mod bundled_contracts;

/// Explicit profile-47 host admission for the bounded bundled stdlib map slice.
#[cfg(not(target_os = "none"))]
pub mod bundled_stdlib_map;

/// Explicit profile-48 host admission for the bounded bundled byte-access slice.
#[cfg(not(target_os = "none"))]
pub mod bundled_byte_access;

/// Explicit profile-49 host admission for the bounded bundled extension-method slice.
#[cfg(not(target_os = "none"))]
pub mod bundled_extensions;

/// Explicit profile-50 host admission for the bounded bundled guide constructs.
#[cfg(not(target_os = "none"))]
pub mod bundled_guide_constructs;

/// Explicit profile-51 host admission for the bounded unbundled telemetry relay.
#[cfg(not(target_os = "none"))]
pub mod telemetry_relay;

/// Explicit profile-52 host admission for the bounded bundled entropy edition.
#[cfg(not(target_os = "none"))]
pub mod bundled_entropy;

/// Explicit profile-53 host admission for the bounded bundled file-time edition.
#[cfg(not(target_os = "none"))]
pub mod bundled_file_time;

/// Explicit profile-45 admission for bounded context metadata and console interop.
#[cfg(not(target_os = "none"))]
pub mod context_interop;

/// Explicit profile-44 admission for typed faults across bounded owned scopes.
#[cfg(not(target_os = "none"))]
pub mod fault_ownership;

/// Explicit profile-43 admission for bounded scalar maps and time services.
#[cfg(not(target_os = "none"))]
pub mod parallel_time;

/// Explicit profile-42 admission for bounded owned memory in textual or v5 NIL.
#[cfg(not(target_os = "none"))]
pub mod owned_memory;

/// Explicit profile-41 admission for bounded typed faults in textual or v5 NIL.
#[cfg(not(target_os = "none"))]
pub mod typed_faults;

/// Bounded host inspection and explicit binary NIL v3 admission.
#[cfg(not(target_os = "none"))]
pub mod binary_v3;

mod class_dispatch;
pub use class_dispatch::method_target;

/// Raw host language checks, deliberately separate from manifest admission.
#[cfg(feature = "host_conformance")]
pub mod conformance;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum kind {
    integer,
    boolean,
    byte,
    float,
    text,
    array_integer,
    /// Bounded signed-i32 storage used for the bundled vector length cell.
    #[cfg(not(target_os = "none"))]
    array_integer32,
    array_text,
    /// Array of handles with one exact nominal record layout.
    array_record(u8),
    /// Canonical representative function index for an exact declared signature.
    function(u8),
    /// Exact nominal layout visible through a record or class handle.
    record(u8),
    enumeration(u8),
    /// Opaque i64 storage from ALLOC, with no source-level signature spelling.
    buffer_integer,
    /// A frame-local bounded handle to program-owned i64 storage.
    #[cfg(not(target_os = "none"))]
    pointer_integer,
    /// A frame-local bounded handle to scoped program-owned u8 storage.
    #[cfg(not(target_os = "none"))]
    pointer_byte,
    /// A frame-local handle to explicitly released program-owned byte storage.
    #[cfg(not(target_os = "none"))]
    buffer_byte,
}

/// Explicit profile-11 conversions. Floating-point identity is the only
/// admitted floating conversion; all other targets consume integral kinds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum scalar_cast {
    boolean,
    byte,
    integer32,
    integer64,
    float_identity,
}

/// Exact provider operations exposed by the verified entropy wrappers.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum entropy_form {
    bytes,
    hex,
    below,
}

/// Exact operations exposed by the verified file-time wrappers.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum file_time_form {
    modified_at,
    size,
    write_text,
    delete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum operation {
    integer(i64),
    /// A canonical zero/one argument to a checked boolean-normalizing callee.
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    boolean_literal(bool),
    /// Exact finite IEEE-754 binary64 bits, including the sign of zero.
    float(u64),
    scalar_cast(scalar_cast),
    text(usize),
    concat,
    /// Consume text and an integer index to read one decoded byte, or return -1.
    text_byte_at,
    /// Consume text and return its decoded byte length.
    text_byte_length,
    /// Consume an integer and return its one-byte text, or empty text out of range.
    text_from_byte,
    /// Consume an integer and form the wrapper's declared Result layout.
    #[cfg(not(target_os = "none"))]
    entropy {
        form: entropy_form,
        layout: u8,
    },
    /// Consume a path and optional write contents, returning the wrapper's Result.
    #[cfg(not(target_os = "none"))]
    file_time {
        form: file_time_form,
        layout: u8,
    },
    /// Consume an integer Unicode scalar and return its UTF-8 bytes.
    #[cfg(not(target_os = "none"))]
    convert_i32_to_char,
    nildata_request {
        boolean: bool,
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        desktop: bool,
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        completion: bool,
    },
    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
    setup_state_read {
        layout: u8,
    },
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    preference_read {
        layout: u8,
        preference: preference_kind,
    },
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    initialize_appearance_default,
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    load_appearance_default(usize),
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    initialize_desktop_default,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    load_desktop_default(usize),
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    initialize_sidebar_default,
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    load_sidebar_default(usize),
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    desktop_char_code,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    desktop_char_from_code,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    desktop_truth_load(usize),
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    desktop_text_order(&'static str),
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    setup_state_write {
        layout: u8,
    },
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    setup_clock_read,
    /// Read one signed millisecond value from the granted monotonic clock service.
    #[cfg(not(target_os = "none"))]
    monotonic_clock_read,
    #[cfg(not(target_os = "none"))]
    wall_clock_read,
    #[cfg(not(target_os = "none"))]
    sleep,
    #[cfg(not(target_os = "none"))]
    parallel_map(usize),
    /// Consume text and return the declared Result<i64,text> layout.
    convert_try_to_i64 {
        layout: u8,
    },
    /// Consume text, a byte start and a byte length, and return the raw slice.
    text_substring,
    /// Elements are integers, text, or exact nominal SSE event records.
    array_literal {
        count: usize,
        element: kind,
    },
    #[cfg(not(target_os = "none"))]
    array_new_i32(usize),
    array_len,
    array_get,
    /// Consume an integer array or buffer, integer index and integer value.
    array_set,
    /// Replace an element of a nominal map-entry array using its exact layout.
    #[cfg(not(target_os = "none"))]
    array_set_record,
    /// Consume an integer array and integer value; mutate the shared array.
    array_push,
    /// Consume a text array and text value; append to the shared array.
    array_push_text,
    /// Consume a text or event array and its corresponding element.
    array_push_text_or_record,
    /// Consume an explicit integer count and produce an opaque integer buffer.
    buffer_alloc,
    /// Consume an opaque integer buffer; aliases are checked by the executor.
    buffer_free,
    #[cfg(not(target_os = "none"))]
    own_enter(u16),
    #[cfg(not(target_os = "none"))]
    own_leave,
    #[cfg(not(target_os = "none"))]
    own_alloc,
    #[cfg(not(target_os = "none"))]
    own_alloc_byte,
    #[cfg(not(target_os = "none"))]
    own_bind(usize),
    #[cfg(not(target_os = "none"))]
    own_move(usize),
    #[cfg(not(target_os = "none"))]
    pointer_add,
    #[cfg(not(target_os = "none"))]
    pointer_read,
    #[cfg(not(target_os = "none"))]
    pointer_write,
    #[cfg(not(target_os = "none"))]
    byte_buffer_alloc,
    #[cfg(not(target_os = "none"))]
    reference_local(usize),
    record_new(u8),
    /// Global field-name identity; membership is proved against the receiver.
    record_get(u8),
    record_set(u8),
    /// Replace a plain class handle's view with a checked ancestor layout.
    class_upcast(u8),
    method_call {
        static_layout: u8,
        slot: u8,
        /// All stack operands, with the receiver below the explicit arguments.
        arguments: usize,
    },
    enum_new {
        layout: u8,
        variant: u8,
    },
    enum_is {
        layout: u8,
        variant: u8,
    },
    enum_unwrap {
        layout: u8,
        payload: bool,
    },
    enum_unwrap_typed {
        layout: u8,
        payload: Option<kind>,
    },
    /// Unwrap an ordinary integer payload with its exact declared wire width.
    #[cfg(not(target_os = "none"))]
    enum_unwrap_integer_payload {
        layout: u8,
        narrow: bool,
    },
    load(usize),
    store(usize),
    global_load(usize),
    global_store(usize),
    integer_text,
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    conversation_input,
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    less_than_boolean,
    /// Format a validated boolean as the NIL integer spelling zero or one.
    #[cfg(not(target_os = "none"))]
    boolean_text,
    binary {
        opcode: &'static str,
        width: &'static str,
    },
    compare(&'static str),
    /// Compare decoded text, producing the existing integer comparison result.
    text_equal,
    text_not_equal,
    cast(&'static str),
    negate(&'static str),
    not,
    pop,
    nop,
    label,
    jump(usize),
    branch {
        target: usize,
        nonzero: bool,
    },
    call(usize),
    function(usize),
    call_local {
        local: usize,
        arguments: usize,
    },
    ret,
    generated_fallthrough,
    /// Terminate execution using a single text argument and no service authority.
    program_panic,
    #[cfg(not(target_os = "none"))]
    fault_enter {
        region: u16,
        landing: usize,
    },
    #[cfg(not(target_os = "none"))]
    fault_leave(u16),
    #[cfg(not(target_os = "none"))]
    fault_raise(u8),
    #[cfg(not(target_os = "none"))]
    fault_save(u8),
    #[cfg(not(target_os = "none"))]
    fault_match {
        slot: u8,
        layout: u8,
    },
    #[cfg(not(target_os = "none"))]
    fault_bind {
        slot: u8,
        layout: u8,
    },
    #[cfg(not(target_os = "none"))]
    fault_drop(u8),
    #[cfg(not(target_os = "none"))]
    fault_resume(u8),
    #[cfg(not(target_os = "none"))]
    fault_rethrow(u8),
    console {
        newline: bool,
    },
    /// Profile-15 CALL fallback only; integer, text or finite f64 output.
    builtin_console {
        newline: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct instruction {
    pub operation: operation,
    pub line: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct constant<'a> {
    pub name: &'a str,
    pub escaped: &'a str,
    pub line: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct record_layout<'a> {
    pub name: &'a str,
    context: Option<&'a str>,
    fields: [u8; maximum_record_fields],
    field_kinds: [kind; maximum_record_fields],
    field_count: usize,
}

impl<'a> record_layout<'a> {
    const fn empty() -> Self {
        Self {
            name: "",
            context: None,
            fields: [0; maximum_record_fields],
            field_kinds: [kind::integer; maximum_record_fields],
            field_count: 0,
        }
    }
    pub const fn context(&self) -> Option<&'a str> {
        self.context
    }
    /// Global field-name IDs in this layout's declaration order.
    pub fn field_ids(&self) -> &[u8] {
        &self.fields[..self.field_count]
    }
    /// Exact field kinds, parallel to `field_ids` in declaration order.
    pub fn field_kinds(&self) -> &[kind] {
        &self.field_kinds[..self.field_count]
    }
    /// Resolve a global field-name ID within this exact nominal layout.
    pub fn field_kind(&self, field_id: u8) -> Option<kind> {
        self.field_ids()
            .iter()
            .position(|field| *field == field_id)
            .map(|index| self.field_kinds[index])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct function<'a> {
    pub name: &'a str,
    pub start: usize,
    /// Exclusive instruction index.
    pub end: usize,
    pub return_kind: Option<kind>,
    pub local_count: usize,
    parameters: [kind; maximum_parameters],
    parameter_names: [&'a str; maximum_parameters],
    parameter_count: usize,
    signature_types: [u8; maximum_parameters + 1],
    signature: u8,
    local_names: [&'a str; maximum_locals],
    local_stored: [bool; maximum_locals],
}

#[derive(Clone, Copy, Debug)]
pub struct enum_variant<'a> {
    pub name: &'a str,
    pub has_payload: bool,
    pub payload_kind: Option<kind>,
    #[cfg(not(target_os = "none"))]
    pub integer32_payload: bool,
}

impl enum_variant<'_> {
    fn matches_payload(&self, payload: Option<kind>, narrow: bool) -> bool {
        #[cfg(not(target_os = "none"))]
        let width_matches = self.integer32_payload == narrow;
        #[cfg(target_os = "none")]
        let width_matches = !narrow;
        self.payload_kind == payload && width_matches
    }
}

#[derive(Clone, Copy, Debug)]
pub struct enum_layout<'a> {
    pub name: &'a str,
    context: Option<&'a str>,
    choice: Option<choice_records::choice<'a>>,
    variants: [enum_variant<'a>; maximum_enum_variants],
    variant_count: usize,
}

impl<'a> enum_layout<'a> {
    const fn empty() -> Self {
        Self {
            name: "",
            context: None,
            choice: None,
            variants: [enum_variant {
                name: "",
                has_payload: false,
                payload_kind: None,
                #[cfg(not(target_os = "none"))]
                integer32_payload: false,
            }; maximum_enum_variants],
            variant_count: 0,
        }
    }
    pub const fn context(&self) -> Option<&'a str> {
        self.context
    }
    pub fn variants(&self) -> &[enum_variant<'a>] {
        &self.variants[..self.variant_count]
    }
}

impl function<'_> {
    const fn empty() -> Self {
        Self {
            name: "",
            start: 0,
            end: 0,
            return_kind: None,
            local_count: 0,
            parameters: [kind::integer; maximum_parameters],
            parameter_names: [""; maximum_parameters],
            parameter_count: 0,
            signature_types: [0; maximum_parameters + 1],
            signature: 0,
            local_names: [""; maximum_locals],
            local_stored: [false; maximum_locals],
        }
    }
    pub fn parameter_kinds(&self) -> &[kind] {
        &self.parameters[..self.parameter_count]
    }
    /// Index of the first function with this exact declared signature.
    /// Unlike scalar operand kinds, this identity distinguishes i32 from i64.
    pub const fn signature(&self) -> u8 {
        self.signature
    }
}

pub struct program<'a> {
    functions: [function<'a>; function_slots],
    function_count: usize,
    instructions: [instruction; maximum_instructions],
    instruction_count: usize,
    source_debug_lines: [Option<&'a str>; maximum_instructions],
    constants: [constant<'a>; constant_slots],
    constant_count: usize,
    records: [record_layout<'a>; maximum_record_layouts],
    record_count: usize,
    field_names: [&'a str; maximum_declared_record_fields],
    field_name_count: usize,
    declared_field_count: usize,
    global_names: [&'a str; maximum_global_slots],
    #[cfg(not(target_os = "none"))]
    global_integer32: [bool; maximum_global_slots],
    global_count: usize,
    enumerations: [enum_layout<'a>; maximum_enum_layouts],
    enumeration_count: usize,
    declared_variant_count: usize,
    classes: class_dispatch::class_plan<'a>,
    main: usize,
    intent: &'a str,
    authority: u64,
}

impl<'a> program<'a> {
    const fn new() -> Self {
        Self {
            functions: [function::empty(); function_slots],
            function_count: 0,
            instructions: [instruction {
                operation: operation::nop,
                line: 0,
            }; maximum_instructions],
            instruction_count: 0,
            source_debug_lines: [None; maximum_instructions],
            constants: [constant {
                name: "",
                escaped: "",
                line: 0,
            }; constant_slots],
            constant_count: 0,
            records: [record_layout::empty(); maximum_record_layouts],
            record_count: 0,
            field_names: [""; maximum_declared_record_fields],
            field_name_count: 0,
            declared_field_count: 0,
            global_names: [""; maximum_global_slots],
            #[cfg(not(target_os = "none"))]
            global_integer32: [false; maximum_global_slots],
            global_count: 0,
            enumerations: [enum_layout::empty(); maximum_enum_layouts],
            enumeration_count: 0,
            declared_variant_count: 0,
            classes: class_dispatch::class_plan::new(),
            main: usize::MAX,
            intent: "",
            authority: 0,
        }
    }
    pub fn functions(&self) -> &[function<'a>] {
        &self.functions[..self.function_count]
    }
    pub fn instructions(&self) -> &[instruction] {
        &self.instructions[..self.instruction_count]
    }
    /// Descriptive source metadata for a global plan instruction index.
    /// Its own instruction index is relative to the containing function.
    /// This does not resolve a filesystem path or establish runtime types.
    pub fn source_debug(&self, instruction_index: usize) -> Option<source_debug::record<'a>> {
        if instruction_index >= self.instruction_count {
            return None;
        }
        // Stored lines have been validated completely before a plan is exposed.
        source_debug::view(self.source_debug_lines[instruction_index]?)
    }
    pub fn constants(&self) -> &[constant<'a>] {
        &self.constants[..self.constant_count]
    }
    pub const fn main(&self) -> usize {
        self.main
    }
    pub fn record_layouts(&self) -> &[record_layout<'a>] {
        &self.records[..self.record_count]
    }
    pub fn record_field_names(&self) -> &[&'a str] {
        &self.field_names[..self.field_name_count]
    }
    /// Explicit module slots in first textual access order. Loads need not have
    /// a corresponding store; runtime checks their per-execution initialization.
    pub fn global_names(&self) -> &[&'a str] {
        &self.global_names[..self.global_count]
    }
    /// Whether the slot requires a signed 32-bit value.
    #[cfg(not(target_os = "none"))]
    pub fn global_is_i32(&self, index: usize) -> bool {
        index < self.global_count && self.global_integer32[index]
    }
    pub fn enum_layouts(&self) -> &[enum_layout<'a>] {
        &self.enumerations[..self.enumeration_count]
    }

    /// Whether the second view is the same class or a descendant of the first.
    pub fn class_assignable(&self, static_layout: u8, dynamic_layout: u8) -> bool {
        self.classes.assignable(static_layout, dynamic_layout)
    }

    /// Resolve one checked method body for the receiver's actual class.
    pub fn method_target(
        &self,
        static_layout: u8,
        slot: u8,
        dynamic_layout: u8,
    ) -> Option<method_target> {
        self.classes.target(static_layout, slot, dynamic_layout)
    }
}

#[derive(Clone, Copy)]
struct label<'a> {
    name: &'a str,
    target: usize,
    owner: usize,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum local_type {
    exact(kind),
    // Validation-only predecessor union. It never enters a signature or stack.
    boolean_integer,
}

impl local_type {
    fn boolean_integer_member(self) -> bool {
        matches!(
            self,
            Self::exact(kind::boolean | kind::integer) | Self::boolean_integer
        )
    }

    fn merge(self, incoming: Self, profile: parse_profile) -> Result<Self, error> {
        if self == incoming {
            Ok(self)
        } else if profile.boolean_control_forms()
            && self.boolean_integer_member()
            && incoming.boolean_integer_member()
        {
            Ok(Self::boolean_integer)
        } else {
            Err(error::syntax)
        }
    }
}

#[derive(Clone, Copy)]
struct flow_state {
    stack: [kind; maximum_stack_values],
    depth: usize,
    locals: [Option<local_type>; maximum_locals],
    #[cfg(not(target_os = "none"))]
    faults: typed_fault_flow::fault_state,
    #[cfg(not(target_os = "none"))]
    memory: owned_memory_flow::memory_state,
}

impl flow_state {
    const fn empty() -> Self {
        Self {
            stack: [kind::integer; maximum_stack_values],
            depth: 0,
            locals: [None; maximum_locals],
            #[cfg(not(target_os = "none"))]
            faults: typed_fault_flow::fault_state::empty(),
            #[cfg(not(target_os = "none"))]
            memory: owned_memory_flow::memory_state::empty(),
        }
    }
    fn push(&mut self, value: kind) -> Result<(), error> {
        if self.depth == maximum_stack_values {
            return Err(error::limit);
        }
        self.stack[self.depth] = value;
        self.depth += 1;
        Ok(())
    }
    fn pop(&mut self) -> Result<kind, error> {
        self.truncate(self.depth.checked_sub(1).ok_or(error::syntax)?)?;
        Ok(self.stack[self.depth])
    }
    fn truncate(&mut self, depth: usize) -> Result<(), error> {
        #[cfg(not(target_os = "none"))]
        if depth < self.faults.floor() {
            return Err(error::syntax);
        }
        self.depth = depth;
        Ok(())
    }
    fn integer(&mut self) -> Result<(), error> {
        if self.pop()? != kind::integer {
            return Err(error::syntax);
        }
        Ok(())
    }
    fn call(&mut self, function: &function<'_>, arguments: usize) -> Result<(), error> {
        if arguments != function.parameter_count {
            return Err(error::syntax);
        }
        let base = self.depth.checked_sub(arguments).ok_or(error::syntax)?;
        if self.stack[base..self.depth] != *function.parameter_kinds() {
            return Err(error::syntax);
        }
        self.truncate(base)?;
        if let Some(kind) = function.return_kind {
            self.push(kind)?;
        }
        Ok(())
    }
    fn truth(&mut self, profile: parse_profile) -> Result<(), error> {
        let value = self.pop()?;
        if value != kind::integer && !(profile.boolean_control_forms() && value == kind::boolean) {
            return Err(error::syntax);
        }
        Ok(())
    }
}

/// Caller-owned fixed storage. Failed validation cannot expose a plan; a live
/// validation witness immutably borrows the workspace and prevents its reuse.
pub struct validation_workspace<'a> {
    plan: program<'a>,
    #[cfg(not(target_os = "none"))]
    faults: typed_fault_flow::fault_validation<'a>,
    #[cfg(not(target_os = "none"))]
    time_wrappers: parallel_time_flow::time_wrappers<'a>,
    #[cfg(not(target_os = "none"))]
    context_declarations: context_interop_flow::context_declarations<'a>,
    #[cfg(not(target_os = "none"))]
    contracts_catalogue: contracts_catalogue::catalogue<'a>,
    #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
    scratch: validation_scratch<'a>,
    #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
    references: [(&'a str, usize); maximum_instructions],
    record_field_types: [&'a str; maximum_declared_record_fields],
    #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
    labels: [label<'a>; label_slots],
    label_count: usize,
    block_start: [bool; maximum_instructions],
    blocks: [usize; validation_block_slots],
    block_count: usize,
    #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
    states: [flow_state; validation_block_slots],
    seen: [bool; validation_block_slots],
    queued: [bool; validation_block_slots],
    queue: [usize; validation_block_slots],
    queue_head: usize,
    queue_length: usize,
    // A loop may widen a STORE's input after its first visit. Recheck these
    // conflicts at convergence instead of depending on predecessor visit order.
    store_conflicts: [bool; maximum_instructions],
}

impl<'a> Default for validation_workspace<'a> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> validation_workspace<'a> {
    pub const fn new() -> Self {
        Self {
            plan: program::new(),
            #[cfg(not(target_os = "none"))]
            faults: typed_fault_flow::fault_validation::new(),
            #[cfg(not(target_os = "none"))]
            time_wrappers: parallel_time_flow::time_wrappers::new(),
            #[cfg(not(target_os = "none"))]
            context_declarations: context_interop_flow::context_declarations::new(),
            #[cfg(not(target_os = "none"))]
            contracts_catalogue: contracts_catalogue::catalogue::new(),
            #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
            scratch: validation_scratch::new(),
            #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
            references: [("", 0); maximum_instructions],
            record_field_types: [""; maximum_declared_record_fields],
            #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
            labels: [label {
                name: "",
                target: 0,
                owner: 0,
            }; label_slots],
            label_count: 0,
            block_start: [false; maximum_instructions],
            blocks: [0; validation_block_slots],
            block_count: 0,
            #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
            states: [flow_state::empty(); validation_block_slots],
            seen: [false; validation_block_slots],
            queued: [false; validation_block_slots],
            queue: [0; validation_block_slots],
            queue_head: 0,
            queue_length: 0,
            store_conflicts: [false; maximum_instructions],
        }
    }

    fn references(&self) -> Result<&[(&'a str, usize); maximum_instructions], error> {
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        return Ok(&self.scratch.tables()?.references);

        #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
        Ok(&self.references)
    }

    fn references_mut(&mut self) -> Result<&mut [(&'a str, usize); maximum_instructions], error> {
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        return Ok(&mut self.scratch.tables_mut()?.references);

        #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
        Ok(&mut self.references)
    }

    fn labels(&self) -> Result<&[label<'a>], error> {
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        return Ok(&self.scratch.tables()?.labels[..self.label_count]);

        #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
        Ok(&self.labels[..self.label_count])
    }

    fn push_label(&mut self, value: label<'a>) -> Result<(), error> {
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        let labels = &mut self.scratch.tables_mut()?.labels;
        #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
        let labels = &mut self.labels;

        labels[self.label_count] = value;
        self.label_count += 1;
        Ok(())
    }

    fn states(&mut self) -> Result<&mut [flow_state; validation_block_slots], error> {
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        return self.scratch.states();

        #[cfg(not(all(target_os = "none", feature = "native_desktop_preferences")))]
        Ok(&mut self.states)
    }

    fn reset(&mut self) {
        #[cfg(not(target_os = "none"))]
        self.faults.reset();
        #[cfg(not(target_os = "none"))]
        {
            self.time_wrappers = parallel_time_flow::time_wrappers::new();
            self.context_declarations = context_interop_flow::context_declarations::new();
            self.contracts_catalogue = contracts_catalogue::catalogue::new();
        }
        self.plan.function_count = 0;
        self.plan.instruction_count = 0;
        self.plan.source_debug_lines.fill(None);
        self.plan.constant_count = 0;
        self.plan.record_count = 0;
        self.plan.field_name_count = 0;
        self.plan.declared_field_count = 0;
        self.record_field_types.fill("");
        self.plan.global_count = 0;
        self.plan.enumeration_count = 0;
        self.plan.declared_variant_count = 0;
        self.plan.classes.reset();
        self.plan.main = usize::MAX;
        self.plan.intent = "";
        self.plan.authority = 0;
        self.label_count = 0;
        self.block_count = 0;
        self.block_start.fill(false);
        self.seen.fill(false);
        self.queued.fill(false);
        self.queue_head = 0;
        self.queue_length = 0;
        self.store_conflicts.fill(false);
    }

    fn parse(
        &mut self,
        edition: &'a [u8],
        profile: parse_profile,
        purpose: validation_purpose,
    ) -> Result<(), error> {
        self.parse_with_syntax(edition, profile, purpose, edition_syntax::text)
    }

    fn parse_with_syntax(
        &mut self,
        edition: &'a [u8],
        profile: parse_profile,
        purpose: validation_purpose,
        syntax: edition_syntax,
    ) -> Result<(), error> {
        self.reset();
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        self.scratch.begin_parsing();
        if edition.is_empty() || edition.len() > syntax.decoded_limit() {
            return Err(error::edition);
        }
        let text = core::str::from_utf8(edition).map_err(|_| error::edition)?;
        if text
            .chars()
            .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
        {
            return Err(error::syntax);
        }
        let mut lines = text.split('\n').enumerate();
        if lines.next().map(|(_, line)| line) != Some("# NIL Textual Module") {
            return Err(error::syntax);
        }
        #[cfg(not(target_os = "none"))]
        if syntax.verifies_catalogue() {
            self.contracts_catalogue = match syntax {
                edition_syntax::text_bundled_file_time => {
                    contracts_catalogue::catalogue::scan_file_time(text)
                }
                edition_syntax::text_bundled_entropy => {
                    contracts_catalogue::catalogue::scan_entropy(text)
                }
                edition_syntax::text_bundled_guide_constructs => {
                    contracts_catalogue::catalogue::scan_guide_constructs(text)
                }
                edition_syntax::text_bundled_extensions => {
                    contracts_catalogue::catalogue::scan_extensions(text)
                }
                edition_syntax::text_bundled_byte_access => {
                    contracts_catalogue::catalogue::scan_byte_access(text)
                }
                edition_syntax::text_bundled_stdlib_map => {
                    contracts_catalogue::catalogue::scan_map(text)
                }
                _ => contracts_catalogue::catalogue::scan(text),
            }
            .map_err(|_| error::edition)?;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.context_interop() {
            self.context_declarations = if syntax.telemetry_relay() {
                context_interop_flow::context_declarations::scan_telemetry(
                    text,
                    telemetry_relay::book(text).ok_or(error::edition)?,
                )?
            } else {
                context_interop_flow::context_declarations::scan_with(text, |line| {
                    syntax.bundled_contracts() && self.contracts_catalogue.skip_line(line)
                })?
            };
        }
        let (mut module, mut constants, mut declaration, mut records) =
            (false, false, false, false);
        let mut pending_context: Option<&'a str> = None;
        let mut active: Option<usize> = None;
        let mut active_record: Option<usize> = None;
        let mut active_class = None;
        let mut methods =
            [class_dispatch::method_declaration::empty(); class_dispatch::maximum_methods];
        let mut enum_section = false;
        let mut active_enum: Option<usize> = None;
        let mut pending_debug: Option<&'a str> = None;
        #[cfg(not(target_os = "none"))]
        let mut pending_time_wrapper: Option<parallel_time_flow::pending_wrapper<'a>> = None;
        for (line_number, raw) in lines {
            #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
            if let Some(metadata) = syntax.setup_metadata() {
                let alias = metadata.skips_alias(line_number);
                if alias || metadata.skips_annotation(line_number) {
                    if !module
                        || active.is_some()
                        || active_record.is_some()
                        || active_class.is_some()
                        || active_enum.is_some()
                        || pending_context.is_some()
                        || declaration
                        || (alias && (!enum_section || self.plan.function_count != 0))
                    {
                        return Err(error::syntax);
                    }
                    continue;
                }
            }
            #[cfg(not(target_os = "none"))]
            if (syntax.context_interop() && self.context_declarations.skip_line(line_number))
                || (syntax.verifies_catalogue() && self.contracts_catalogue.skip_line(line_number))
            {
                if !module
                    || active.is_some()
                    || active_record.is_some()
                    || active_class.is_some()
                    || active_enum.is_some()
                    || pending_time_wrapper.is_some()
                    || pending_context.is_some()
                    || declaration
                {
                    return Err(error::syntax);
                }
                continue;
            }
            let line = trim(raw);
            if line.is_empty() {
                continue;
            }
            #[cfg(not(target_os = "none"))]
            if syntax.verifies_catalogue() && self.denies_catalogue_reference(line) {
                return Err(error::unsupported);
            }
            #[cfg(not(target_os = "none"))]
            if let Some(wrapper) = &mut pending_time_wrapper {
                if wrapper.consume(line)? {
                    self.time_wrappers.register(wrapper)?;
                    pending_time_wrapper = None;
                }
                continue;
            }
            if let Some(owner) = active_class {
                if line == "end class" {
                    active_class = None;
                } else if profile.class_dispatch_forms() {
                    self.plan.classes.parse_row(
                        owner,
                        line,
                        profile,
                        &self.plan.records[..self.plan.record_count],
                        &mut methods,
                    )?;
                } else {
                    return Err(error::unsupported);
                }
                continue;
            }
            if profile.source_debug_forms() && source_debug::is_record(line) {
                let owner = active.ok_or(error::syntax)?;
                if pending_debug.is_some() {
                    return Err(error::syntax);
                }
                source_debug::validate(
                    line,
                    self.plan.instruction_count - self.plan.functions[owner].start,
                )?;
                pending_debug = Some(line);
                continue;
            }
            if let Some(owner) = active_enum {
                let layout = &mut self.plan.enumerations[owner];
                if line == "end enum" {
                    if layout.choice.is_some() && layout.variant_count != 2 {
                        return Err(error::syntax);
                    }
                    active_enum = None;
                } else {
                    let (name, payload) = line
                        .split_once(':')
                        .map_or((line, None), |(name, payload)| {
                            (trim(name), Some(trim(payload)))
                        });
                    identifier(name)?;
                    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
                    let payload =
                        payload.map(|value| choice_records::normalized_payload(value, syntax));
                    let tag_base = if let Some(choice) = layout.choice {
                        if !choice.variants().contains(&(name, payload)) {
                            return Err(error::syntax);
                        }
                        choice.tag()
                    } else {
                        if payload.is_some_and(|value| {
                            value != "i64" && !(value == "i32" && syntax.telemetry_relay())
                        }) {
                            return Err(error::unsupported);
                        }
                        nominal_identifier(layout.name, profile)?
                    };
                    if tag_base.len() + 2 + name.len() > maximum_name_bytes {
                        return Err(error::limit);
                    }
                    if layout.variants().iter().any(|variant| variant.name == name) {
                        return Err(error::syntax);
                    }
                    if layout.variant_count == maximum_enum_variants
                        || self.plan.declared_variant_count == maximum_declared_enum_variants
                    {
                        return Err(error::limit);
                    }
                    layout.variants[layout.variant_count] = enum_variant {
                        name,
                        has_payload: payload.is_some(),
                        payload_kind: matches!(payload, Some("i32" | "i64"))
                            .then_some(kind::integer),
                        #[cfg(not(target_os = "none"))]
                        integer32_payload: payload == Some("i32"),
                    };
                    layout.variant_count += 1;
                    self.plan.declared_variant_count += 1;
                }
                continue;
            }
            if let Some(owner) = active_record {
                if line == "end struct" {
                    active_record = None;
                } else {
                    let (name, field_type) = line.split_once(':').ok_or(error::syntax)?;
                    let name = trim(name);
                    identifier(name)?;
                    let field_type = trim(field_type);
                    if field_type != "i64" && !profile.nested_record_forms() {
                        return Err(error::unsupported);
                    }
                    if profile.nested_record_forms()
                        && syntax.typed_record_field(field_type).is_none()
                        && !syntax.chat_event_array_field(
                            self.plan.records[owner].name,
                            name,
                            field_type,
                        )
                        && !syntax.map_field(self.plan.records[owner].name, name, field_type)
                        && !(profile.choice_record_forms()
                            && choice_records::field(field_type)?.is_some())
                    {
                        // Resolve the exact target after all declarations have
                        // been read; this permits forward and cyclic references.
                        record_nominal_identifier(field_type, profile, syntax)?;
                    }
                    let layout = &self.plan.records[owner];
                    if layout
                        .field_ids()
                        .iter()
                        .any(|id| self.plan.field_names[usize::from(*id)] == name)
                    {
                        return Err(error::syntax);
                    }
                    if layout.field_count == maximum_record_fields
                        || self.plan.declared_field_count == maximum_declared_record_fields
                    {
                        return Err(error::limit);
                    }
                    let field = match self
                        .plan
                        .record_field_names()
                        .iter()
                        .position(|field| *field == name)
                    {
                        Some(index) => index,
                        None => {
                            let index = self.plan.field_name_count;
                            self.plan.field_names[index] = name;
                            self.plan.field_name_count += 1;
                            index
                        }
                    };
                    let layout = &mut self.plan.records[owner];
                    layout.fields[layout.field_count] =
                        u8::try_from(field).map_err(|_| error::limit)?;
                    if profile.nested_record_forms() {
                        self.record_field_types[self.plan.declared_field_count] = field_type;
                    }
                    layout.field_count += 1;
                    self.plan.declared_field_count += 1;
                }
                continue;
            }
            if let Some(owner) = active {
                if line == "end function" {
                    if pending_debug.is_some() {
                        return Err(error::syntax);
                    }
                    let function = &mut self.plan.functions[owner];
                    function.end = self.plan.instruction_count;
                    if function.start == function.end {
                        return Err(error::syntax);
                    }
                    if function.local_stored[..function.local_count].contains(&false) {
                        return Err(error::syntax);
                    }
                    #[cfg(not(target_os = "none"))]
                    if syntax.typed_faults() {
                        self.faults.require_declared_slots()?;
                    }
                    active = None;
                } else {
                    let pc = self.plan.instruction_count;
                    self.parse_instruction(owner, line, line_number + 1, profile, syntax)?;
                    self.plan.source_debug_lines[pc] = pending_debug.take();
                }
                continue;
            }
            if !module {
                let name = line.strip_prefix("module ").ok_or(error::syntax)?;
                for segment in name.split('.') {
                    identifier(segment)?;
                }
                module = true;
                continue;
            }
            if let Some(name) = line
                .strip_prefix("struct ")
                .filter(|_| profile.record_forms())
            {
                if !records || declaration || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                let base = record_nominal_identifier(name, profile, syntax)?;
                if reserved_record_name(base)
                    || (profile.choice_record_forms()
                        && (choice_records::signature(name, syntax)?.is_some()
                            || choice_records::schema(name, syntax)?.is_some()))
                {
                    return Err(error::unsupported);
                }
                if self
                    .plan
                    .record_layouts()
                    .iter()
                    .any(|layout| layout.name == name)
                    || self
                        .plan
                        .enum_layouts()
                        .iter()
                        .any(|layout| layout.name == name)
                {
                    return Err(error::syntax);
                }
                if self.plan.record_count == maximum_record_layouts {
                    return Err(error::limit);
                }
                let index = self.plan.record_count;
                self.plan.records[index] = record_layout {
                    name,
                    context: pending_context.take(),
                    ..record_layout::empty()
                };
                self.plan.record_count += 1;
                active_record = Some(index);
                continue;
            }
            if let Some(header) = line
                .strip_prefix("class ")
                .filter(|_| profile.cross_book_forms())
            {
                if !records || declaration || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                if pending_context.is_some() {
                    return Err(error::intent);
                }
                // The compiler emits a plain nominal name and an abstract
                // flag. In this subset the existing layout carries identity.
                let (name, flag) = header.rsplit_once(' ').ok_or(error::unsupported)?;
                let abstract_class = match flag {
                    "0" => false,
                    "1" if profile.abstract_class_forms() => true,
                    _ => return Err(error::unsupported),
                };
                record_identifier(name)?;
                let index = self.record_index(name)?;
                self.plan.classes.register(index, abstract_class)?;
                active_class = Some(index);
                continue;
            }
            if let Some(name) = line.strip_prefix("enum ").filter(|_| profile.enum_forms()) {
                if !enum_section || declaration || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                let choice = if profile.choice_record_forms() {
                    self.declared_choice(name, syntax)?
                } else {
                    None
                };
                if choice.is_none() {
                    let base = nominal_identifier(name, profile)?;
                    let terminal = base.rsplit("::").next().ok_or(error::syntax)?;
                    if reserved_record_name(base)
                        || terminal.eq_ignore_ascii_case("option")
                        || terminal.eq_ignore_ascii_case("result")
                    {
                        return Err(error::unsupported);
                    }
                }
                if self
                    .plan
                    .enum_layouts()
                    .iter()
                    .any(|layout| layout.name == name)
                    || self
                        .plan
                        .record_layouts()
                        .iter()
                        .any(|layout| layout.name == name)
                {
                    return Err(error::syntax);
                }
                if self.plan.enumeration_count == maximum_enum_layouts {
                    return Err(error::limit);
                }
                let index = self.plan.enumeration_count;
                self.plan.enumerations[index] = enum_layout {
                    name,
                    choice,
                    context: pending_context.take(),
                    ..enum_layout::empty()
                };
                self.plan.enumeration_count += 1;
                active_enum = Some(index);
                continue;
            }
            if let Some(header) = line.strip_prefix("function ") {
                if !declaration {
                    return Err(error::syntax);
                }
                let index = self.plan.function_count;
                if index == syntax.function_limit() {
                    return Err(error::limit);
                }
                if index == 0 && profile.nested_record_forms() {
                    self.resolve_choice_variants(syntax)?;
                    self.resolve_record_fields(profile, syntax)?;
                }
                let mut function = parse_function(
                    header,
                    profile,
                    syntax,
                    self.plan.record_layouts(),
                    self.plan.enum_layouts(),
                )?;
                if self
                    .plan
                    .functions()
                    .iter()
                    .any(|item| item.name == function.name)
                {
                    return Err(error::syntax);
                }
                if function.name == "main" {
                    if (purpose.requires_intent() && pending_context.is_none())
                        || self.plan.main != usize::MAX
                        || function.parameter_count != 0
                        || function.return_kind != Some(kind::integer)
                    {
                        return Err(error::intent);
                    }
                    self.plan.main = index;
                    if let Some(context) = pending_context {
                        self.plan.intent = context;
                    }
                } else if pending_context.is_some() {
                    return Err(error::intent);
                }
                function.start = self.plan.instruction_count;
                self.plan.functions[index] = function;
                self.plan.function_count += 1;
                #[cfg(not(target_os = "none"))]
                if syntax.typed_faults() {
                    self.faults.reset_slots();
                }
                active = Some(index);
                declaration = false;
                pending_context = None;
                continue;
            }
            if declaration {
                return Err(error::syntax);
            }
            if let Some(number) = line.strip_prefix("# declaration_line ") {
                debug_line(number, true)?;
                declaration = true;
                continue;
            }
            if line.starts_with('@') {
                if pending_context.is_some()
                    || (!self.plan.intent.is_empty() && !profile.record_forms())
                {
                    return Err(error::intent);
                }
                #[cfg(not(target_os = "none"))]
                if syntax.parallel_time()
                    && let Some(wrapper) = parallel_time_flow::time_wrapper::from_annotation(line)
                {
                    pending_time_wrapper = Some(parallel_time_flow::pending_wrapper::new(wrapper));
                    continue;
                }
                let intent = line
                    .strip_prefix("@ai_context(\"")
                    .and_then(|s| s.strip_suffix("\")"))
                    .ok_or(error::unsupported)?;
                if intent.is_empty()
                    || intent
                        .chars()
                        .any(|ch| ch.is_control() || ch == '"' || ch == '\\')
                {
                    return Err(error::intent);
                }
                if intent.len() > maximum_intent_bytes {
                    return Err(error::limit);
                }
                if !profile.record_forms() {
                    self.plan.intent = intent;
                }
                pending_context = Some(intent);
                continue;
            }
            if pending_context.is_some() {
                return Err(error::intent);
            }
            if line == "# Struct definitions" && profile.record_forms() {
                if records || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                records = true;
                continue;
            }
            if line == "# Enum definitions" && profile.enum_forms() {
                if enum_section || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                enum_section = true;
                continue;
            }
            if line == "# String constants" {
                if constants || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                constants = true;
                continue;
            }
            if let Some(value) = line.strip_prefix("const ") {
                if !constants || self.plan.function_count != 0 {
                    return Err(error::syntax);
                }
                let (name, value) = value.split_once(" = ").ok_or(error::syntax)?;
                identifier(name)?;
                if self.plan.constants().iter().any(|item| item.name == name) {
                    return Err(error::syntax);
                }
                let escaped = string_constant(value)?;
                if self.plan.constant_count == syntax.constant_limit() {
                    return Err(error::limit);
                }
                self.plan.constants[self.plan.constant_count] = constant {
                    name,
                    escaped,
                    line: line_number + 1,
                };
                self.plan.constant_count += 1;
                continue;
            }
            return Err(error::unsupported);
        }
        #[cfg(not(target_os = "none"))]
        if pending_time_wrapper.is_some() {
            return Err(error::unsupported);
        }
        if !module
            || active.is_some()
            || active_record.is_some()
            || active_class.is_some()
            || active_enum.is_some()
            || pending_debug.is_some()
            || declaration
            || pending_context.is_some()
        {
            return Err(error::syntax);
        }
        if self.plan.main == usize::MAX
            || (purpose.requires_intent() && self.plan.intent.is_empty())
        {
            return Err(error::intent);
        }
        #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
        if syntax.appearance_preference() {
            self.preference_default_constant(operation::initialize_appearance_default)?;
        }
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        if syntax.desktop_preference() {
            self.preference_default_constant(operation::initialize_desktop_default)?;
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        if syntax.sidebar_preference() {
            if self.plan.intent != preference_response::sidebar::intent {
                return Err(error::intent);
            }
            self.preference_default_constant(operation::initialize_sidebar_default)?;
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        if syntax.conversation_preference()
            && self.plan.intent != preference_response::conversation::intent
        {
            return Err(error::intent);
        }
        if profile.class_dispatch_forms() {
            #[cfg(not(target_os = "none"))]
            if syntax.context_interop()
                && methods
                    .iter()
                    .filter_map(class_dispatch::method_declaration::implementation)
                    .any(|name| self.context_declarations.contains(name))
            {
                return Err(error::unsupported);
            }
            let records = &self.plan.records[..self.plan.record_count];
            self.plan.classes.validate_inheritance(
                profile,
                syntax,
                records,
                &self.record_field_types,
            )?;
            self.plan.classes.bind(
                profile,
                records,
                &self.plan.enumerations[..self.plan.enumeration_count],
                &self.plan.functions[..self.plan.function_count],
                &methods,
            )?;
        } else {
            // Profile 16 validates the empty markers without exposing them
            // as dispatch metadata.
            self.plan.classes.reset();
        }
        self.resolve(profile, syntax)?;
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        if syntax.sidebar_preference() {
            self.validate_sidebar_project_layout()?;
        }
        #[cfg(all(target_os = "none", feature = "native_desktop_preferences"))]
        self.scratch.begin_checking();
        self.validate_flow(profile, syntax)
    }

    fn local(
        &mut self,
        owner: usize,
        name: &'a str,
        stored: bool,
        profile: parse_profile,
    ) -> Result<usize, error> {
        local_identifier(name, profile)?;
        if builtin(name).is_some() && !profile.callable_forms() {
            return Err(error::unsupported);
        }
        let function = &mut self.plan.functions[owner];
        let index = if let Some(index) = function.local_names[..function.local_count]
            .iter()
            .position(|item| *item == name)
        {
            index
        } else {
            if function.local_count == maximum_locals {
                return Err(error::limit);
            }
            let index = function.local_count;
            function.local_names[index] = name;
            function.local_count += 1;
            index
        };
        function.local_stored[index] |= stored;
        Ok(index)
    }

    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    fn preference_default_constant(&self, initialize: operation) -> Result<usize, error> {
        let initializer = self
            .plan
            .functions()
            .iter()
            .find(|function| function.name == "__globals_init__")
            .ok_or(error::unsupported)?;
        let Some([constant, store, terminal]) = self
            .plan
            .instructions
            .get(initializer.start..initializer.end)
        else {
            return Err(error::unsupported);
        };
        if initializer.return_kind.is_some()
            || initializer.parameter_count != 0
            || store.operation != initialize
            || terminal.operation != operation::ret
        {
            return Err(error::unsupported);
        }
        match constant.operation {
            operation::text(index) => Ok(index),
            _ => Err(error::unsupported),
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    fn validate_sidebar_project_layout(&self) -> Result<(), error> {
        let Some(index) = self
            .plan
            .record_layouts()
            .iter()
            .position(|record| record.name == preference_response::sidebar::project_entry)
        else {
            return Ok(());
        };
        if self.plan.classes.is_class(index as u8) {
            return Err(error::unsupported);
        }
        let project = &self.plan.records[index];
        let [id, parent, node] = *project.field_ids() else {
            return Err(error::syntax);
        };
        let names = &self.plan.field_names;
        if [id, parent, node].map(|index| names[usize::from(index)])
            != ["identifier", "parent_id", "node"]
            || project.field_kinds()
                != [
                    kind::text,
                    kind::text,
                    kind::record(self.record_index(choice_records::nildata_value)?),
                ]
        {
            return Err(error::syntax);
        }
        Ok(())
    }

    fn parse_instruction(
        &mut self,
        owner: usize,
        line: &'a str,
        physical_line: usize,
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<(), error> {
        let pc = self.plan.instruction_count;
        if pc == maximum_instructions {
            return Err(error::limit);
        }
        let (fields, count, source_line) = instruction_fields(line, profile, syntax)?;
        let fields = &fields[..count];
        self.references_mut()?[pc] = ("", 0);
        let bundled_byte_operation = {
            #[cfg(not(target_os = "none"))]
            {
                matches!(syntax, edition_syntax::text_bundled_byte_access)
                    && self
                        .contracts_catalogue
                        .byte_operation_line(physical_line - 1)
            }
            #[cfg(target_os = "none")]
            false
        };
        let entropy_wrapper_operation = {
            #[cfg(not(target_os = "none"))]
            {
                syntax.bundled_entropy()
                    && self
                        .contracts_catalogue
                        .entropy_operation_line(physical_line - 1)
            }
            #[cfg(target_os = "none")]
            false
        };
        #[cfg(not(target_os = "none"))]
        let file_time_operation = syntax.bundled_file_time()
            && self
                .contracts_catalogue
                .file_time_operation_line(physical_line - 1);
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let preference_wrapper = |slot| syntax.preference_wrapper_at(slot, physical_line - 1);
        let operation = match fields {
            ["PUSH_CONST", value] if profile.typed_scalar_forms() => typed_scalars::literal(value)?,
            ["PUSH_CONST", value] => operation::integer(integer_literal(value, profile)?),
            ["PUSH_CONST_STR", name] => {
                identifier(name)?;
                operation::text(
                    self.plan
                        .constants()
                        .iter()
                        .position(|item| item.name == *name)
                        .ok_or(error::syntax)?,
                )
            }
            ["LOAD_LOCAL", name] => operation::load(self.local(owner, name, false, profile)?),
            ["STORE_LOCAL", name] => operation::store(self.local(owner, name, true, profile)?),
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            [
                "STORE_GLOBAL",
                "antimatter::preferences::default_appearance",
                "text",
            ] if syntax.appearance_preference()
                && self.plan.functions[owner].name == "__globals_init__" =>
            {
                operation::initialize_appearance_default
            }
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            [
                "LOAD_GLOBAL",
                "antimatter::preferences::default_appearance",
                "text",
            ] if syntax.appearance_preference() => operation::load_appearance_default(
                self.preference_default_constant(operation::initialize_appearance_default)?,
            ),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            [
                "STORE_GLOBAL",
                "antimatter::desktop_preferences::defaults",
                "text",
            ] if syntax.desktop_preference()
                && self.plan.functions[owner].name == "__globals_init__" =>
            {
                operation::initialize_desktop_default
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            [
                "LOAD_GLOBAL",
                "antimatter::desktop_preferences::defaults",
                "text",
            ] if syntax.desktop_preference() => operation::load_desktop_default(
                self.preference_default_constant(operation::initialize_desktop_default)?,
            ),
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            [
                "STORE_GLOBAL",
                preference_response::sidebar::default_key,
                "text",
            ] if syntax.sidebar_preference()
                && self.plan.functions[owner].name == "__globals_init__" =>
            {
                operation::initialize_sidebar_default
            }
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            [
                "LOAD_GLOBAL",
                preference_response::sidebar::default_key,
                "text",
            ] if syntax.sidebar_preference() => operation::load_sidebar_default(
                self.preference_default_constant(operation::initialize_sidebar_default)?,
            ),
            [
                opcode @ ("LOAD_GLOBAL" | "STORE_GLOBAL"),
                name,
                declared_width,
            ] if profile.global_forms() => {
                let narrow = match *declared_width {
                    "i64" => false,
                    #[cfg(not(target_os = "none"))]
                    "i32" if syntax.telemetry_relay() => true,
                    _ => return Err(error::unsupported),
                };
                #[cfg(target_os = "none")]
                let _ = narrow;
                // Explicit module slots never share lookup rules with locals,
                // functions, record types, constants or console builtin names.
                record_identifier(name)?;
                let index = match self
                    .plan
                    .global_names()
                    .iter()
                    .position(|global| *global == *name)
                {
                    Some(index) => {
                        #[cfg(not(target_os = "none"))]
                        if self.plan.global_integer32[index] != narrow {
                            return Err(error::syntax);
                        }
                        index
                    }
                    None => {
                        let index = self.plan.global_count;
                        if index == maximum_global_slots {
                            return Err(error::limit);
                        }
                        self.plan.global_names[index] = name;
                        #[cfg(not(target_os = "none"))]
                        {
                            self.plan.global_integer32[index] = narrow;
                        }
                        self.plan.global_count += 1;
                        index
                    }
                };
                if *opcode == "LOAD_GLOBAL" {
                    operation::global_load(index)
                } else {
                    operation::global_store(index)
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            ["TO_STRING", "i64"] if syntax.conversation_save() => operation::integer_text,
            ["CAST", "text"] if profile.global_forms() => operation::integer_text,
            ["CAST", value] if profile.typed_scalar_forms() => {
                operation::scalar_cast(match *value {
                    "bool" => scalar_cast::boolean,
                    "u8" => scalar_cast::byte,
                    "i32" => scalar_cast::integer32,
                    "i64" => scalar_cast::integer64,
                    "f64" => scalar_cast::float_identity,
                    _ => return Err(error::unsupported),
                })
            }
            ["CAST", value] => operation::cast(width(value)?),
            ["NEG", value] => operation::negate(width(value)?),
            [opcode, value] if binary(opcode).is_some() => operation::binary {
                opcode: binary(opcode).unwrap(),
                width: width(value)?,
            },
            // The reference's untyped ADD is also overloaded for arrays and
            // floats. Reachable CFG validation proves both operands integer;
            // array and floating addition remain unsupported. Dead code keeps
            // its syntax/reference checks without invented operand states.
            ["ADD"] if profile.scalar_forms() => operation::binary {
                opcode: "ADD",
                width: "i64",
            },
            ["STR_CONCAT"] if profile.text_forms() => operation::concat,
            ["STRLEN"]
                if syntax.desktop_preference()
                    || syntax.sidebar_preference()
                    || syntax.conversation_save()
                    || syntax.text_byte_ops()
                    || bundled_byte_operation
                    || entropy_wrapper_operation =>
            {
                operation::text_byte_length
            }
            ["INTEROP_CALL", "intrinsic", "text.byte_at", "2", "i64"]
                if syntax.text_byte_ops()
                    || bundled_byte_operation
                    || entropy_wrapper_operation =>
            {
                operation::text_byte_at
            }
            ["INTEROP_CALL", "intrinsic", "text.from_byte", "1", "i64"]
                if syntax.text_from_byte() || bundled_byte_operation =>
            {
                operation::text_from_byte
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            ["INTEROP_CALL", "intrinsic", "text.byte_at", "2", "i64"]
                if preference_wrapper(preference_response::desktop::byte_at_slot) =>
            {
                operation::text_byte_at
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            ["INTEROP_CALL", "intrinsic", "text.from_byte", "1", "i64"]
                if preference_wrapper(preference_response::desktop::from_byte_slot) =>
            {
                operation::text_from_byte
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            [
                "INTEROP_CALL",
                "runtime",
                "_char_code",
                "1",
                "i64",
                "String",
            ] if preference_wrapper(preference_response::desktop::char_code_slot) => {
                operation::desktop_char_code
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            [
                "INTEROP_CALL",
                "runtime",
                "_char_from_code",
                "1",
                "text",
                "i32",
            ] if preference_wrapper(preference_response::desktop::char_from_code_slot) => {
                operation::desktop_char_from_code
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            ["INTEROP_CALL", "runtime", "_char_code", "1", "i64"]
                if syntax.desktop_preference()
                    && self.plan.functions[owner].name
                        == preference_response::desktop::byte_upper =>
            {
                operation::desktop_char_code
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            ["INTEROP_CALL", "runtime", "_char_from_code", "1", "text"]
                if syntax.desktop_preference()
                    && self.plan.functions[owner].name
                        == preference_response::desktop::byte_upper =>
            {
                operation::desktop_char_from_code
            }
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "convert.i32_to_char",
                "1",
                "i64",
            ] if bundled_byte_operation => operation::convert_i32_to_char,
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                name @ ("random.bytes" | "random.hex" | "random.below"),
                "1",
                result,
            ] if entropy_wrapper_operation => {
                let (form, expected) = match *name {
                    "random.bytes" => (entropy_form::bytes, bundled_entropy::text_result),
                    "random.hex" => (entropy_form::hex, bundled_entropy::text_result),
                    _ => (entropy_form::below, choice_records::i64_result_schema),
                };
                if *result != expected {
                    return Err(error::unsupported);
                }
                operation::entropy {
                    form,
                    layout: self.enum_reference(result, profile, syntax)?,
                }
            }
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                name @ ("file.modified_at" | "file.size" | "file.write_text" | "file.delete"),
                arity,
                result,
            ] if file_time_operation => {
                let (form, expected_arity, expected_result) = match *name {
                    "file.modified_at" => (
                        file_time_form::modified_at,
                        "1",
                        choice_records::i64_result_schema,
                    ),
                    "file.size" => (file_time_form::size, "1", choice_records::i64_result_schema),
                    "file.write_text" => (
                        file_time_form::write_text,
                        "2",
                        choice_records::bool_result_schema,
                    ),
                    _ => (
                        file_time_form::delete,
                        "1",
                        choice_records::bool_result_schema,
                    ),
                };
                if (*arity, *result) != (expected_arity, expected_result) {
                    return Err(error::unsupported);
                }
                operation::file_time {
                    form,
                    layout: self.enum_reference(result, profile, syntax)?,
                }
            }
            [
                "INTEROP_CALL",
                "intrinsic",
                "nildata.request",
                "4",
                "array<text>",
            ] if syntax.nildata_request() => operation::nildata_request {
                boolean: false,
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                desktop: false,
                #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                completion: false,
            },
            #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "nildata.request",
                "4",
                "array<text>",
            ] if syntax
                .setup_metadata()
                .is_some_and(|metadata| metadata.nildata_at(physical_line - 1)) =>
            {
                operation::nildata_request {
                    boolean: !syntax.sidebar_preference() && !syntax.conversation_preference(),
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    desktop: syntax.desktop_preference(),
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                    completion: syntax.setup_completion(),
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.setup_state.read",
                "0",
                result @ "nil::std::core::Option<text>",
            ] if matches!(syntax, edition_syntax::text_setup_response(metadata)
                    if metadata.state_at(physical_line - 1)) =>
            {
                operation::setup_state_read {
                    layout: self.enum_reference(result, profile, syntax)?,
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.appearance_state.read",
                "0",
                result @ "nil::std::core::Option<text>",
            ] if matches!(
                syntax,
                edition_syntax::text_preference_response(metadata, preference_kind::appearance)
                    if metadata.state_at(physical_line - 1)
            ) =>
            {
                operation::preference_read {
                    layout: self.enum_reference(result, profile, syntax)?,
                    preference: preference_kind::appearance,
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.desktop_state.read",
                "0",
                result @ "nil::std::core::Option<text>",
            ] if matches!(
                syntax,
                edition_syntax::text_preference_response(metadata, preference_kind::desktop)
                    if metadata.state_at(physical_line - 1)
            ) =>
            {
                operation::preference_read {
                    layout: self.enum_reference(result, profile, syntax)?,
                    preference: preference_kind::desktop,
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.sidebar_state.read",
                "0",
                result @ "nil::std::core::Option<text>",
            ] if matches!(
                syntax,
                edition_syntax::text_preference_response(metadata, preference_kind::sidebar)
                    if metadata.state_at(physical_line - 1)
            ) =>
            {
                operation::preference_read {
                    layout: self.enum_reference(result, profile, syntax)?,
                    preference: preference_kind::sidebar,
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.conversation_state.read",
                "0",
                result @ "nil::std::core::Option<text>",
            ] if matches!(
                syntax,
                edition_syntax::text_preference_response(metadata, preference_kind::conversation)
                    if metadata.state_at(physical_line - 1)
            ) =>
            {
                operation::preference_read {
                    layout: self.enum_reference(result, profile, syntax)?,
                    preference: preference_kind::conversation,
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.setup_state.write",
                "1",
                result @ choice_records::bool_result_schema,
            ] if syntax
                .setup_metadata()
                .is_some_and(|metadata| metadata.write_at(physical_line - 1)) =>
            {
                operation::setup_state_write {
                    layout: self.enum_reference(result, profile, syntax)?,
                }
            }
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "std_time",
                "monotonic_milliseconds",
                "0",
                "i64",
            ] if syntax.monotonic_clock() => operation::monotonic_clock_read,
            [
                "INTEROP_CALL",
                "intrinsic",
                "convert.try_to_i64",
                "1",
                choice_records::i64_result_schema,
            ] if syntax.chat_json_decoder() || {
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                let verified = preference_wrapper(preference_response::desktop::convert_slot);
                #[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
                let verified = false;
                verified
            } =>
            {
                operation::convert_try_to_i64 {
                    layout: self.enum_reference(
                        choice_records::i64_result_schema,
                        profile,
                        syntax,
                    )?,
                }
            }
            #[cfg(not(target_os = "none"))]
            ["NEW_ARRAY_LITERAL", count, "i32"] if syntax.bundled_stdlib_map() => {
                let count = unsigned(count)?;
                if count > maximum_array_literal_values {
                    return Err(error::limit);
                }
                if count != 1
                    || pc == self.plan.functions[owner].start
                    || self.plan.instructions[pc - 1].operation != operation::integer(0)
                {
                    return Err(error::unsupported);
                }
                operation::array_new_i32(count)
            }
            ["NEW_ARRAY_LITERAL", count, element] if profile.array_forms() => {
                let count = unsigned(count)?;
                if count > maximum_array_literal_values {
                    return Err(error::limit);
                }
                let element = match *element {
                    "i64" => kind::integer,
                    "text" => kind::text,
                    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                    preference_response::conversation_save::entry
                        if syntax.conversation_save() && count == 0 =>
                    {
                        kind::record(
                            self.record_index(preference_response::conversation_save::entry)?,
                        )
                    }
                    choice_records::sse_event if syntax.sse_feed() => {
                        kind::record(self.record_index(choice_records::sse_event)?)
                    }
                    chat_event if syntax.chat_event_arrays() => {
                        kind::record(self.record_index(chat_event)?)
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                    preference_response::sidebar::project_entry
                        if syntax.sidebar_preference() && count == 0 =>
                    {
                        kind::record(
                            self.record_index(preference_response::sidebar::project_entry)?,
                        )
                    }
                    #[cfg(not(target_os = "none"))]
                    name if syntax.bundled_stdlib_map() => {
                        let layout = self.record_index(name)?;
                        if !self.map_entry_layout(layout) {
                            return Err(error::unsupported);
                        }
                        kind::record(layout)
                    }
                    _ => return Err(error::unsupported),
                };
                operation::array_literal { count, element }
            }
            ["LEN"] if profile.array_forms() => operation::array_len,
            #[cfg(not(target_os = "none"))]
            ["PARALLEL_MAP", worker, "i64", "i64"] if syntax.parallel_time() => {
                identifier(worker)?;
                self.references_mut()?[pc] = (worker, 0);
                operation::parallel_map(0)
            }
            #[cfg(not(target_os = "none"))]
            ["PARALLEL_MAP", _, _, _] if syntax.parallel_time() => return Err(error::unsupported),
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            ["TIME_NOW"] if syntax.setup_completion() => operation::setup_clock_read,
            #[cfg(not(target_os = "none"))]
            ["TIME_NOW"] if syntax.parallel_time() => operation::wall_clock_read,
            #[cfg(not(target_os = "none"))]
            ["TIME_SLEEP"] if syntax.parallel_time() => operation::sleep,
            #[cfg(not(target_os = "none"))]
            ["PARALLEL_MAP" | "TIME_NOW" | "TIME_SLEEP", ..] if syntax.parallel_time() => {
                return Err(error::syntax);
            }
            ["GET_INDEX"] if profile.array_forms() => operation::array_get,
            ["SET_INDEX"] if profile.indexed_storage_forms() => operation::array_set,
            ["ALLOC", "i64"] if profile.indexed_storage_forms() => operation::buffer_alloc,
            #[cfg(not(target_os = "none"))]
            ["ALLOC", "u8"] if syntax.owned_memory() => operation::byte_buffer_alloc,
            ["FREE"] if profile.indexed_storage_forms() => operation::buffer_free,
            #[cfg(not(target_os = "none"))]
            ["OWN_ENTER"] if syntax.owned_memory() => operation::own_enter(pc as u16),
            #[cfg(not(target_os = "none"))]
            ["OWN_LEAVE"] if syntax.owned_memory() => operation::own_leave,
            #[cfg(not(target_os = "none"))]
            ["OWN_ALLOC", "i64"] if syntax.owned_memory() => operation::own_alloc,
            #[cfg(not(target_os = "none"))]
            ["OWN_ALLOC", "u8"] if syntax.fault_ownership() => operation::own_alloc_byte,
            #[cfg(not(target_os = "none"))]
            ["OWN_ALLOC", _] if syntax.owned_memory() => return Err(error::unsupported),
            #[cfg(not(target_os = "none"))]
            ["OWN_BIND", name] if syntax.owned_memory() => {
                operation::own_bind(self.local(owner, name, false, profile)?)
            }
            #[cfg(not(target_os = "none"))]
            ["OWN_MOVE", name] if syntax.owned_memory() => {
                operation::own_move(self.local(owner, name, false, profile)?)
            }
            #[cfg(not(target_os = "none"))]
            ["PTR_ADD"] if syntax.owned_memory() => operation::pointer_add,
            #[cfg(not(target_os = "none"))]
            ["READ_PTR"] if syntax.owned_memory() => operation::pointer_read,
            #[cfg(not(target_os = "none"))]
            ["WRITE_PTR"] if syntax.owned_memory() => operation::pointer_write,
            #[cfg(not(target_os = "none"))]
            ["REF_LOCAL", name] if syntax.owned_memory() => {
                operation::reference_local(self.local(owner, name, false, profile)?)
            }
            #[cfg(not(target_os = "none"))]
            [opcode, ..]
                if syntax.owned_memory()
                    && matches!(
                        *opcode,
                        "OWN_ENTER"
                            | "OWN_LEAVE"
                            | "OWN_ALLOC"
                            | "OWN_BIND"
                            | "OWN_MOVE"
                            | "PTR_ADD"
                            | "READ_PTR"
                            | "WRITE_PTR"
                            | "REF_LOCAL"
                    ) =>
            {
                return Err(error::syntax);
            }
            ["PUSH_FN_PTR", name] if profile.callable_forms() => {
                identifier(name)?;
                self.references_mut()?[pc] = (name, 0);
                operation::function(0)
            }
            ["NEW_VARIANT", tag, count, name, payload] if profile.enum_forms() => {
                let narrow = *payload == "i32";
                let (layout, payload) =
                    self.enum_operation_layout(name, payload, profile, syntax)?;
                enum_arity(count, payload.is_some())?;
                let variant =
                    self.enum_variant_reference(tag, layout, (payload, narrow), profile, syntax)?;
                operation::enum_new { layout, variant }
            }
            ["IS_VARIANT", tag, name, payload] if profile.enum_forms() => {
                let narrow = *payload == "i32";
                let (layout, payload) =
                    self.enum_operation_layout(name, payload, profile, syntax)?;
                let variant =
                    self.enum_variant_reference(tag, layout, (payload, narrow), profile, syntax)?;
                operation::enum_is { layout, variant }
            }
            ["UNWRAP_VARIANT", count, name, payload] if profile.enum_forms() => {
                let narrow = *payload == "i32";
                let (layout, payload) =
                    self.enum_operation_layout(name, payload, profile, syntax)?;
                enum_arity(count, payload.is_some())?;
                let declared = &self.plan.enumerations[usize::from(layout)];
                if !declared
                    .variants()
                    .iter()
                    .any(|variant| variant.matches_payload(payload, narrow))
                {
                    return Err(error::unsupported);
                }
                match (declared.choice.is_some(), payload) {
                    (true, _) => operation::enum_unwrap_typed { layout, payload },
                    #[cfg(not(target_os = "none"))]
                    (false, Some(_)) if syntax.telemetry_relay() => {
                        operation::enum_unwrap_integer_payload { layout, narrow }
                    }
                    (false, _) => operation::enum_unwrap {
                        layout,
                        payload: payload.is_some(),
                    },
                }
            }
            ["NEW_STRUCT", name] if profile.record_forms() => {
                record_nominal_identifier(name, profile, syntax)?;
                let index = self.record_index(name)?;
                if self.plan.classes.is_abstract(index) {
                    return Err(error::unsupported);
                }
                operation::record_new(index)
            }
            ["CLASS_UPCAST", name] if profile.class_dispatch_forms() => {
                operation::class_upcast(self.class_reference(name)?)
            }
            ["CALL_METHOD", layout, method, arguments] if profile.class_dispatch_forms() => {
                let static_layout = self.class_reference(layout)?;
                identifier(method)?;
                let slot = self
                    .plan
                    .classes
                    .slot(static_layout, method)
                    .ok_or(error::unsupported)?;
                operation::method_call {
                    static_layout,
                    slot,
                    arguments: unsigned(arguments)?,
                }
            }
            [opcode @ ("GET_FIELD" | "SET_FIELD"), name] if profile.record_forms() => {
                identifier(name)?;
                let index = self
                    .plan
                    .record_field_names()
                    .iter()
                    .position(|field| *field == *name)
                    .ok_or(error::unsupported)?;
                let field = u8::try_from(index).map_err(|_| error::limit)?;
                if *opcode == "GET_FIELD" {
                    operation::record_get(field)
                } else {
                    operation::record_set(field)
                }
            }
            [opcode] if comparison(opcode).is_some() => {
                operation::compare(comparison(opcode).unwrap())
            }
            ["NOT"] => operation::not,
            ["POP"] => operation::pop,
            ["NOP"] => operation::nop,
            ["RET"] => operation::ret,
            ["RET", generated_fallthrough_marker] => {
                if self.plan.functions[owner].return_kind.is_none() {
                    return Err(error::syntax);
                }
                operation::generated_fallthrough
            }
            #[cfg(not(target_os = "none"))]
            ["FAULT_ENTER", region, landing] if syntax.typed_faults() => {
                identifier(region)?;
                identifier(landing)?;
                self.faults.region(pc, region);
                self.references_mut()?[pc] = (landing, 0);
                operation::fault_enter {
                    region: pc as u16,
                    landing: 0,
                }
            }
            #[cfg(not(target_os = "none"))]
            ["FAULT_LEAVE", region] if syntax.typed_faults() => {
                identifier(region)?;
                self.faults.region(pc, region);
                operation::fault_leave(0)
            }
            #[cfg(not(target_os = "none"))]
            ["FAULT_RAISE", payload] if syntax.typed_faults() => {
                operation::fault_raise(self.fault_layout(payload)?)
            }
            #[cfg(not(target_os = "none"))]
            [
                opcode @ ("FAULT_SAVE" | "FAULT_DROP" | "FAULT_RESUME" | "FAULT_RETHROW"),
                slot,
            ] if syntax.typed_faults() => {
                let slot = self.faults.slot(slot, profile, *opcode == "FAULT_SAVE")?;
                match *opcode {
                    "FAULT_SAVE" => operation::fault_save(slot),
                    "FAULT_DROP" => operation::fault_drop(slot),
                    "FAULT_RESUME" => operation::fault_resume(slot),
                    _ => operation::fault_rethrow(slot),
                }
            }
            #[cfg(not(target_os = "none"))]
            [opcode @ ("FAULT_MATCH" | "FAULT_BIND"), slot, payload] if syntax.typed_faults() => {
                let slot = self.faults.slot(slot, profile, false)?;
                let layout = self.fault_layout(payload)?;
                if *opcode == "FAULT_MATCH" {
                    operation::fault_match { slot, layout }
                } else {
                    operation::fault_bind { slot, layout }
                }
            }
            #[cfg(not(target_os = "none"))]
            [opcode, ..] if syntax.typed_faults() && opcode.starts_with("FAULT_") => {
                return Err(error::syntax);
            }
            ["LABEL", name] => {
                label_identifier(name, self.plan.functions[owner].name, syntax)?;
                if self.labels()?.iter().any(|item| item.name == *name) {
                    return Err(error::syntax);
                }
                if self.label_count == syntax.label_limit() {
                    return Err(error::limit);
                }
                self.push_label(label {
                    name,
                    target: pc,
                    owner,
                })?;
                operation::label
            }
            ["JMP", name] | ["JMP_IF", name] | ["JMP_IF_NOT", name] => {
                label_identifier(name, self.plan.functions[owner].name, syntax)?;
                self.references_mut()?[pc] = (name, 0);
                if fields[0] == "JMP" {
                    operation::jump(0)
                } else {
                    operation::branch {
                        target: 0,
                        nonzero: fields[0] == "JMP_IF",
                    }
                }
            }
            ["CALL", name, count] if profile.callable_forms() => {
                local_identifier(name, profile)?;
                let count = unsigned(count)?;
                if count > maximum_parameters {
                    return Err(error::limit);
                }
                self.references_mut()?[pc] = (name, count);
                // Resolve after the complete function's locals are known.
                operation::call(0)
            }
            ["CALL", name, count] => {
                identifier(name)?;
                let count = unsigned(count)?;
                if let Some(newline) = builtin(name) {
                    if count != 1 {
                        return Err(error::unsupported);
                    }
                    operation::console { newline }
                } else {
                    if count > maximum_parameters {
                        return Err(error::limit);
                    }
                    self.references_mut()?[pc] = (name, count);
                    operation::call(0)
                }
            }
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            ["INTEROP_CALL", "intrinsic", "console.read_line", "0", "i64"] if matches!(syntax,edition_syntax::text_conversation_save(metadata) if metadata.state_at(physical_line - 1)) => {
                operation::conversation_input
            }
            ["CONSOLE_WRITE"] => operation::console { newline: false },
            ["CONSOLE_WRITELN"] => operation::console { newline: true },
            ["INTEROP_CALL", "intrinsic", "console.write", "1", "void"] => {
                #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
                if syntax
                    .setup_metadata()
                    .is_some_and(|metadata| !metadata.console_at(physical_line - 1))
                {
                    return Err(error::unsupported);
                }
                operation::console { newline: false }
            }
            ["INTEROP_CALL", "intrinsic", "console.writeln", "1", "void"] => {
                operation::console { newline: true }
            }
            _ => return Err(error::unsupported),
        };
        match operation {
            operation::console { .. } => self.plan.authority |= authority::console_write,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
            operation::setup_state_read { .. } => {
                self.plan.authority |= authority::setup_state_read;
            }
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            operation::preference_read { preference, .. } => {
                self.plan.authority |= preference.required_service();
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            operation::setup_state_write { .. } => {
                self.plan.authority |= authority::setup_state_write;
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            operation::setup_clock_read => {
                self.plan.authority |= authority::wall_clock_read;
            }
            #[cfg(not(target_os = "none"))]
            operation::monotonic_clock_read => {
                self.plan.authority |= authority::monotonic_clock_read;
            }
            #[cfg(not(target_os = "none"))]
            operation::wall_clock_read => self.plan.authority |= authority::wall_clock_read,
            #[cfg(not(target_os = "none"))]
            operation::sleep => self.plan.authority |= authority::sleep,
            #[cfg(not(target_os = "none"))]
            operation::entropy { .. } => self.plan.authority |= authority::entropy_read,
            #[cfg(not(target_os = "none"))]
            operation::file_time { .. } => self.plan.authority |= authority::file_time,
            _ => {}
        }
        self.plan.instructions[pc] = instruction {
            operation,
            line: match (syntax, source_line) {
                (edition_syntax::text, _) => physical_line,
                #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
                (edition_syntax::text_setup_response(_), line) => line,
                #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                (edition_syntax::text_preference_response(_, _), line) => line,
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                (edition_syntax::text_conversation_save(_), line) => line,
                #[cfg(not(target_os = "none"))]
                (
                    edition_syntax::binary
                    | edition_syntax::binary_text_bytes
                    | edition_syntax::binary_immutable_arrays
                    | edition_syntax::binary_text_array_append
                    | edition_syntax::binary_typed_record_fields
                    | edition_syntax::binary_byte_substring
                    | edition_syntax::binary_text_from_byte
                    | edition_syntax::binary_sse_process_line
                    | edition_syntax::binary_sse_feed
                    | edition_syntax::binary_sse_batch_helpers
                    | edition_syntax::binary_accept_stream_conditions
                    | edition_syntax::binary_chat_event_arrays
                    | edition_syntax::binary_nildata_request
                    | edition_syntax::binary_chat_json_decoder
                    | edition_syntax::binary_genuine_json_sse
                    | edition_syntax::binary_monotonic_clock
                    | edition_syntax::binary_typed_faults
                    | edition_syntax::binary_owned_memory
                    | edition_syntax::binary_parallel_time
                    | edition_syntax::binary_fault_ownership
                    | edition_syntax::binary_context_interop
                    | edition_syntax::text_bundled_contracts
                    | edition_syntax::text_bundled_stdlib_map
                    | edition_syntax::text_bundled_byte_access
                    | edition_syntax::text_bundled_extensions
                    | edition_syntax::text_bundled_guide_constructs
                    | edition_syntax::text_telemetry_relay
                    | edition_syntax::text_bundled_entropy
                    | edition_syntax::text_bundled_file_time,
                    line,
                ) => line,
            },
        };
        self.plan.instruction_count += 1;
        Ok(())
    }

    fn record_index(&self, name: &str) -> Result<u8, error> {
        self.plan
            .record_layouts()
            .iter()
            .position(|layout| layout.name == name)
            .map(|index| index as u8)
            .ok_or(error::unsupported)
    }

    fn class_reference(&self, name: &str) -> Result<u8, error> {
        record_identifier(name)?;
        let index = self.record_index(name)?;
        if !self.plan.classes.is_class(index) {
            return Err(error::unsupported);
        }
        Ok(index)
    }

    fn declared_choice(
        &self,
        name: &'a str,
        syntax: edition_syntax,
    ) -> Result<Option<choice_records::choice<'a>>, error> {
        #[cfg(not(target_os = "none"))]
        if syntax.bundled_stdlib_map()
            && let Some(choice) = bundled_stdlib_map::alias_choice(name, self.plan.record_layouts())
        {
            return Ok(Some(choice));
        }
        choice_records::schema(name, syntax)
    }

    fn enum_reference(
        &self,
        name: &str,
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<u8, error> {
        if !(profile.choice_record_forms() && choice_records::schema(name, syntax)?.is_some()) {
            nominal_identifier(name, profile)?;
        }
        self.plan
            .enum_layouts()
            .iter()
            .position(|layout| layout.name == name)
            .map(|index| index as u8)
            .ok_or(error::unsupported)
    }

    fn enum_operation_layout(
        &self,
        name: &'a str,
        payload: &str,
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<(u8, Option<kind>), error> {
        if profile.choice_record_forms()
            && let Some(choice) = self.declared_choice(name, syntax)?
        {
            let layout = self.enum_reference(name, profile, syntax)?;
            #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
            let payload = choice_records::normalized_payload(payload, syntax);
            let (variant, _) = choice
                .variants()
                .into_iter()
                .find(|(_, kind)| kind.unwrap_or("void") == payload)
                .ok_or(error::unsupported)?;
            let kind = self.plan.enumerations[usize::from(layout)]
                .variants()
                .iter()
                .find(|declared| declared.name == variant)
                .ok_or(error::syntax)?
                .payload_kind;
            return Ok((layout, kind));
        }
        let payload = payload == "i32" && syntax.telemetry_relay() || enum_payload(payload)?;
        Ok((
            self.enum_reference(name, profile, syntax)?,
            payload.then_some(kind::integer),
        ))
    }

    fn enum_variant_reference(
        &self,
        tag: &str,
        layout: u8,
        (payload, narrow): (Option<kind>, bool),
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<u8, error> {
        if profile.nested_record_forms() && tag.len() > maximum_name_bytes {
            return Err(error::limit);
        }
        if profile.nested_record_forms() && tag.bytes().any(|byte| matches!(byte, b'<' | b'>')) {
            return Err(error::unsupported);
        }
        record_identifier(tag)?;
        let (name, variant) = tag.rsplit_once("::").ok_or(error::syntax)?;
        let expected = &self.plan.enumerations[usize::from(layout)];
        if let Some(choice) = expected.choice {
            let name_matches = name == choice.tag();
            #[cfg(not(target_os = "none"))]
            let name_matches = name_matches
                || (syntax.bundled_stdlib_map() && bundled_stdlib_map::allows_tag(expected, name));
            if !name_matches {
                return Err(error::syntax);
            }
            let index = expected
                .variants()
                .iter()
                .position(|item| item.name == variant)
                .ok_or(error::unsupported)?;
            if !expected.variants[index].matches_payload(payload, narrow) {
                return Err(error::syntax);
            }
            return Ok(index as u8);
        }
        if profile.nested_record_forms() && expected.name.contains('<') {
            // The explicit concrete metadata selects the nominal identity.
            // An erased tag is never looked up as an unrelated declaration.
            if name != nested_records::identity(expected.name)? {
                return Err(error::syntax);
            }
            let index = expected
                .variants()
                .iter()
                .position(|item| item.name == variant)
                .ok_or(error::unsupported)?;
            if !expected.variants[index].matches_payload(payload, narrow) {
                return Err(error::syntax);
            }
            return Ok(index as u8);
        }
        let declared = self.enum_reference(name, profile, syntax)?;
        let declaration = &self.plan.enumerations[usize::from(declared)];
        let index = declaration
            .variants()
            .iter()
            .position(|item| item.name == variant)
            .ok_or(error::unsupported)?;
        if declared != layout || !declaration.variants[index].matches_payload(payload, narrow) {
            return Err(error::syntax);
        }
        Ok(index as u8)
    }

    fn resolve_choice_variants(&mut self, syntax: edition_syntax) -> Result<(), error> {
        for owner in 0..self.plan.enumeration_count {
            let Some(choice) = self.plan.enumerations[owner].choice else {
                continue;
            };
            let variants = choice.variants();
            for index in 0..self.plan.enumerations[owner].variant_count {
                let name = self.plan.enumerations[owner].variants[index].name;
                let (_, payload) = variants
                    .iter()
                    .find(|(expected, _)| *expected == name)
                    .ok_or(error::syntax)?;
                self.plan.enumerations[owner].variants[index].payload_kind = choice_payload_kind(
                    *payload,
                    self.plan.record_layouts(),
                    self.plan.enum_layouts(),
                    syntax,
                )?;
            }
        }
        Ok(())
    }

    fn resolve_record_fields(
        &mut self,
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<(), error> {
        let mut declaration = 0;
        for owner in 0..self.plan.record_count {
            for field in 0..self.plan.records[owner].field_count {
                let record = &self.plan.records[owner];
                let field_name = self.plan.field_names[usize::from(record.fields[field])];
                let name = self.record_field_types[declaration];
                #[cfg(not(target_os = "none"))]
                let map_kind = if syntax.bundled_stdlib_map() {
                    self.map_field_kind(record.name, field_name, name)?
                } else {
                    None
                };
                #[cfg(target_os = "none")]
                let map_kind: Option<kind> = None;
                let value = if let Some(map_kind) = map_kind {
                    map_kind
                } else if name == "i64" {
                    kind::integer
                } else if let Some(value) = syntax.typed_record_field(name) {
                    value
                } else if syntax.chat_event_array_field(record.name, field_name, name) {
                    kind::array_record(self.record_index(chat_event)?)
                } else if name == "String" && profile.cross_book_forms() {
                    kind::text
                } else if profile.choice_record_forms()
                    && let Some(choice) = choice_records::field(name)?
                {
                    let target = self
                        .plan
                        .enum_layouts()
                        .iter()
                        .position(|layout| layout.choice == Some(choice))
                        .ok_or(error::unsupported)?;
                    kind::enumeration(target as u8)
                } else {
                    let target = self
                        .plan
                        .record_layouts()
                        .iter()
                        .position(|layout| layout.name == name)
                        .ok_or(error::unsupported)?;
                    kind::record(target as u8)
                };
                self.plan.records[owner].field_kinds[field] = value;
                declaration += 1;
            }
        }
        Ok(())
    }

    fn resolve(&mut self, profile: parse_profile, syntax: edition_syntax) -> Result<(), error> {
        #[cfg(not(target_os = "none"))]
        if syntax.bundled_contracts() {
            self.validate_contract_records()?;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.bundled_stdlib_map() {
            self.validate_map_records()?;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.telemetry_relay() {
            for layout in self.plan.record_layouts() {
                let Some((_, item)) = nested_records::telemetry_envelope(layout.name)? else {
                    continue;
                };
                let expected = kind::record(self.record_index(item)?);
                let [item_field, recorded_field] = layout.field_ids() else {
                    return Err(error::unsupported);
                };
                if self.plan.field_names[usize::from(*item_field)] != "item"
                    || layout.field_kind(*item_field) != Some(expected)
                    || self.plan.field_names[usize::from(*recorded_field)] != "recorded"
                    || layout.field_kind(*recorded_field) != Some(kind::integer)
                {
                    return Err(error::unsupported);
                }
            }
        }
        #[cfg(not(target_os = "none"))]
        if syntax.owned_memory() {
            self.validate_owned_memory(syntax.fault_ownership(), syntax.telemetry_relay())?;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.typed_faults() && !syntax.telemetry_relay() {
            self.validate_fault_buffer_separation()?;
        }
        for index in 0..self.plan.function_count {
            let key = self.plan.functions[index].signature_types;
            let arity = self.plan.functions[index].parameter_count;
            let canonical = self.plan.functions[..index]
                .iter()
                .position(|function| {
                    function.signature_types == key && function.parameter_count == arity
                })
                .unwrap_or(index);
            self.plan.functions[index].signature =
                u8::try_from(canonical).map_err(|_| error::limit)?;
        }
        for function in self.plan.functions() {
            #[cfg(not(target_os = "none"))]
            if self.inert_function_name(function.name, syntax) {
                return Err(error::unsupported);
            }
            for name in function.local_names[..function.local_count]
                .iter()
                .filter(|_| !profile.callable_forms())
                .chain(function.parameter_names[..function.parameter_count].iter())
            {
                if builtin(name).is_some()
                    || self
                        .plan
                        .functions()
                        .iter()
                        .any(|function| function.name == *name)
                {
                    return Err(error::unsupported);
                }
            }
        }
        for label in self.labels()? {
            #[cfg(not(target_os = "none"))]
            if syntax.context_interop() && self.context_declarations.contains(label.name) {
                return Err(error::unsupported);
            }
            if self
                .plan
                .functions()
                .iter()
                .any(|function| function.name == label.name)
            {
                return Err(error::syntax);
            }
        }
        #[cfg(not(target_os = "none"))]
        if syntax.context_interop()
            && self
                .plan
                .global_names()
                .iter()
                .any(|name| self.context_declarations.contains(name))
        {
            return Err(error::unsupported);
        }
        for owner in 0..self.plan.function_count {
            let start = self.plan.functions[owner].start;
            let end = self.plan.functions[owner].end;
            #[cfg(not(target_os = "none"))]
            if syntax.typed_faults() {
                self.resolve_fault_regions(owner)?;
            }
            self.block_start[start] = true;
            for pc in start..end {
                let (name, count) = self.references()?[pc];
                let old = self.plan.instructions[pc].operation;
                #[cfg(not(target_os = "none"))]
                if matches!(
                    old,
                    operation::call(_) | operation::function(_) | operation::parallel_map(_)
                ) && self.inert_function_name(name, syntax)
                {
                    return Err(error::unsupported);
                }
                let resolved = match old {
                    operation::call(_) => {
                        let local = if profile.callable_forms() {
                            self.plan.functions[owner].local_names
                                [..self.plan.functions[owner].local_count]
                                .iter()
                                .position(|local| *local == name)
                        } else {
                            None
                        };
                        let target = self
                            .plan
                            .functions()
                            .iter()
                            .position(|function| function.name == name);
                        if let Some(local) = local {
                            operation::call_local {
                                local,
                                arguments: count,
                            }
                        } else if let Some(target) = target {
                            if self.plan.functions[target].parameter_count != count {
                                return Err(error::syntax);
                            }
                            #[cfg(not(target_os = "none"))]
                            if syntax.typed_faults() && count == 1 {
                                self.normalize_bool_argument(start, pc, target);
                            }
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_setup_completion"
                            ))]
                            if syntax.setup_completion()
                                && count == 1
                                && name == "nil__std__nildata__boolean_value"
                            {
                                self.normalize_bool_argument(start, pc, target);
                            }
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_desktop_preferences"
                            ))]
                            if syntax.desktop_preference()
                                || syntax.sidebar_preference()
                                || syntax.conversation_save()
                            {
                                self.normalize_bool_argument(start, pc, target);
                            }
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_conversation_save"
                            ))]
                            if syntax.conversation_save()
                                && pc > start
                                && self.plan.instructions[pc - 1].operation
                                    == operation::compare("CMP_LT")
                                && self.plan.functions[target].parameter_kinds().last()
                                    == Some(&kind::boolean)
                            {
                                // A direct jump lands on a label. The adjacent comparison
                                // can only feed this exact, typed Boolean argument.
                                self.plan.instructions[pc - 1].operation =
                                    operation::less_than_boolean;
                            }
                            operation::call(target)
                        } else if let Some(newline) = builtin(name) {
                            if count != 1 {
                                return Err(error::unsupported);
                            }
                            if profile.boolean_control_forms() {
                                operation::builtin_console { newline }
                            } else {
                                operation::console { newline }
                            }
                        } else if let Some(map_operation) = syntax.map_builtin(name, count) {
                            map_operation
                        } else if profile.indexed_storage_forms()
                            && name == "array__push"
                            && count == 2
                        {
                            syntax.array_push().ok_or(error::unsupported)?
                        } else if syntax.byte_substring() && name == "String__substr" && count == 3
                        {
                            operation::text_substring
                        } else if (syntax.sse_batch_helpers() || syntax.setup_response())
                            && name == "panic"
                            && count == 1
                        {
                            operation::program_panic
                        } else {
                            return Err(error::unsupported);
                        }
                    }
                    operation::function(_) => operation::function(
                        self.plan
                            .functions()
                            .iter()
                            .position(|function| function.name == name)
                            .ok_or(error::unsupported)?,
                    ),
                    #[cfg(not(target_os = "none"))]
                    operation::parallel_map(_) => operation::parallel_map(
                        self.plan
                            .functions()
                            .iter()
                            .position(|function| function.name == name)
                            .ok_or(error::unsupported)?,
                    ),
                    operation::method_call {
                        static_layout,
                        slot,
                        arguments,
                    } => {
                        let signature = self
                            .plan
                            .classes
                            .signature(static_layout, slot)
                            .ok_or(error::unsupported)?;
                        if signature.arguments() != arguments {
                            return Err(error::syntax);
                        }
                        old
                    }
                    operation::jump(_) | operation::branch { .. } => {
                        let label = self
                            .labels()?
                            .iter()
                            .find(|label| label.name == name)
                            .ok_or(error::syntax)?;
                        if label.owner != owner {
                            return Err(error::syntax);
                        }
                        #[cfg(not(target_os = "none"))]
                        if self.faults.is_landing(label.target) {
                            return Err(error::syntax);
                        }
                        if let operation::branch { nonzero, .. } = old {
                            operation::branch {
                                target: label.target,
                                nonzero,
                            }
                        } else {
                            operation::jump(label.target)
                        }
                    }
                    _ => old,
                };
                self.plan.instructions[pc].operation = resolved;
                if matches!(
                    resolved,
                    operation::console { .. } | operation::builtin_console { .. }
                ) {
                    self.plan.authority |= authority::console_write;
                }
                if matches!(resolved, operation::label) {
                    self.block_start[pc] = true;
                }
                let ends_block = matches!(
                    resolved,
                    operation::jump(_)
                        | operation::branch { .. }
                        | operation::ret
                        | operation::generated_fallthrough
                        | operation::program_panic
                );
                #[cfg(not(target_os = "none"))]
                let ends_block = ends_block
                    || matches!(
                        resolved,
                        operation::fault_raise(_)
                            | operation::fault_resume(_)
                            | operation::fault_rethrow(_)
                    );
                if ends_block && pc + 1 < end {
                    self.block_start[pc + 1] = true;
                }
            }
        }
        #[cfg(not(target_os = "none"))]
        if syntax.parallel_time() {
            self.validate_parallel_workers()?;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.telemetry_relay() {
            self.validate_isolated_raw_buffers()?;
        }
        let end = self.plan.instruction_count;
        if syntax.partition_checks() {
            // Keep the same edition-wide limit, including unreachable
            // blocks, before reusing the CFG table for individual bodies.
            if self.block_start[..end]
                .iter()
                .filter(|&&start| start)
                .count()
                > syntax.block_limit()
            {
                return Err(error::limit);
            }
            Ok(())
        } else {
            self.collect_blocks(0, end, syntax.block_limit())
        }
    }

    fn collect_blocks(&mut self, start: usize, end: usize, limit: usize) -> Result<(), error> {
        self.block_count = 0;
        let limit = limit.min(self.blocks.len());
        for pc in start..end {
            if self.block_start[pc] {
                if self.block_count == limit {
                    return Err(error::limit);
                }
                self.blocks[self.block_count] = pc;
                self.block_count += 1;
            }
        }
        Ok(())
    }

    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    fn normalize_bool_argument(&mut self, start: usize, pc: usize, target: usize) {
        if pc == start {
            return;
        }
        let operation::integer(literal @ (0 | 1)) = self.plan.instructions[pc - 1].operation else {
            return;
        };
        let callee = &self.plan.functions[target];
        let parameters = callee.parameter_count;
        if callee.parameter_kinds().last() != Some(&kind::boolean)
            || callee.end - callee.start < parameters + 3
        {
            return;
        }
        let prologue = &self.plan.instructions[callee.start..callee.start + parameters + 3];
        // The compiler first stores arguments in reverse order, then immediately
        // normalizes its last Boolean argument before that local can be observed.
        if !prologue[..parameters]
            .iter()
            .zip(callee.parameter_names[..parameters].iter().rev())
            .all(|(row, name)| matches!(row.operation, operation::store(index) if callee.local_names[index] == *name))
        {
            return;
        }
        if let operation::store(index) = prologue[0].operation
            && prologue[parameters].operation == operation::load(index)
            && prologue[parameters + 1].operation == operation::scalar_cast(scalar_cast::boolean)
            && prologue[parameters + 2].operation == operation::store(index)
        {
            // A direct jump must land on a label. This immediate literal
            // therefore feeds this exact boolean-normalizing call on every path.
            self.plan.instructions[pc - 1].operation = operation::boolean_literal(literal != 0);
        }
    }

    fn enqueue(
        &mut self,
        destination: usize,
        state: &flow_state,
        profile: parse_profile,
    ) -> Result<(), error> {
        #[cfg(not(target_os = "none"))]
        if self.faults.is_landing(destination) != state.faults.pending() {
            return Err(error::syntax);
        }
        let index = self.blocks[..self.block_count]
            .binary_search(&destination)
            .map_err(|_| error::syntax)?;
        let mut changed = !self.seen[index];
        if !self.seen[index] {
            self.states()?[index] = *state;
            self.seen[index] = true;
        } else {
            let old = &mut self.states()?[index];
            #[cfg(not(target_os = "none"))]
            if old.faults != state.faults {
                return Err(error::syntax);
            }
            #[cfg(not(target_os = "none"))]
            if old.memory != state.memory {
                return Err(error::syntax);
            }
            if old.depth != state.depth || old.stack[..old.depth] != state.stack[..state.depth] {
                return Err(error::syntax);
            }
            for (prior, incoming) in old.locals.iter_mut().zip(state.locals) {
                match (*prior, incoming) {
                    (Some(a), Some(b)) if a != b => {
                        let merged = a.merge(b, profile)?;
                        if merged != a {
                            *prior = Some(merged);
                            changed = true;
                        }
                    }
                    (Some(_), None) => {
                        *prior = None;
                        changed = true;
                    }
                    _ => {}
                }
            }
        }
        if changed && !self.queued[index] {
            if self.queue_length == self.queue.len() {
                return Err(error::limit);
            }
            let tail = (self.queue_head + self.queue_length) % self.queue.len();
            self.queue[tail] = index;
            self.queue_length += 1;
            self.queued[index] = true;
        }
        Ok(())
    }

    #[cfg(not(target_os = "none"))]
    fn inert_function_name(&self, name: &str, syntax: edition_syntax) -> bool {
        (syntax.parallel_time() && self.time_wrappers.contains(name))
            || (syntax.context_interop() && self.context_declarations.contains(name))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    fn desktop_branch_local(&self, owner: usize, local: usize) -> bool {
        let function = &self.plan.functions[owner];
        let body = &self.plan.instructions[function.start..function.end];
        // Converting an integer to its truth value is observable if any
        // use can inspect the raw value. Check even dead readers, and
        // require every load to feed a branch without an intervening row.
        let mut has_reader = false;
        for (pc, row) in body.iter().enumerate() {
            match row.operation {
                operation::load(index) if index == local => {
                    if !matches!(
                        body.get(pc + 1).map(|row| row.operation),
                        Some(operation::branch { .. })
                    ) {
                        return false;
                    }
                    has_reader = true;
                }
                operation::call_local { local: index, .. }
                | operation::desktop_truth_load(index)
                    if index == local =>
                {
                    return false;
                }
                #[cfg(not(target_os = "none"))]
                operation::reference_local(index)
                | operation::own_move(index)
                | operation::own_bind(index)
                    if index == local =>
                {
                    return false;
                }
                _ => {}
            }
        }
        has_reader
    }

    fn validate_flow(
        &mut self,
        profile: parse_profile,
        syntax: edition_syntax,
    ) -> Result<(), error> {
        let mut transfers = 0;
        if syntax.partition_checks() {
            self.validate_by_function(profile, syntax, &mut transfers)?;
        } else {
            for owner in 0..self.plan.function_count {
                self.enqueue_entry(owner, profile)?;
            }
            self.drain_flow(profile, syntax, &mut transfers)?;
        }
        if self.store_conflicts[..self.plan.instruction_count]
            .iter()
            .any(|conflict| *conflict)
        {
            return Err(error::syntax);
        }
        Ok(())
    }

    fn enqueue_entry(&mut self, owner: usize, profile: parse_profile) -> Result<(), error> {
        let function = &self.plan.functions[owner];
        let mut state = flow_state::empty();
        for kind in function.parameter_kinds() {
            state.push(*kind)?;
        }
        self.enqueue(function.start, &state, profile)
    }

    fn validate_by_function(
        &mut self,
        profile: parse_profile,
        syntax: edition_syntax,
        transfers: &mut usize,
    ) -> Result<(), error> {
        for owner in 0..self.plan.function_count {
            let function = &self.plan.functions[owner];
            // Calls consume their declared signatures. Resolved branches stay
            // within the function, so no validation state crosses this cut.
            self.collect_blocks(function.start, function.end, maximum_basic_blocks)?;
            self.seen[..self.block_count].fill(false);
            self.queued[..self.block_count].fill(false);
            self.queue_head = 0;
            self.enqueue_entry(owner, profile)?;
            self.drain_flow(profile, syntax, transfers)?;
        }
        Ok(())
    }

    fn drain_flow(
        &mut self,
        profile: parse_profile,
        syntax: edition_syntax,
        transfers: &mut usize,
    ) -> Result<(), error> {
        let stream_conditions = syntax.accept_stream_conditions()
            || syntax.desktop_preference()
            || syntax.sidebar_preference()
            || syntax.conversation_save();
        #[cfg(not(target_os = "none"))]
        let text_inequality = stream_conditions || syntax.typed_faults() || syntax.setup_response();
        #[cfg(target_os = "none")]
        let text_inequality = stream_conditions || syntax.setup_response();
        while self.queue_length != 0 {
            let block = self.queue[self.queue_head];
            self.queue_head = (self.queue_head + 1) % self.queue.len();
            self.queue_length -= 1;
            self.queued[block] = false;
            let start = self.blocks[block];
            let owner = self
                .plan
                .functions()
                .iter()
                .position(|function| function.start <= start && start < function.end)
                .ok_or(error::syntax)?;
            let function_end = self.plan.functions[owner].end;
            let end = if block + 1 == self.block_count {
                function_end
            } else {
                self.blocks[block + 1].min(function_end)
            };
            let mut state = self.states()?[block];
            let mut terminal = false;
            for pc in start..end {
                *transfers += 1;
                if *transfers > maximum_validation_transfers {
                    return Err(error::limit);
                }
                #[cfg(not(target_os = "none"))]
                if state.faults.pending()
                    && !matches!(
                        self.plan.instructions[pc].operation,
                        operation::label | operation::fault_save(_)
                    )
                {
                    return Err(error::syntax);
                }
                match self.plan.instructions[pc].operation {
                    operation::integer(_) => state.push(kind::integer)?,
                    #[cfg(any(
                        not(target_os = "none"),
                        feature = "native_setup_completion",
                        feature = "native_desktop_preferences"
                    ))]
                    operation::boolean_literal(_) => state.push(kind::boolean)?,
                    #[cfg(not(target_os = "none"))]
                    operation::monotonic_clock_read => state.push(kind::integer)?,
                    #[cfg(not(target_os = "none"))]
                    operation::wall_clock_read => state.push(kind::integer)?,
                    #[cfg(not(target_os = "none"))]
                    operation::sleep => state.integer()?,
                    #[cfg(not(target_os = "none"))]
                    operation::parallel_map(_) => {
                        if state.pop()? != kind::array_integer {
                            return Err(error::syntax);
                        }
                        state.push(kind::array_integer)?;
                    }
                    operation::float(_) => state.push(kind::float)?,
                    operation::scalar_cast(conversion) => {
                        let source = state.pop()?;
                        let result = match conversion {
                            scalar_cast::boolean => kind::boolean,
                            scalar_cast::byte => kind::byte,
                            scalar_cast::integer32 | scalar_cast::integer64 => kind::integer,
                            scalar_cast::float_identity => kind::float,
                        };
                        let valid = if result == kind::float {
                            source == kind::float
                        } else {
                            matches!(source, kind::integer | kind::boolean | kind::byte)
                        };
                        if !valid {
                            return Err(error::syntax);
                        }
                        state.push(result)?;
                    }
                    operation::global_load(_) => state.push(kind::integer)?,
                    operation::global_store(_) => {
                        state.integer()?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::integer_text
                        if syntax.bundled_entropy() || syntax.bundled_file_time() =>
                    {
                        match state.pop()? {
                            kind::integer => {}
                            kind::boolean => {
                                self.plan.instructions[pc].operation = operation::boolean_text;
                            }
                            _ => return Err(error::syntax),
                        }
                        state.push(kind::text)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                    operation::conversation_input => state.push(kind::text)?,
                    operation::integer_text => {
                        state.integer()?;
                        state.push(kind::text)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::boolean_text => {
                        if state.pop()? != kind::boolean {
                            return Err(error::syntax);
                        }
                        state.push(kind::text)?;
                    }
                    operation::text(_) => state.push(kind::text)?,
                    operation::function(target) => {
                        state.push(kind::function(self.plan.functions[target].signature))?;
                    }
                    operation::record_new(layout) => state.push(kind::record(layout))?,
                    operation::enum_new { layout, variant } => {
                        if let Some(payload) = self.plan.enumerations[usize::from(layout)].variants
                            [usize::from(variant)]
                        .payload_kind
                            && state.pop()? != payload
                        {
                            return Err(error::syntax);
                        }
                        state.push(kind::enumeration(layout))?;
                    }
                    operation::enum_is { layout, .. } => {
                        if state.pop()? != kind::enumeration(layout) {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    operation::enum_unwrap { layout, payload } => {
                        if state.pop()? != kind::enumeration(layout) {
                            return Err(error::syntax);
                        }
                        // Same-enum joins and parameters intentionally retain
                        // nominal type only; execution checks exact payload shape.
                        if payload {
                            state.push(kind::integer)?;
                        }
                    }
                    operation::enum_unwrap_typed { layout, payload } => {
                        if state.pop()? != kind::enumeration(layout) {
                            return Err(error::syntax);
                        }
                        if let Some(payload) = payload {
                            state.push(payload)?;
                        }
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::enum_unwrap_integer_payload { layout, .. } => {
                        if state.pop()? != kind::enumeration(layout) {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    operation::record_get(field) | operation::record_set(field) => {
                        let write = matches!(
                            self.plan.instructions[pc].operation,
                            operation::record_set(_)
                        );
                        let incoming = if write { Some(state.pop()?) } else { None };
                        let kind::record(layout) = state.pop()? else {
                            return Err(error::syntax);
                        };
                        let field_kind = self.plan.records[usize::from(layout)]
                            .field_kind(field)
                            .ok_or(error::syntax)?;
                        if incoming.is_some_and(|actual| actual != field_kind) {
                            return Err(error::syntax);
                        }
                        state.push(if write {
                            kind::record(layout)
                        } else {
                            field_kind
                        })?;
                    }
                    operation::class_upcast(target) => {
                        let kind::record(current_view) = state.pop()? else {
                            return Err(error::syntax);
                        };
                        if !self.plan.class_assignable(target, current_view) {
                            return Err(error::syntax);
                        }
                        state.push(kind::record(target))?;
                    }
                    operation::concat => {
                        if state.pop()? != kind::text || state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::text)?;
                    }
                    op @ (operation::text_byte_at | operation::text_byte_length) => {
                        if op == operation::text_byte_at {
                            state.integer()?;
                        }
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::desktop_char_code => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::desktop_char_from_code => {
                        state.integer()?;
                        state.push(kind::text)?;
                    }
                    operation::text_from_byte => {
                        state.integer()?;
                        state.push(kind::text)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::entropy { layout, .. } => {
                        state.integer()?;
                        state.push(kind::enumeration(layout))?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::file_time { form, layout } => {
                        if form == file_time_form::write_text && state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::enumeration(layout))?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::convert_i32_to_char => {
                        state.integer()?;
                        state.push(kind::text)?;
                    }
                    operation::nildata_request { .. } => {
                        state.integer()?;
                        for _ in 0..3 {
                            if state.pop()? != kind::text {
                                return Err(error::syntax);
                            }
                        }
                        state.push(kind::array_text)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
                    operation::setup_state_read { layout } => {
                        state.push(kind::enumeration(layout))?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                    operation::preference_read { layout, .. } => {
                        state.push(kind::enumeration(layout))?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                    operation::initialize_appearance_default => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                    operation::load_appearance_default(_) => state.push(kind::text)?,
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::initialize_desktop_default => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::load_desktop_default(_) => state.push(kind::text)?,
                    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                    operation::initialize_sidebar_default => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                    operation::load_sidebar_default(_) => state.push(kind::text)?,
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                    operation::setup_state_write { layout } => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::enumeration(layout))?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                    operation::setup_clock_read => state.push(kind::integer)?,
                    operation::convert_try_to_i64 { layout } => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::enumeration(layout))?;
                    }
                    operation::text_substring => {
                        state.integer()?;
                        state.integer()?;
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::text)?;
                    }
                    operation::array_literal { count, element } => {
                        let base = state.depth.checked_sub(count).ok_or(error::syntax)?;
                        if state.stack[base..state.depth]
                            .iter()
                            .any(|kind| *kind != element)
                        {
                            return Err(error::syntax);
                        }
                        state.truncate(base)?;
                        state.push(match element {
                            kind::integer => kind::array_integer,
                            kind::text => kind::array_text,
                            kind::record(layout) => kind::array_record(layout),
                            _ => return Err(error::syntax),
                        })?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::array_new_i32(count) => {
                        for _ in 0..count {
                            state.integer()?;
                        }
                        state.push(kind::array_integer32)?;
                    }
                    operation::array_len => {
                        let value = state.pop()?;
                        let array = matches!(
                            value,
                            kind::array_integer | kind::array_text | kind::array_record(_)
                        );
                        #[cfg(not(target_os = "none"))]
                        let array = array || value == kind::array_integer32;
                        if !array {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    operation::array_get => {
                        state.integer()?;
                        let element = match state.pop()? {
                            kind::array_integer | kind::buffer_integer => kind::integer,
                            #[cfg(not(target_os = "none"))]
                            kind::buffer_byte | kind::array_integer32 => kind::integer,
                            kind::array_text => kind::text,
                            kind::array_record(layout) => kind::record(layout),
                            _ => return Err(error::syntax),
                        };
                        state.push(element)?;
                    }
                    operation::array_set => {
                        let item = state.pop()?;
                        state.integer()?;
                        match (state.pop()?, item) {
                            (kind::array_integer | kind::buffer_integer, kind::integer) => {}
                            #[cfg(not(target_os = "none"))]
                            (kind::array_integer32, kind::integer) => {}
                            #[cfg(not(target_os = "none"))]
                            (kind::buffer_byte, kind::byte) => {}
                            _ => return Err(error::syntax),
                        }
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::array_set_record => {
                        let item = state.pop()?;
                        state.integer()?;
                        let kind::array_record(layout) = state.pop()? else {
                            return Err(error::syntax);
                        };
                        if !self.map_entry_layout(layout) || item != kind::record(layout) {
                            return Err(error::syntax);
                        }
                    }
                    operation::array_push => {
                        state.integer()?;
                        if state.pop()? != kind::array_integer {
                            return Err(error::syntax);
                        }
                    }
                    operation::array_push_text => {
                        if state.pop()? != kind::text || state.pop()? != kind::array_text {
                            return Err(error::syntax);
                        }
                    }
                    operation::array_push_text_or_record => {
                        let received = state.pop()?;
                        let expected = match state.pop()? {
                            kind::array_text if !syntax.bundled_stdlib_map() => kind::text,
                            kind::array_record(layout) => {
                                #[cfg(not(target_os = "none"))]
                                if syntax.bundled_stdlib_map() && !self.map_entry_layout(layout) {
                                    return Err(error::syntax);
                                }
                                kind::record(layout)
                            }
                            _ => return Err(error::syntax),
                        };
                        if received != expected {
                            return Err(error::syntax);
                        }
                    }
                    operation::buffer_alloc => {
                        state.integer()?;
                        state.push(kind::buffer_integer)?;
                    }
                    operation::buffer_free => match state.pop()? {
                        kind::buffer_integer => {}
                        #[cfg(not(target_os = "none"))]
                        kind::buffer_byte => state.free_byte_buffer()?,
                        _ => return Err(error::syntax),
                    },
                    #[cfg(not(target_os = "none"))]
                    operation::own_enter(scope) => state.memory.enter(scope)?,
                    #[cfg(not(target_os = "none"))]
                    operation::own_leave => state.leave_owned_scope()?,
                    #[cfg(not(target_os = "none"))]
                    op @ (operation::own_alloc | operation::own_alloc_byte) => {
                        state.memory.require_available_owner()?;
                        state.integer()?;
                        state.push(if op == operation::own_alloc {
                            kind::pointer_integer
                        } else {
                            kind::pointer_byte
                        })?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::own_bind(index) => {
                        state.owned_local_kind(index)?;
                        state.memory.bind(index)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::own_move(index) => state.move_owned_local(index)?,
                    #[cfg(not(target_os = "none"))]
                    operation::pointer_add => {
                        state.integer()?;
                        let pointer = state.pop_owned_pointer()?;
                        state.push(pointer)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::pointer_read => {
                        state.pop_owned_pointer()?;
                        state.push(kind::integer)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::pointer_write => {
                        let item = state.pop()?;
                        let pointer = state.pop_owned_pointer()?;
                        if !matches!(
                            (pointer, item),
                            (kind::pointer_integer, kind::integer)
                                | (kind::pointer_byte, kind::byte)
                        ) {
                            return Err(error::syntax);
                        }
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::byte_buffer_alloc => state.allocate_byte_buffer()?,
                    #[cfg(not(target_os = "none"))]
                    operation::reference_local(index) => {
                        let Some(local_type::exact(kind::record(layout))) = state.locals[index]
                        else {
                            return Err(error::syntax);
                        };
                        if self.plan.classes.is_class(layout) {
                            return Err(error::unsupported);
                        }
                        state.push(kind::record(layout))?;
                    }
                    operation::load(index) => {
                        let value = match state.locals[index].ok_or(error::syntax)? {
                            local_type::exact(value) => value,
                            local_type::boolean_integer => {
                                if pc + 1 >= end {
                                    return Err(error::syntax);
                                }
                                match self.plan.instructions[pc + 1].operation {
                                    operation::scalar_cast(scalar_cast::boolean) => {}
                                    #[cfg(not(target_os = "none"))]
                                    operation::not
                                        if syntax.bundled_entropy()
                                            && self.plan.functions[owner].local_names[index]
                                                .starts_with("$ny.temp.logical_or.") => {}
                                    // Local identifiers already require a canonical
                                    // counter. This adjacent branch consumes the
                                    // value immediately and accepts both runtime kinds.
                                    operation::branch { .. }
                                        if syntax.setup_response()
                                            && self.plan.functions[owner].local_names[index]
                                                .starts_with("$ny.temp.logical_or.") => {}
                                    operation::branch { nonzero: false, .. }
                                        if stream_conditions
                                            && self.plan.functions[owner].local_names[index]
                                                .starts_with("$ny.temp.logical_and.") => {}
                                    #[cfg(any(
                                        not(target_os = "none"),
                                        feature = "native_desktop_preferences"
                                    ))]
                                    operation::store(destination)
                                        if syntax.desktop_preference()
                                            && index != destination
                                            && desktop_logical_local(
                                                self.plan.functions[owner].local_names[index],
                                            )
                                            && desktop_logical_local(
                                                self.plan.functions[owner].local_names[destination],
                                            )
                                            && self.desktop_branch_local(owner, destination) =>
                                    {
                                        self.plan.instructions[pc].operation =
                                            operation::desktop_truth_load(index);
                                    }
                                    _ => return Err(error::syntax),
                                }
                                kind::boolean
                            }
                        };
                        state.push(value)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::desktop_truth_load(index) => {
                        if !state.locals[index].is_some_and(local_type::boolean_integer_member) {
                            return Err(error::syntax);
                        }
                        state.push(kind::boolean)?;
                    }
                    operation::store(index) => {
                        #[cfg(not(target_os = "none"))]
                        if state.memory.owns(index) {
                            return Err(error::syntax);
                        }
                        let incoming = local_type::exact(state.pop()?);
                        self.store_conflicts[pc] = false;
                        if let Some(old) = state.locals[index] {
                            let merged = old.merge(incoming, profile)?;
                            self.store_conflicts[pc] = old != incoming
                                && old != local_type::boolean_integer
                                && merged == local_type::boolean_integer;
                        }
                        // STORE kills the previous state. Only predecessor
                        // merging creates a union, never a speculative store.
                        state.locals[index] = Some(incoming);
                    }
                    operation::cast(_) | operation::negate(_) => {
                        state.integer()?;
                        state.push(kind::integer)?;
                    }
                    operation::not => {
                        state.truth(profile)?;
                        state.push(kind::integer)?;
                    }
                    operation::compare(opcode @ ("CMP_EQ" | "CMP_NE"))
                        if profile.choice_record_forms()
                            && (opcode == "CMP_EQ" || text_inequality) =>
                    {
                        let right = state.pop()?;
                        match (state.pop()?, right) {
                            (kind::integer, kind::integer) => {}
                            (kind::text, kind::text) => {
                                // Exact stack joins make the specialization
                                // stable across subsequent worklist visits.
                                self.plan.instructions[pc].operation = if opcode == "CMP_EQ" {
                                    operation::text_equal
                                } else {
                                    operation::text_not_equal
                                };
                            }
                            _ => return Err(error::syntax),
                        }
                        state.push(kind::integer)?;
                    }
                    operation::text_equal | operation::text_not_equal => {
                        if state.pop()? != kind::text || state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::compare(opcode @ ("CMP_LT" | "CMP_LE" | "CMP_GT" | "CMP_GE"))
                        if syntax.desktop_preference() =>
                    {
                        let right = state.pop()?;
                        match (state.pop()?, right) {
                            (kind::integer, kind::integer) => {}
                            (kind::text, kind::text) => {
                                self.plan.instructions[pc].operation =
                                    operation::desktop_text_order(opcode);
                            }
                            _ => return Err(error::syntax),
                        }
                        state.push(kind::integer)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    operation::desktop_text_order(_) => {
                        if state.pop()? != kind::text || state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        state.push(kind::integer)?;
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                    operation::less_than_boolean => {
                        state.integer()?;
                        state.integer()?;
                        state.push(kind::boolean)?;
                    }
                    operation::binary { .. } | operation::compare(_) => {
                        state.integer()?;
                        state.integer()?;
                        state.push(kind::integer)?;
                    }
                    operation::pop => {
                        state.pop()?;
                    }
                    operation::console { .. } => {
                        if !matches!(state.pop()?, kind::integer | kind::text) {
                            return Err(error::syntax);
                        }
                    }
                    operation::builtin_console { .. } => {
                        let value = state.pop()?;
                        if !matches!(value, kind::integer | kind::text | kind::float)
                            && !(profile.cross_book_forms() && value == kind::boolean)
                        {
                            return Err(error::syntax);
                        }
                    }
                    operation::nop | operation::label => {}
                    operation::call(target) => {
                        #[cfg(not(target_os = "none"))]
                        if state.faults.has_region() {
                            self.fault_edge(state, profile)?;
                        }
                        let function = &self.plan.functions[target];
                        state.call(function, function.parameter_count)?;
                    }
                    operation::method_call {
                        static_layout,
                        slot,
                        arguments,
                    } => {
                        #[cfg(not(target_os = "none"))]
                        if state.faults.has_region() || !state.memory.idle() {
                            return Err(error::unsupported);
                        }
                        let signature = self
                            .plan
                            .classes
                            .signature(static_layout, slot)
                            .ok_or(error::syntax)?;
                        let receiver = state.depth.checked_sub(arguments).ok_or(error::syntax)?;
                        if state.stack[receiver] != kind::record(static_layout)
                            || state.stack[receiver + 1..state.depth] != *signature.parameters()
                        {
                            return Err(error::syntax);
                        }
                        state.truncate(receiver)?;
                        if let Some(kind) = signature.return_kind {
                            state.push(kind)?;
                        }
                    }
                    operation::call_local { local, arguments } => {
                        #[cfg(not(target_os = "none"))]
                        if state.faults.has_region() || !state.memory.idle() {
                            return Err(error::unsupported);
                        }
                        let Some(local_type::exact(kind::function(signature))) =
                            state.locals[local]
                        else {
                            return Err(error::syntax);
                        };
                        let function = self
                            .plan
                            .functions()
                            .get(usize::from(signature))
                            .ok_or(error::syntax)?;
                        state.call(function, arguments)?;
                    }
                    operation::jump(target) => {
                        self.enqueue(target, &state, profile)?;
                        terminal = true;
                    }
                    operation::branch { target, .. } => {
                        state.truth(profile)?;
                        self.enqueue(target, &state, profile)?;
                    }
                    operation::ret => {
                        #[cfg(not(target_os = "none"))]
                        if !state.faults.clean() || !state.memory.idle() {
                            return Err(error::syntax);
                        }
                        match self.plan.functions[owner].return_kind {
                            None if state.depth == 0 => {}
                            Some(kind) if state.depth == 1 && state.stack[0] == kind => {}
                            _ => return Err(error::syntax),
                        }
                        terminal = true;
                    }
                    operation::generated_fallthrough => {
                        #[cfg(not(target_os = "none"))]
                        if !state.faults.clean() || !state.memory.idle() {
                            return Err(error::syntax);
                        }
                        terminal = true;
                    }
                    operation::program_panic => {
                        if state.pop()? != kind::text {
                            return Err(error::syntax);
                        }
                        terminal = true;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_enter { region, .. } => {
                        state
                            .faults
                            .enter(region, state.depth, state.memory.scope())?;
                        // Check the dispatcher from the declared entry even
                        // when the protected body cannot actually raise.
                        self.fault_edge(state, profile)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_leave(region) => state.faults.leave(region)?,
                    #[cfg(not(target_os = "none"))]
                    operation::fault_raise(layout) => {
                        if state.pop()? != kind::record(layout) {
                            return Err(error::syntax);
                        }
                        self.fault_edge(state, profile)?;
                        terminal = true;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_save(slot) => state.faults.save(slot)?,
                    #[cfg(not(target_os = "none"))]
                    operation::fault_match { slot, .. } => {
                        state.faults.require_saved(slot)?;
                        state.push(kind::integer)?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_bind { slot, layout } => {
                        state.faults.require_saved(slot)?;
                        state.push(kind::record(layout))?;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_drop(slot) => state.faults.drop(slot)?,
                    #[cfg(not(target_os = "none"))]
                    operation::fault_resume(slot) => {
                        state.faults.drop(slot)?;
                        self.fault_edge(state, profile)?;
                        terminal = true;
                    }
                    #[cfg(not(target_os = "none"))]
                    operation::fault_rethrow(slot) => {
                        state.faults.require_saved(slot)?;
                        self.fault_edge(state, profile)?;
                        terminal = true;
                    }
                }
            }
            if !terminal {
                if end == function_end {
                    return Err(error::syntax);
                }
                self.enqueue(end, &state, profile)?;
            }
        }
        Ok(())
    }
}

pub struct admitted_program<'a, 'w> {
    profile: u32,
    edition: &'a [u8],
    identity: [u8; 32],
    required: u64,
    granted: u64,
    plan: &'w program<'a>,
}

impl<'a> admitted_program<'a, '_> {
    pub const fn profile(&self) -> u32 {
        self.profile
    }
    pub const fn edition(&self) -> &'a [u8] {
        self.edition
    }
    pub const fn identity(&self) -> [u8; 32] {
        self.identity
    }
    pub const fn intent(&self) -> &'a str {
        self.plan.intent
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

/// Validates completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    encode_profile(edition, output, workspace, parse_profile::flow)
}

fn encode_profile<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
    profile: parse_profile,
) -> Result<usize, error> {
    workspace.parse(edition, profile, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, profile.tag())
}

fn encode_plan(
    edition: &[u8],
    output: &mut [u8],
    plan: &program<'_>,
    profile: u32,
) -> Result<usize, error> {
    let intent = plan.intent.as_bytes();
    let manifest_length = manifest_header_bytes + intent.len();
    let edition_offset = image_header_bytes + manifest_length;
    let total = edition_offset + edition.len();
    if output.len() < total {
        return Err(error::output);
    }
    let identity = sha256(edition);
    let image = &mut output[..total];
    image.fill(0);
    image[..8].copy_from_slice(b"ANPROG\r\n");
    put16(image, 8, 1);
    put16(image, 10, image_header_bytes as u16);
    put32(image, 12, profile);
    put64(image, 16, image_header_bytes as u64);
    put64(image, 24, manifest_length as u64);
    put64(image, 32, edition_offset as u64);
    put64(image, 40, edition.len() as u64);
    put64(image, 48, total as u64);
    let manifest = &mut image[image_header_bytes..edition_offset];
    manifest[..8].copy_from_slice(b"ANSMAN\r\n");
    put16(manifest, 8, 1);
    put16(manifest, 10, manifest_header_bytes as u16);
    put32(manifest, 12, profile);
    put64(manifest, 16, plan.authority);
    put64(manifest, 24, edition.len() as u64);
    manifest[32..64].copy_from_slice(&identity);
    put32(manifest, 64, intent.len() as u32);
    manifest[manifest_header_bytes..].copy_from_slice(intent);
    image[edition_offset..].copy_from_slice(edition);
    Ok(total)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_profile(image, ceiling, workspace, parse_profile::flow)
}

fn admit_profile<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
    profile: parse_profile,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with(
        image,
        ceiling,
        workspace,
        profile.tag(),
        |workspace, edition| workspace.parse(edition, profile, validation_purpose::production),
    )
}

fn admit_with<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
    profile: u32,
    validate: impl FnOnce(&mut validation_workspace<'a>, &'a [u8]) -> Result<(), error>,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with_limit(
        image,
        ceiling,
        workspace,
        profile,
        maximum_edition_bytes,
        validate,
    )
}

const fn allowed_authority(profile: u32) -> u64 {
    match profile {
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        preference_response::conversation_save::derivation_profile => authority::console_write,
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        preference_response::sidebar::derivation_profile => {
            authority::known | authority::sidebar_state_read
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        preference_response::conversation::derivation_profile => {
            authority::known | authority::conversation_state_read
        }
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        preference_response::desktop::derivation_profile => {
            authority::known | authority::desktop_state_read
        }
        #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
        preference_response::appearance::derivation_profile => {
            authority::known | authority::appearance_state_read
        }
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        setup_response::completion::derivation_profile => {
            authority::known
                | authority::setup_state_read
                | authority::setup_state_write
                | authority::wall_clock_read
        }
        #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
        setup_response::state::derivation_profile => authority::known | authority::setup_state_read,
        #[cfg(not(target_os = "none"))]
        bundled_file_time::derivation_profile => {
            authority::known
                | authority::wall_clock_read
                | authority::sleep
                | authority::entropy_read
                | authority::file_time
        }
        #[cfg(not(target_os = "none"))]
        bundled_entropy::derivation_profile => {
            authority::known
                | authority::wall_clock_read
                | authority::sleep
                | authority::entropy_read
        }
        #[cfg(not(target_os = "none"))]
        binary_v3::monotonic_clock::derivation_profile => {
            authority::known | authority::monotonic_clock_read
        }
        #[cfg(not(target_os = "none"))]
        parallel_time::derivation_profile
        | fault_ownership::derivation_profile
        | context_interop::derivation_profile
        | bundled_contracts::derivation_profile
        | bundled_stdlib_map::derivation_profile
        | bundled_byte_access::derivation_profile
        | bundled_extensions::derivation_profile
        | bundled_guide_constructs::derivation_profile
        | telemetry_relay::derivation_profile => {
            authority::known | authority::wall_clock_read | authority::sleep
        }
        _ => authority::known,
    }
}

fn admit_with_limit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
    profile: u32,
    edition_limit: usize,
    validate: impl FnOnce(&mut validation_workspace<'a>, &'a [u8]) -> Result<(), error>,
) -> Result<admitted_program<'a, 'w>, error> {
    workspace.reset();
    let allowed = allowed_authority(profile);
    if ceiling & !allowed != 0 {
        return Err(error::ceiling);
    }
    if image.len() < image_header_bytes + manifest_header_bytes
        || image.len()
            > image_header_bytes + manifest_header_bytes + maximum_intent_bytes + edition_limit
    {
        return Err(error::image);
    }
    if &image[..8] != b"ANPROG\r\n"
        || get16(image, 10) != image_header_bytes as u16
        || image[56..64].iter().any(|b| *b != 0)
    {
        return Err(error::encoding);
    }
    if get16(image, 8) != 1 {
        return Err(error::version);
    }
    if get32(image, 12) != profile {
        return Err(error::profile);
    }
    let manifest_length = get64(image, 24);
    let edition_offset = get64(image, 32);
    let edition_length = get64(image, 40);
    if get64(image, 16) != image_header_bytes as u64
        || !(manifest_header_bytes as u64 + 1
            ..=manifest_header_bytes as u64 + maximum_intent_bytes as u64)
            .contains(&manifest_length)
        || edition_offset != image_header_bytes as u64 + manifest_length
        || !(1..=edition_limit as u64).contains(&edition_length)
        || edition_offset.checked_add(edition_length) != Some(image.len() as u64)
        || get64(image, 48) != image.len() as u64
    {
        return Err(error::layout);
    }
    let manifest = &image[image_header_bytes..edition_offset as usize];
    let edition = &image[edition_offset as usize..];
    if &manifest[..8] != b"ANSMAN\r\n"
        || get16(manifest, 10) != manifest_header_bytes as u16
        || manifest[68..96].iter().any(|b| *b != 0)
    {
        return Err(error::encoding);
    }
    if get16(manifest, 8) != 1 {
        return Err(error::version);
    }
    if get32(manifest, 12) != profile {
        return Err(error::profile);
    }
    if get64(manifest, 24) != edition_length
        || get32(manifest, 64) as u64 != manifest_length - manifest_header_bytes as u64
    {
        return Err(error::layout);
    }
    let required = get64(manifest, 16);
    if required & !allowed != 0 {
        return Err(error::unsupported);
    }
    let intent =
        core::str::from_utf8(&manifest[manifest_header_bytes..]).map_err(|_| error::intent)?;
    let identity = sha256(edition);
    if identity.as_slice() != &manifest[32..64] {
        return Err(error::identity);
    }
    validate(workspace, edition)?;
    if required != workspace.plan.authority || intent != workspace.plan.intent {
        return Err(error::mismatch);
    }
    if required & !ceiling != 0 {
        return Err(error::ceiling);
    }
    Ok(admitted_program {
        profile,
        edition,
        identity,
        required,
        granted: required & ceiling,
        plan: &workspace.plan,
    })
}

fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t'])
}
fn identifier(value: &str) -> Result<(), error> {
    if value.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    let mut bytes = value.bytes();
    if !bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(error::syntax);
    }
    Ok(())
}

fn label_identifier(name: &str, owner: &str, syntax: edition_syntax) -> Result<(), error> {
    if syntax.telemetry_relay() && name.contains("::") {
        // The SDK preserves the enclosing class method's qualified spelling.
        record_identifier(name)?;
        let local = name
            .strip_prefix(owner)
            .and_then(|suffix| suffix.strip_prefix("__L_"))
            .ok_or(error::syntax)?;
        identifier(local)
    } else {
        identifier(name)
    }
}

#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
fn desktop_logical_local(name: &str) -> bool {
    // The declaration parser already checked the decimal temporary suffix.
    name.starts_with("$ny.temp.logical_and.") || name.starts_with("$ny.temp.logical_or.")
}

fn local_identifier(value: &str, profile: parse_profile) -> Result<(), error> {
    if profile.hygienic_local_forms()
        && let Some(suffix) = value.strip_prefix("$ny.local.")
    {
        if value.len() > maximum_name_bytes {
            return Err(error::limit);
        }
        let (counter, name) = suffix.split_once('.').ok_or(error::syntax)?;
        canonical_local_counter(counter)?;
        return identifier(name);
    }
    if !profile.scalar_forms() || !value.starts_with("$ny.temp.") {
        return identifier(value);
    }
    if value.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    let (prefix, counter) = value[9..].split_once('.').ok_or(error::syntax)?;
    identifier(prefix)?;
    // Retain canonical spelling as identity. The counter is never an index or
    // a quantity, so its bounded decimal bytes need no integer conversion.
    canonical_local_counter(counter)
}

fn canonical_local_counter(counter: &str) -> Result<(), error> {
    if counter.is_empty()
        || !counter.bytes().all(|byte| byte.is_ascii_digit())
        || (counter.len() > 1 && counter.starts_with('0'))
    {
        return Err(error::syntax);
    }
    Ok(())
}
fn builtin(name: &str) -> Option<bool> {
    match name {
        "println" | "core__print" | "console__writeln" => Some(true),
        "console__write" | "console__sys_write" => Some(false),
        _ => None,
    }
}
fn width(value: &str) -> Result<&'static str, error> {
    match value {
        "i32" => Ok("i32"),
        "i64" => Ok("i64"),
        _ => Err(error::unsupported),
    }
}
fn value_kind(
    value: &str,
    profile: parse_profile,
    syntax: edition_syntax,
    records: &[record_layout<'_>],
    enumerations: &[enum_layout<'_>],
) -> Result<kind, error> {
    match value {
        "i32" | "i64" => Ok(kind::integer),
        "bool" if profile.typed_scalar_forms() => Ok(kind::boolean),
        "u8" if profile.typed_scalar_forms() => Ok(kind::byte),
        "f64" if profile.typed_scalar_forms() => Ok(kind::float),
        "text" => Ok(kind::text),
        "array<i64>" if profile.array_forms() => Ok(kind::array_integer),
        "array<text>" if profile.array_forms() => Ok(kind::array_text),
        choice_records::sse_event_array if syntax.sse_feed() => {
            nominal_array_kind(choice_records::sse_event, records)
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        preference_response::conversation_save::array if syntax.conversation_save() => {
            nominal_array_kind(preference_response::conversation_save::entry, records)
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        preference_response::sidebar::project_array if syntax.sidebar_preference() => {
            nominal_array_kind(preference_response::sidebar::project_entry, records)
        }
        _ if profile.record_forms() => {
            if let Some(index) = records.iter().position(|record| record.name == value) {
                Ok(kind::record(index as u8))
            } else {
                enum_signature_index(value, profile, syntax, enumerations)?
                    .map(|index| kind::enumeration(index as u8))
                    .ok_or(error::unsupported)
            }
        }
        _ => Err(error::unsupported),
    }
}
fn binary(value: &str) -> Option<&'static str> {
    Some(match value {
        "ADD" => "ADD",
        "SUB" => "SUB",
        "MUL" => "MUL",
        "DIV" => "DIV",
        "MOD" => "MOD",
        "BIT_AND" => "BIT_AND",
        "BIT_OR" => "BIT_OR",
        "BIT_XOR" => "BIT_XOR",
        "SHL" => "SHL",
        "SHR" => "SHR",
        _ => return None,
    })
}
fn comparison(value: &str) -> Option<&'static str> {
    Some(match value {
        "CMP_EQ" => "CMP_EQ",
        "CMP_NE" => "CMP_NE",
        "CMP_LT" => "CMP_LT",
        "CMP_LE" => "CMP_LE",
        "CMP_GT" => "CMP_GT",
        "CMP_GE" => "CMP_GE",
        _ => return None,
    })
}
fn unsigned(value: &str) -> Result<usize, error> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error::syntax);
    }
    value.parse().map_err(|_| error::syntax)
}
fn decimal(value: &str) -> Result<i64, error> {
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error::unsupported);
    }
    value.parse().map_err(|_| error::syntax)
}

fn integer_literal(value: &str, profile: parse_profile) -> Result<i64, error> {
    if !profile.text_forms() {
        return decimal(value);
    }
    let unsigned = value
        .strip_prefix('-')
        .or_else(|| value.strip_prefix('+'))
        .unwrap_or(value);
    let Some(digits) = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
    else {
        // The new radix does not change decimal spelling or decimal errors.
        return decimal(value);
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(error::unsupported);
    }
    // Accumulate negatively so i64::MIN remains representable. The reference
    // uses signed stoll with base 0 and requires complete literal consumption;
    // positive 0x8000000000000000 is out of range, not a bit-pattern cast.
    let mut result = 0i64;
    for byte in digits.bytes() {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return Err(error::unsupported),
        };
        result = result
            .checked_mul(16)
            .and_then(|value| value.checked_sub(i64::from(digit)))
            .ok_or(error::syntax)?;
    }
    if value.starts_with('-') {
        Ok(result)
    } else {
        result.checked_neg().ok_or(error::syntax)
    }
}
fn debug_line(value: &str, allow_zero: bool) -> Result<usize, error> {
    let number = unsigned(value)?;
    if number > i32::MAX as usize || (!allow_zero && number == 0) {
        return Err(error::syntax);
    }
    Ok(number)
}
fn instruction_fields(
    line: &str,
    profile: parse_profile,
    syntax: edition_syntax,
) -> Result<([&str; 6], usize, usize), error> {
    let (body, source_line) = if let Some((body, comment)) = line.split_once(';') {
        let source_line = debug_line(
            trim(comment)
                .strip_prefix("line ")
                .ok_or(error::unsupported)?,
            false,
        )?;
        (trim(body), source_line)
    } else {
        (line, 0)
    };
    if body.bytes().any(|b| matches!(b, b'"' | b'\\')) {
        return Err(error::unsupported);
    }
    let mut fields = [""; 6];
    let mut count = 0;
    for field in body.split_ascii_whitespace() {
        if count == fields.len() {
            return Err(error::unsupported);
        }
        fields[count] = field;
        count += 1;
    }
    for (index, field) in fields[..count].iter().enumerate() {
        if !field.contains(',') {
            continue;
        }
        #[cfg(not(target_os = "none"))]
        if syntax.bundled_stdlib_map()
            && bundled_stdlib_map::composite_operand(&fields[..count], index)
        {
            continue;
        }
        let choice_operand = match &fields[..count] {
            ["NEW_VARIANT", ..] => Some(3),
            ["IS_VARIANT" | "UNWRAP_VARIANT", ..] => Some(2),
            [
                "INTEROP_CALL",
                "intrinsic",
                "convert.try_to_i64",
                "1",
                choice_records::i64_result_schema,
            ] if syntax.chat_json_decoder()
                || syntax.desktop_preference()
                || syntax.sidebar_preference()
                || syntax.conversation_preference()
                || syntax.conversation_save() =>
            {
                Some(4)
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "antimatter.setup_state.write",
                "1",
                choice_records::bool_result_schema,
            ] if syntax.setup_completion() => Some(4),
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "random.bytes" | "random.hex" | "random.below",
                "1",
                bundled_entropy::text_result | choice_records::i64_result_schema,
            ] if syntax.bundled_entropy() => Some(4),
            #[cfg(not(target_os = "none"))]
            [
                "INTEROP_CALL",
                "intrinsic",
                "file.modified_at" | "file.size" | "file.write_text" | "file.delete",
                "1" | "2",
                choice_records::i64_result_schema | choice_records::bool_result_schema,
            ] if syntax.bundled_file_time() => Some(4),
            _ => None,
        };
        if !profile.choice_record_forms()
            || choice_operand != Some(index)
            || choice_records::schema(field, syntax)?.is_none()
        {
            return Err(error::unsupported);
        }
    }
    Ok((fields, count, source_line))
}
fn parse_function<'a>(
    header: &'a str,
    profile: parse_profile,
    syntax: edition_syntax,
    records: &[record_layout<'a>],
    enumerations: &[enum_layout<'a>],
) -> Result<function<'a>, error> {
    let (left, result) = header.split_once(" -> ").ok_or(error::unsupported)?;
    let result = result.strip_suffix(':').ok_or(error::syntax)?;
    let mut function = function::empty();
    function.return_kind = if result == "void" {
        None
    } else {
        Some(value_kind(result, profile, syntax, records, enumerations)?)
    };
    // Fixed exact type codes preserve i32/i64 and each nominal record/enum identity.
    // Arity is compared separately so unused parameter bytes cannot alias types.
    function.signature_types[maximum_parameters] =
        signature_type_code(result, profile, syntax, records, enumerations)?;
    let (name, arguments) = if let Some((name, rest)) = left.split_once('(') {
        (name, Some(rest.strip_suffix(')').ok_or(error::syntax)?))
    } else {
        (left, None)
    };
    if profile.class_dispatch_forms() && name.contains("::") {
        record_identifier(name)?;
    } else {
        identifier(name)?;
    }
    if builtin(name).is_some() {
        return Err(error::unsupported);
    }
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    if syntax.setup_completion() && name == setup_response::clock_wrapper_name {
        return Err(error::unsupported);
    }
    function.name = name;
    #[cfg(not(target_os = "none"))]
    let specialized_meter = if syntax.bundled_contracts() {
        bundled_contracts::specialized_receiver_name(name)
    } else {
        None
    };
    #[cfg(not(target_os = "none"))]
    let telemetry_receiver = if syntax.telemetry_relay() {
        name.strip_prefix("envelope__caption__")
            .map(|item| (item, "text"))
            .or_else(|| {
                name.strip_prefix("envelope__weighted_score__")
                    .map(|item| (item, "i64"))
            })
    } else {
        None
    };
    if let Some(arguments) = arguments.filter(|s| !s.is_empty()) {
        let mut type_depth = 0usize;
        for argument in arguments.split(|character| {
            if profile.choice_record_forms() {
                match character {
                    '<' if type_depth == 0
                        || syntax.sse_process_line()
                        || syntax.bundled_stdlib_map()
                        || syntax.setup_response() =>
                    {
                        type_depth += 1
                    }
                    '>' => type_depth = type_depth.saturating_sub(1),
                    _ => {}
                }
            }
            character == ',' && type_depth == 0
        }) {
            if function.parameter_count == maximum_parameters {
                return Err(error::limit);
            }
            let (name, parameter_type) = trim(argument).split_once(':').ok_or(error::syntax)?;
            let name = trim(name);
            identifier(name)?;
            if builtin(name).is_some()
                || function.parameter_names[..function.parameter_count].contains(&name)
            {
                return Err(error::unsupported);
            }
            function.parameter_names[function.parameter_count] = name;
            let parameter_type = trim(parameter_type);
            #[cfg(not(target_os = "none"))]
            if let Some(specialized_meter) = specialized_meter {
                if result != "i64" || name != "self" || function.parameter_count != 0 {
                    return Err(error::unsupported);
                }
                let layout = bundled_contracts::bind_receiver_layout(
                    specialized_meter,
                    parameter_type,
                    records,
                )?;
                function.parameters[0] = kind::record(layout);
                function.signature_types[0] = 6 + layout;
                function.parameter_count = 1;
                continue;
            }
            #[cfg(not(target_os = "none"))]
            if let Some((item, expected_result)) = telemetry_receiver {
                if result != expected_result || name != "self" || function.parameter_count != 0 {
                    return Err(error::unsupported);
                }
                let layout =
                    nested_records::bind_telemetry_receiver(item, parameter_type, records)?;
                function.parameters[0] = kind::record(layout);
                function.signature_types[0] = 6 + layout;
                function.parameter_count = 1;
                continue;
            }
            #[cfg(not(target_os = "none"))]
            if syntax.owned_memory()
                && let Some(nominal) = owned_memory_flow::reference_nominal(parameter_type)
            {
                record_identifier(nominal)?;
                let layout = records
                    .iter()
                    .position(|record| record.name == nominal)
                    .ok_or(error::unsupported)? as u8;
                function.parameters[function.parameter_count] = kind::record(layout);
                function.signature_types[function.parameter_count] =
                    owned_memory_flow::reference_signature(layout);
                function.parameter_count += 1;
                continue;
            }
            function.parameters[function.parameter_count] =
                value_kind(parameter_type, profile, syntax, records, enumerations)?;
            function.signature_types[function.parameter_count] =
                signature_type_code(parameter_type, profile, syntax, records, enumerations)?;
            function.parameter_count += 1;
        }
    }
    #[cfg(not(target_os = "none"))]
    if (specialized_meter.is_some() || telemetry_receiver.is_some())
        && function.parameter_count != 1
    {
        return Err(error::unsupported);
    }
    Ok(function)
}
fn signature_type_code(
    value: &str,
    profile: parse_profile,
    syntax: edition_syntax,
    records: &[record_layout<'_>],
    enumerations: &[enum_layout<'_>],
) -> Result<u8, error> {
    match value {
        "i32" => Ok(0),
        "i64" => Ok(signature_i64),
        "text" => Ok(2),
        "array<i64>" => Ok(3),
        "array<text>" => Ok(4),
        "void" => Ok(signature_void),
        // Keep all prior primitive, record and enum identities unchanged.
        "bool" => Ok(134),
        "u8" => Ok(135),
        "f64" => Ok(136),
        // The qualified binary slice admits a single exact nominal array identity.
        choice_records::sse_event_array if syntax.sse_feed() => Ok(137),
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        preference_response::sidebar::project_array if syntax.sidebar_preference() => Ok(138),
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        preference_response::conversation_save::array if syntax.conversation_save() => Ok(139),
        _ => {
            if let Some(index) = records.iter().position(|record| record.name == value) {
                Ok(6 + index as u8)
            } else {
                enum_signature_index(value, profile, syntax, enumerations)?
                    .map(|index| 6 + maximum_record_layouts as u8 + index as u8)
                    .ok_or(error::unsupported)
            }
        }
    }
}
fn enum_signature_index(
    name: &str,
    profile: parse_profile,
    syntax: edition_syntax,
    enumerations: &[enum_layout<'_>],
) -> Result<Option<usize>, error> {
    #[cfg(not(target_os = "none"))]
    if syntax.bundled_stdlib_map()
        && let Some(index) = enumerations.iter().position(|layout| {
            layout.name == name && bundled_stdlib_map::map_choice(layout).is_some()
        })
    {
        return Ok(Some(index));
    }
    let choice = if profile.choice_record_forms() {
        choice_records::signature(name, syntax)?
    } else {
        None
    };
    Ok(enumerations.iter().position(|layout| match choice {
        Some(choice) => layout.choice == Some(choice),
        None => layout.choice.is_none() && layout.name == name,
    }))
}
fn choice_payload_kind(
    value: Option<&str>,
    records: &[record_layout<'_>],
    enumerations: &[enum_layout<'_>],
    syntax: edition_syntax,
) -> Result<Option<kind>, error> {
    match value {
        None => Ok(None),
        Some("i64") => Ok(Some(kind::integer)),
        Some("text") => Ok(Some(kind::text)),
        Some("bool")
            if syntax.chat_json_decoder()
                || syntax.bundled_file_time()
                || syntax.setup_response() =>
        {
            Ok(Some(kind::boolean))
        }
        Some(choice_records::sse_option_signature) => {
            choice_option_kind(choice_records::sse_event, enumerations).map(Some)
        }
        Some(choice_records::value_option_signature)
            if syntax.chat_json_decoder() || syntax.setup_response() =>
        {
            choice_option_kind(choice_records::nildata_value, enumerations).map(Some)
        }
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        Some(choice_records::text_option_signature) if syntax.desktop_preference() => {
            choice_option_kind("text", enumerations).map(Some)
        }
        Some(choice_records::sse_event_array) if syntax.sse_feed() => {
            nominal_array_kind(choice_records::sse_event, records).map(Some)
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        Some(preference_response::sidebar::project_array) if syntax.sidebar_preference() => {
            nominal_array_kind(preference_response::sidebar::project_entry, records).map(Some)
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        Some(preference_response::conversation_save::array) if syntax.conversation_save() => {
            nominal_array_kind(preference_response::conversation_save::entry, records).map(Some)
        }
        Some(name) => records
            .iter()
            .position(|record| record.name == name)
            .map(|index| Some(kind::record(index as u8)))
            .ok_or(error::unsupported),
    }
}
fn choice_option_kind(element: &str, enumerations: &[enum_layout<'_>]) -> Result<kind, error> {
    enumerations
        .iter()
        .position(|layout| layout.choice == Some(choice_records::choice::option(element)))
        .map(|index| kind::enumeration(index as u8))
        .ok_or(error::unsupported)
}
fn nominal_array_kind(element: &str, records: &[record_layout<'_>]) -> Result<kind, error> {
    records
        .iter()
        .position(|record| record.name == element)
        .map(|index| kind::array_record(index as u8))
        .ok_or(error::unsupported)
}
fn enum_payload(value: &str) -> Result<bool, error> {
    match value {
        "void" => Ok(false),
        "i64" => Ok(true),
        _ => Err(error::unsupported),
    }
}
fn enum_arity(value: &str, payload: bool) -> Result<(), error> {
    let count = unsigned(value)?;
    if count > 1 {
        return Err(error::unsupported);
    }
    if count != usize::from(payload) {
        return Err(error::syntax);
    }
    Ok(())
}
fn record_identifier(value: &str) -> Result<(), error> {
    if value.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    for segment in value.split("::") {
        identifier(segment)?;
    }
    Ok(())
}
fn nominal_identifier(value: &str, profile: parse_profile) -> Result<&str, error> {
    if profile.nested_record_forms() {
        nested_records::identity(value)
    } else {
        record_identifier(value)?;
        Ok(value)
    }
}

fn record_nominal_identifier(
    value: &str,
    profile: parse_profile,
    syntax: edition_syntax,
) -> Result<&str, error> {
    #[cfg(target_os = "none")]
    let _ = syntax;
    #[cfg(not(target_os = "none"))]
    if syntax.bundled_stdlib_map()
        && let Some(base) = bundled_stdlib_map::nominal_base(value)?
    {
        return Ok(base);
    }
    #[cfg(not(target_os = "none"))]
    if syntax.bundled_contracts()
        && let Some(base) = bundled_contracts::concrete_envelope(value)?
    {
        return Ok(base);
    }
    #[cfg(not(target_os = "none"))]
    if syntax.telemetry_relay()
        && let Some((base, _)) = nested_records::telemetry_envelope(value)?
    {
        return Ok(base);
    }
    nominal_identifier(value, profile)
}
fn reserved_record_name(value: &str) -> bool {
    // Mirror the pinned loader's reserved nominal-name vocabulary. In
    // particular, bool has runtime primitive validation before schema lookup.
    [
        "void", "any", "anything", "bool", "boolean", "flag", "char", "text", "string", "str",
        "int", "float", "double", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32",
        "f64", "isize", "usize", "pointer", "array", "slice",
    ]
    .iter()
    .any(|reserved| value.eq_ignore_ascii_case(reserved))
}
fn string_constant(value: &str) -> Result<&str, error> {
    let escaped = value
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or(error::syntax)?;
    let mut chars = escaped.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Err(error::syntax),
            '\\' => match chars.next() {
                Some('"' | '\\' | 'n' | 'r' | 't' | 'v' | 'f' | 'b') => {}
                _ => return Err(error::unsupported),
            },
            ch if ch.is_control() => return Err(error::syntax),
            _ => {}
        }
    }
    Ok(escaped)
}
fn put16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}
fn put32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn put64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}
fn get16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}
fn get32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn get64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scalar_tests;

#[cfg(test)]
mod text_tests;

#[cfg(test)]
mod array_tests;

#[cfg(test)]
mod callable_tests;

#[cfg(test)]
mod record_tests;

#[cfg(test)]
mod globals_tests;

#[cfg(test)]
mod enums_tests;

#[cfg(test)]
mod source_debug_tests;

#[cfg(test)]
mod typed_scalars_tests;

#[cfg(test)]
mod nested_records_tests;

#[cfg(test)]
mod hygienic_locals_tests;

#[cfg(test)]
mod indexed_storage_tests;

#[cfg(test)]
mod boolean_control_tests;

#[cfg(test)]
mod cross_book_tests;

#[cfg(test)]
mod cross_language_tests;

#[cfg(test)]
mod class_twins_tests;

#[cfg(test)]
mod disjoint_classes_tests;

#[cfg(test)]
mod choice_records_tests;
