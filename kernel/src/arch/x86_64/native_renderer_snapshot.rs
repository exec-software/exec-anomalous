//! Single-use snapshot transfers for the renderer read operations.

use super::*;
use anomalous_native_runtime::desktop_state_read_bytes as transfer_bytes;

#[cfg(feature = "native_renderer_sidebar_test")]
const _: () = assert!(transfer_bytes == anomalous_native_runtime::sidebar_state_read_bytes);
#[cfg(feature = "native_renderer_conversation_test")]
const _: () = assert!(transfer_bytes == anomalous_native_runtime::conversation_state_read_bytes);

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

pub(super) fn read(
    state: &mut program,
    frame: scheduler_frame,
    requested: route,
) -> Result<(u64, u64), u64> {
    let required = match requested {
        route::desktop => service::desktop_state_read,
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => service::sidebar_state_read,
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => service::conversation_state_read,
        _ => return Err(program_status::invalid),
    };
    authorize(state, frame, required)?;
    let scope = &mut state.completion;
    let seen = match requested {
        route::desktop => &mut scope.seen.desktop,
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => &mut scope.seen.sidebar,
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => &mut scope.seen.conversation,
        _ => return Err(program_status::invalid),
    };
    if scope.route != requested
        || frame.counter != 1
        || frame.data != transfer_bytes as u64
        || seen.attempts != 1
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
            transfer_bytes,
        )
        .map_err(|_| program_status::bad_address)?;

    // The package reader and this scoped read run serially through the
    // authenticated gate. Lend the existing kernel scratch only after
    // authorization and full-page destination preflight.
    let scratch = &mut state.edition_scratch;
    if scratch.iter().any(|byte| *byte != 0) {
        fail("renderer_snapshot_scratch");
    }
    let snapshot = match requested {
        route::desktop => linux_loader_source::desktop_snapshot(scratch),
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => linux_loader_source::sidebar_snapshot(scratch),
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => linux_loader_source::conversation_snapshot(scratch),
        _ => return Err(program_status::invalid),
    };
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
    copied.unwrap_or_else(|_| fail("renderer_snapshot_copy_after_preflight"));
    let length = snapshot.unwrap_or_else(|error| fail(error.as_str()));
    seen.bytes = length;
    seen.observed = true;
    Ok((1, length.unwrap_or(0) as u64))
}

pub(super) fn emit(serial: &mut serial_port, id: u64, index: usize, kind: &str, seen: observation) {
    let outcome = match (seen.observed, seen.bytes) {
        (false, _) => "unread",
        (true, None) => "absent",
        (true, Some(_)) => "present",
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.{kind}_state","level":"info","request_id":{id},"scenario":{index},"attempts":{},"outcome":"{outcome}","bytes":{},"source_reads":{}}}"#,
        seen.attempts,
        seen.bytes.unwrap_or(0),
        u64::from(seen.bytes.is_some()),
    );
}
