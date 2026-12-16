//! Profile 58 provisioning and the task-scoped desktop snapshot gate.

use super::*;
use anomalous_native_runtime::{desktop_state_read_bytes, execution_report::desktop_fuel};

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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct observation {
    pub(super) attempts: u64,
    bytes: Option<usize>,
    observed: bool,
}

impl observation {
    pub(super) fn complete(self) -> bool {
        self.attempts == 1 && self.observed
    }

    pub(super) fn absent(self) -> bool {
        self.observed && self.bytes.is_none()
    }
}

pub(super) fn read(state: &mut program, frame: scheduler_frame) -> Result<(u64, u64), u64> {
    authorize(state, frame, service::desktop_state_read)?;
    let scope = &mut state.completion;
    if scope.route != route::desktop
        || frame.counter != 1
        || frame.data != desktop_state_read_bytes as u64
        || scope.seen.desktop.attempts != 1
    {
        return Err(program_status::invalid);
    }
    if frame.source_index != scope.sector_page {
        return Err(program_status::bad_address);
    }
    state
        .execution
        .preflight_to_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identity,
            scope.sector_page,
            desktop_state_read_bytes,
        )
        .map_err(|_| program_status::bad_address)?;

    // The package reader and this scoped read run serially through the
    // authenticated gate. Lend the existing kernel scratch only after
    // authorization and full-page destination preflight.
    let scratch = &mut state.edition_scratch;
    if scratch.iter().any(|byte| *byte != 0) {
        fail("desktop_snapshot_scratch");
    }
    let snapshot = linux_loader_source::desktop_snapshot(scratch);
    let copied = if let Ok(Some(length)) = snapshot
        && length != 0
    {
        state.execution.copy_to_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identity,
            scope.sector_page,
            &scratch[..length],
        )
    } else {
        Ok(())
    };
    scrub(scratch);
    copied.unwrap_or_else(|_| fail("desktop_snapshot_copy_after_preflight"));
    let length = snapshot.unwrap_or_else(|error| fail(error.as_str()));
    scope.seen.desktop.bytes = length;
    scope.seen.desktop.observed = true;
    Ok((1, length.unwrap_or(0) as u64))
}

pub(super) fn emit(serial: &mut serial_port, id: u64, index: usize, seen: observation) {
    let outcome = match (seen.observed, seen.bytes) {
        (false, _) => "unread",
        (true, None) => "absent",
        (true, Some(_)) => "present",
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.desktop_state","level":"info","request_id":{id},"scenario":{index},"attempts":{},"outcome":"{outcome}","bytes":{},"source_reads":{}}}"#,
        seen.attempts,
        seen.bytes.unwrap_or(0),
        u64::from(seen.bytes.is_some()),
    );
}

pub(super) fn validate_failure(value: &report<'_>, seen: &observation) -> bool {
    seen.complete()
        && value.status() == status::execution_refused
        && match value.reason() {
            reason::instruction_limit => value.instructions() == desktop_fuel,
            reason::output_limit => (1..=desktop_fuel).contains(&value.instructions()),
            _ => false,
        }
        && value.result().is_none()
}
