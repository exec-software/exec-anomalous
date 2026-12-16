//! Profile 58 provisioning and the task-scoped desktop snapshot gate.

use super::*;
use anomalous_native_runtime::execution_report::desktop_fuel;

const edition_length: u64 = 176_577;
const edition_fnv: u64 = 0xac1a7805f04aa521;
const edition_name: &[u8] = b"opt/anomalous-renderer-desktop";
pub(super) const full_ceiling: u64 = 1 | (1 << 10);
pub(super) const denied_ceiling: u64 = 1;

pub(super) fn scenario(index: usize) -> scenario_profile {
    let mut selected = super::scenario(index);
    selected.granted_services = service::file_read | service::renderer_reply_write;
    if index != 0 {
        selected.granted_services |= service::desktop_state_read;
    }
    selected.edition_length = edition_length;
    selected.source_name = edition_name;
    selected.source_fnv = edition_fnv;
    selected.arguments = b"fuel=65536";
    selected
}

pub(super) fn supplied() -> bool {
    linux_loader_source::renderer_edition_supplied(edition_length, edition_name)
        .unwrap_or_else(|error| fail(error.as_str()))
}

pub(super) fn validate_failure(value: &report<'_>, seen: &snapshot::observation) -> bool {
    seen.complete()
        && value.status() == status::execution_refused
        && match value.reason() {
            reason::instruction_limit => value.instructions() == desktop_fuel,
            reason::output_limit => (1..=desktop_fuel).contains(&value.instructions()),
            _ => false,
        }
        && value.result().is_none()
}
