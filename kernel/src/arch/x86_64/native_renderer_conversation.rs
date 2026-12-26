//! Profile 60 provisioning and the task-scoped conversation snapshot gate.

use super::*;
use anomalous_native_runtime::execution_report::conversation_fuel;

const edition_length: u64 = 53_521;
const edition_fnv: u64 = 0x9bd842ad34bd774d;
const edition_name: &[u8] = b"opt/anomalous-renderer-conversation";
pub(super) const full_ceiling: u64 = 1 | (1 << 12);
pub(super) const denied_ceiling: u64 = 1;

pub(super) fn scenario(index: usize) -> scenario_profile {
    let mut selected = super::scenario(index);
    selected.granted_services = service::file_read | service::renderer_reply_write;
    if index != 0 {
        selected.granted_services |= service::conversation_state_read;
    }
    selected.edition_length = edition_length;
    selected.source_name = edition_name;
    selected.source_fnv = edition_fnv;
    selected.arguments = renderer_bridge::conversation_arguments;
    selected
}

pub(super) fn supplied() -> bool {
    linux_loader_source::renderer_edition_supplied(edition_length, edition_name)
        .unwrap_or_else(|error| fail(error.as_str()))
}

pub(super) fn validate_failure(value: &report<'_>, seen: &snapshot::observation) -> bool {
    seen.complete()
        && match value.status() {
            status::returned => matches!(value.result(), Some(42 | 43)),
            status::execution_refused => match value.reason() {
                #[cfg(feature = "native_renderer_baseline_test")]
                reason::output_policy
                | reason::nildata_limit
                | reason::text_limit
                | reason::array_limit
                | reason::record_limit => (1..=conversation_fuel).contains(&value.instructions()),
                reason::instruction_limit => value.instructions() == conversation_fuel,
                reason::output_limit => (1..=conversation_fuel).contains(&value.instructions()),
                _ => false,
            },
            _ => false,
        }
}
