//! Private appearance-state provisioning and the profile 57 task read gate.

use super::*;
use anomalous_native_runtime::{
    appearance_bridge_launch, appearance_state_read_bytes, setup_bridge_launch,
};

pub(super) const edition_length: u64 = 23_459;
const edition_fnv: u64 = 0x78a8a55e9630707f;
const edition_name: &[u8] = b"opt/anomalous-renderer-appearance";
pub(super) const full_ceiling: u64 = 1 | (1 << 9);
pub(super) const denied_ceiling: u64 = 1;

pub(super) fn scenario(index: usize) -> scenario_profile {
    let mut selected = super::scenario(index);
    selected.granted_services = service::file_read | service::renderer_reply_write;
    if index != 0 {
        selected.granted_services |= service::appearance_state_read;
    }
    selected.edition_length = edition_length;
    selected.source_name = edition_name;
    selected.source_fnv = edition_fnv;
    selected.arguments = b"fuel=4096";
    selected
}

pub(super) fn supplied() -> bool {
    linux_loader_source::renderer_edition_supplied(edition_length, edition_name)
        .unwrap_or_else(|error| fail(error.as_str()))
}

pub(in super::super) enum startup_launch {
    setup(setup_bridge_launch),
    appearance(appearance_bridge_launch),
    #[cfg(feature = "native_renderer_desktop_test")]
    desktop(anomalous_native_runtime::desktop_bridge_launch),
    #[cfg(feature = "native_renderer_sidebar_test")]
    sidebar(anomalous_native_runtime::sidebar_bridge_launch),
    #[cfg(feature = "native_renderer_conversation_test")]
    conversation(anomalous_native_runtime::conversation_bridge_launch),
    #[cfg(feature = "native_renderer_persistence_test")]
    save(anomalous_native_runtime::conversation_update_launch),
}

impl startup_launch {
    pub(in super::super) fn granted_services(&self) -> u64 {
        match self {
            Self::setup(launch) => launch.granted_services(),
            Self::appearance(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_desktop_test")]
            Self::desktop(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_sidebar_test")]
            Self::sidebar(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_conversation_test")]
            Self::conversation(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_persistence_test")]
            Self::save(launch) => launch.granted_services(),
        }
    }

    pub(in super::super) fn encode(&self) -> [u8; program_startup_size] {
        match self {
            Self::setup(launch) => launch.encode(),
            Self::appearance(launch) => launch.encode(),
            #[cfg(feature = "native_renderer_desktop_test")]
            Self::desktop(launch) => launch.encode(),
            #[cfg(feature = "native_renderer_sidebar_test")]
            Self::sidebar(launch) => launch.encode(),
            #[cfg(feature = "native_renderer_conversation_test")]
            Self::conversation(launch) => launch.encode(),
            #[cfg(feature = "native_renderer_persistence_test")]
            Self::save(launch) => launch.encode(),
        }
    }
}

impl boot_context {
    // Leave unrelated grants intact so the base descriptor rejects them.
    pub(in super::super) fn route_grants(&self) -> u64 {
        match self.route {
            route::setup => service::setup_bridge,
            route::appearance => service::appearance_bridge,
            #[cfg(feature = "native_renderer_desktop_test")]
            route::desktop => service::desktop_bridge,
            #[cfg(feature = "native_renderer_sidebar_test")]
            route::sidebar => service::sidebar_bridge,
            #[cfg(feature = "native_renderer_conversation_test")]
            route::conversation => service::conversation_bridge,
            #[cfg(feature = "native_renderer_persistence_test")]
            route::save => service::conversation_update_bridge,
        }
    }

    pub(in super::super) fn launch(
        &self,
        descriptor: program_descriptor,
        selected: scenario_profile,
    ) -> startup_launch {
        match self.route {
            route::setup => startup_launch::setup(
                setup_bridge_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & setup_grants,
                )
                .unwrap_or_else(|_| fail("setup_bridge_descriptor")),
            ),
            route::appearance => startup_launch::appearance(
                appearance_bridge_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & service::appearance_bridge,
                )
                .unwrap_or_else(|_| fail("appearance_bridge_descriptor")),
            ),
            #[cfg(feature = "native_renderer_desktop_test")]
            route::desktop => startup_launch::desktop(
                anomalous_native_runtime::desktop_bridge_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & service::desktop_bridge,
                )
                .unwrap_or_else(|_| fail("desktop_bridge_descriptor")),
            ),
            #[cfg(feature = "native_renderer_sidebar_test")]
            route::sidebar => startup_launch::sidebar(
                anomalous_native_runtime::sidebar_bridge_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & service::sidebar_bridge,
                )
                .unwrap_or_else(|_| fail("sidebar_bridge_descriptor")),
            ),
            #[cfg(feature = "native_renderer_conversation_test")]
            route::conversation => startup_launch::conversation(
                anomalous_native_runtime::conversation_bridge_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & service::conversation_bridge,
                )
                .unwrap_or_else(|_| fail("conversation_bridge_descriptor")),
            ),
            #[cfg(feature = "native_renderer_persistence_test")]
            route::save => startup_launch::save(
                anomalous_native_runtime::conversation_update_launch::try_new(
                    descriptor,
                    selected.state_handle,
                    selected.granted_services & service::conversation_update_bridge,
                )
                .unwrap_or_else(|_| fail("conversation_update_bridge_descriptor")),
            ),
        }
    }

    pub(in super::super) fn matches_launch(
        &self,
        readback: &[u8; program_startup_size],
        expected: &[u8; program_startup_size],
    ) -> bool {
        match self.route {
            route::setup => {
                setup_bridge_launch::decode(readback).is_ok_and(|value| value.encode() == *expected)
            }
            route::appearance => appearance_bridge_launch::decode(readback)
                .is_ok_and(|value| value.encode() == *expected),
            #[cfg(feature = "native_renderer_desktop_test")]
            route::desktop => anomalous_native_runtime::desktop_bridge_launch::decode(readback)
                .is_ok_and(|value| value.encode() == *expected),
            #[cfg(feature = "native_renderer_sidebar_test")]
            route::sidebar => anomalous_native_runtime::sidebar_bridge_launch::decode(readback)
                .is_ok_and(|value| value.encode() == *expected),
            #[cfg(feature = "native_renderer_conversation_test")]
            route::conversation => {
                anomalous_native_runtime::conversation_bridge_launch::decode(readback)
                    .is_ok_and(|value| value.encode() == *expected)
            }
            #[cfg(feature = "native_renderer_persistence_test")]
            route::save => anomalous_native_runtime::conversation_update_launch::decode(readback)
                .is_ok_and(|value| value.encode() == *expected),
        }
    }
}

