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
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => service::conversation_update,
        _ => return Err(program_status::invalid),
    };
    authorize(state, frame, required)?;
    let scope = &mut state.completion;
    let allowed = scope.route == requested;
    #[cfg(feature = "native_renderer_persistence_test")]
    let allowed = match (scope.route, requested) {
        (route::save, route::conversation) => scope.seen.proposal.attempts == 0,
        (route::save, route::save) => scope.seen.conversation.complete() && scope.proposal_len != 0,
        _ => allowed,
    };
    let seen = match requested {
        route::desktop => &mut scope.seen.desktop,
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => &mut scope.seen.sidebar,
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => &mut scope.seen.conversation,
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => &mut scope.seen.proposal,
        _ => return Err(program_status::invalid),
    };
    #[cfg(feature = "native_renderer_baseline_test")]
    let transfer_length = if requested.reads_conversation() {
        reply_capacity
    } else {
        transfer_bytes
    };
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    let transfer_length = transfer_bytes;
    if !allowed || frame.counter != 1 || frame.data != transfer_length as u64 || seen.attempts != 1
    {
        return Err(program_status::invalid);
    }
    if frame.source_index != scope.sector_page {
        return Err(program_status::bad_address);
    }
    for offset in (0..transfer_length).step_by(transfer_bytes) {
        state
            .execution
            .preflight_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                scope.sector_page + offset as u64,
                transfer_bytes,
            )
            .map_err(|_| program_status::bad_address)?;
    }

    // The package reader and this scoped read run serially through the
    // authenticated gate. Lend the existing kernel scratch only after
    // authorization and full-page destination preflight.
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    let scratch = &mut state.edition_scratch;
    #[cfg(feature = "native_renderer_baseline_test")]
    let scratch = {
        static mut transfer: [u8; reply_capacity] = [0; reply_capacity];
        // SAFETY: A single non-reentrant BSP gate owns this buffer from
        // preflight through scrub. No borrowed bytes survive the call.
        unsafe { &mut *ptr::addr_of_mut!(transfer) }
    };
    if scratch.iter().any(|byte| *byte != 0) {
        fail("renderer_snapshot_scratch");
    }
    fn first_page(bytes: &mut [u8]) -> &mut [u8; transfer_bytes] {
        (&mut bytes[..transfer_bytes]).try_into().unwrap()
    }
    let snapshot = match requested {
        route::desktop => linux_loader_source::desktop_snapshot(first_page(scratch)),
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => linux_loader_source::sidebar_snapshot(first_page(scratch)),
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => {
            let length = core::mem::take(&mut scope.proposal_len);
            scratch[..length].copy_from_slice(&scope.body[..length]);
            scrub(&mut scope.body[..length]);
            Ok(Some(length))
        }
        #[cfg(feature = "native_renderer_persistence_test")]
        route::conversation if scope.route == route::conversation && scope.proposal_len != 0 => {
            // In v5 this is the private, retired save candidate. The
            // ordinary profile-60 task sees no update grant or disk data.
            let length = core::mem::take(&mut scope.proposal_len);
            scratch[..length].copy_from_slice(&scope.body[..length]);
            scrub(&mut scope.body[..length]);
            Ok(Some(length))
        }
        #[cfg(feature = "native_renderer_persistence_test")]
        route::conversation if scope.format == reply_format::persistent => {
            // SAFETY: The only BSP has suspended the controller. The live,
            // authenticated task holds its sole device borrow until close.
            let disk = unsafe { scope.device.as_mut() }.ok_or(program_status::closed)?;
            let before = disk.counters().sectors_read;
            #[cfg(feature = "native_renderer_baseline_test")]
            use super::super::super::super::native_conversation_store as store;
            #[cfg(not(feature = "native_renderer_baseline_test"))]
            use super::super::super::super::native_conversation_store::load;
            #[cfg(not(feature = "native_renderer_baseline_test"))]
            let saved = load(disk, scratch).unwrap_or_else(|_| fail("conversation_recovery"));
            #[cfg(feature = "native_renderer_baseline_test")]
            let saved = match store::load_history(disk, scope.history_page, scratch) {
                Ok(saved) => saved,
                // Let the reader retire normally, but quarantine its empty
                // projection. A damaged page is never editable as a new page.
                Err(store::error::corrupt | store::error::invalid_size)
                    if scope.history_page != 0 && scope.route == route::conversation =>
                {
                    scope.seen.damaged_page = true;
                    None
                }
                Err(_) => fail("conversation_recovery"),
            };
            scope.seen.volume_reads = disk.counters().sectors_read - before;
            match saved {
                Some(length) => Ok(Some(length)),
                #[cfg(feature = "native_renderer_baseline_test")]
                None if scope.history_page != 0 => Ok(None),
                None => linux_loader_source::conversation_snapshot(first_page(scratch)),
            }
        }
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => linux_loader_source::conversation_snapshot(first_page(scratch)),
        _ => return Err(program_status::invalid),
    };
    let copied = if let Ok(Some(length)) = snapshot
        && length != 0
    {
        scratch[..length]
            .chunks(transfer_bytes)
            .enumerate()
            .try_for_each(|(page, bytes)| {
                state.execution.copy_to_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identity,
                    scope.sector_page + (page * transfer_bytes) as u64,
                    bytes,
                )
            })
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