pub(super) struct snapshot {
    length: Option<usize>,
    bytes: [u8; linux_loader_source::appearance_snapshot_bytes],
}

impl snapshot {
    pub(super) fn capture() -> Self {
        let mut bytes = [0; linux_loader_source::appearance_snapshot_bytes];
        let length = linux_loader_source::appearance_snapshot(&mut bytes)
            .unwrap_or_else(|error| fail(error.as_str()));
        Self { length, bytes }
    }

    pub(super) fn clear(&mut self) {
        scrub(&mut self.bytes);
        self.length = None;
    }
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
}

pub(super) fn read(state: &mut program, frame: scheduler_frame) -> Result<(u64, u64), u64> {
    authorize(state, frame, service::appearance_state_read)?;
    let scope = &mut state.completion;
    if scope.route != route::appearance
        || frame.counter != 1
        || frame.data != appearance_state_read_bytes as u64
        || scope.seen.appearance.attempts != 1
    {
        return Err(program_status::invalid);
    }
    if frame.source_index != scope.sector_page {
        return Err(program_status::bad_address);
    }
    let snapshot = scope
        .appearance
        .as_ref()
        .ok_or(program_status::unavailable)?;
    state
        .execution
        .preflight_to_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identity,
            scope.sector_page,
            appearance_state_read_bytes,
        )
        .map_err(|_| program_status::bad_address)?;
    if let Some(length) = snapshot.length {
        state
            .execution
            .copy_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                scope.sector_page,
                &snapshot.bytes[..length],
            )
            .unwrap_or_else(|_| fail("appearance_snapshot_copy_after_preflight"));
    }
    scope.seen.appearance.bytes = snapshot.length;
    scope.seen.appearance.observed = true;
    Ok((1, snapshot.length.unwrap_or(0) as u64))
}

pub(super) fn absent(state: &program) -> bool {
    state.completion.seen.appearance.observed && state.completion.seen.appearance.bytes.is_none()
}

pub(super) fn emit(serial: &mut serial_port, id: u64, index: usize, seen: observation) {
    let outcome = match (seen.observed, seen.bytes) {
        (false, _) => "unread",
        (true, None) => "absent",
        (true, Some(_)) => "present",
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.appearance_state","level":"info","request_id":{id},"scenario":{index},"attempts":{},"outcome":"{outcome}","bytes":{},"source_reads":{}}}"#,
        seen.attempts,
        seen.bytes.unwrap_or(0),
        u64::from(seen.bytes.is_some()),
    );
}
