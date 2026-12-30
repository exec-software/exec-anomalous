#![forbid(unsafe_code)]

//! The prepared reply may remove write permission only from the interpreter's
//! complete RELRO span. Compare the relocated bytes in private scratch space.
use super::*;
use crate::arch::x86_64::{
    linux_loader_reply::follows_mapping,
    owned_execution::android_mapping::relro::{base, bytes},
    user_copy::user_copy_error,
};
use crate::scheduler::prepared_scheduler_call_reply;

#[derive(Default, Eq, PartialEq)]
pub(super) enum event {
    #[default]
    empty,
    refused([u64; 4]),
    // The installation ticket stays fixed. Advance only the last checked ticket.
    active([u64; 4], [u64; 4]),
}

fn request_matches(state: &runtime) -> bool {
    let request = &state.boundaries[15];
    request.number == 10
        && request.arguments == [base, bytes, 1, 0, 0, 0]
        && state.execution.android_state_named()
        && state.execution.android_stack_named()
        && state.execution.has_android_stack_guard()
}

pub(super) fn reject(state: &mut runtime, result: u64) {
    if result != 1
        || state.android.relro != event::empty
        || !request_matches(state)
        || !altstack::can_advance(state)
        || state.execution.android_relro_ticket().is_some()
    {
        fail("android_relro_refusal");
    }
    let call = state.pending.as_ref().unwrap();
    for (i, page) in state.readonly_images.android_pages().enumerate() {
        let address = base + i as u64 * paging::page_size;
        if state
            .execution
            .preflight_to_suspended_caller(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                call,
                address,
                page.len(),
            )
            .is_err()
            || state
                .execution
                .copy_from_suspended_caller(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    call,
                    address,
                    page,
                )
                .is_err()
        {
            fail("android_relro_capture");
        }
    }
    if pending_fs(state) != state.fs.after {
        fail("android_relro_pending");
    }
    state.android.relro = event::refused(call.correlation_words());
}

pub(super) struct inspection<'a> {
    pub(super) images: &'a mut relro::images,
    pub(super) scratch: &'a mut [u8; 4096],
    pub(super) terminal: bool,
    pub(super) circles: &'a circle_table,
}

impl inspection<'_> {
    #[inline(never)]
    fn compare(
        &mut self,
        execution: &mut owned_execution_group<3>,
        prepared: &prepared_scheduler_call_reply<'_>,
        readonly: bool,
    ) {
        let call = prepared.authorization();
        let tasks = prepared.tasks();
        let scheduler = prepared.scheduler();
        for (index, page) in self.images.android_pages().enumerate() {
            let address = base + index as u64 * paging::page_size;
            let equal = execution
                .copy_from_suspended_caller(
                    tasks,
                    self.circles,
                    scheduler,
                    call,
                    address,
                    self.scratch,
                )
                .is_ok()
                && self.scratch[..] == *page;
            random::erase(self.scratch);
            // The immutable plan still says RW. After a reduction the verified
            // live translation must specifically deny a plan-authorized write.
            let write = execution.preflight_to_suspended_caller(
                tasks,
                self.circles,
                scheduler,
                call,
                address,
                page.len(),
            );
            let expected = if readonly {
                Err(user_copy_error::translation_mismatch)
            } else {
                Ok(())
            };
            if !equal || write != expected {
                fail("android_relro_preservation");
            }
        }
        // The next load starts after an unmapped gap. Check its first and
        // last pages independently of the existing registered word.
        for address in [0x6018_c000, 0x601a_8000] {
            execution
                .preflight_to_suspended_caller(
                    tasks,
                    self.circles,
                    scheduler,
                    call,
                    address,
                    self.scratch.len(),
                )
                .unwrap_or_else(|_| fail("android_relro_neighbour"));
        }
    }
}

pub(super) fn clear(images: &mut relro::images) {
    for page in images.android_pages() {
        random::erase(page);
    }
    random::erase(images.android_data.as_flattened_mut());
}

impl event {
    pub(super) fn ready(&self, state: &runtime) -> bool {
        *self == Self::refused(state.reply_correlations[15])
            && request_matches(state)
            && state.execution.android_relro_ticket().is_none()
    }

    pub(super) fn apply(
        &mut self,
        execution: &mut owned_execution_group<3>,
        prepared: &prepared_scheduler_call_reply<'_>,
        mut check: inspection<'_>,
        request: Option<[u64; 3]>,
    ) {
        let ticket = prepared.authorization().correlation_words();
        match (core::mem::take(self), request) {
            (Self::refused(original), Some(range)) if original == ticket => {
                check.compare(execution, prepared, false);
                memory::with_frame_allocator(|allocator| {
                    execution.protect_android_image(
                        allocator,
                        check.circles,
                        prepared,
                        range,
                        None,
                    );
                })
                .unwrap_or_else(|e| fail(e.reason()));
                check.compare(execution, prepared, true);
                *self = Self::active(ticket, ticket);
            }
            (Self::active(original, last), None) => {
                if !follows_mapping(last, ticket, 1)
                    || execution.android_relro_ticket() != Some(original)
                {
                    fail("android_relro_successor");
                }
                check.compare(execution, prepared, true);
                if check.terminal {
                    clear(check.images);
                }
                *self = Self::active(original, ticket);
            }
            _ => fail("android_relro_phase"),
        }
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 15 {
            return *self == Self::empty && state.execution.android_relro_ticket().is_none();
        }
        *self
            == Self::active(
                state.reply_correlations[15],
                state.reply_correlations[state.raw_calls as usize - 1],
            )
            && state.execution.android_relro_ticket() == Some(state.reply_correlations[15])
            && state.boundaries[15].result_bits == 0
            && request_matches(state)
            && state.mapping_readback.iter().all(|byte| *byte == 0)
            && state.readonly_images.android_cleared()
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port, index: usize) {
    if !matches!(state.android.relro, event::active(first, last) if first != last)
        || state.execution.has_android_mapping()
        || state.execution.android_globals().is_some()
        || state.execution.android_relro_ticket().is_some()
    {
        fail("android_relro_not_retired");
    }
    let call = &state.boundaries[index];
    let (event, field, pages, extra) = if index == 15 {
        ("relro_reply", "protected_pages", 10, "")
    } else {
        (
            "globals_reply",
            "affected_pages",
            4,
            r#","relro_preserved":true"#,
        )
    };
    let denied = call.arguments[2] == 1;
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.{event}","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":{},"protection":{},"{field}":{pages},"rejected_result":1,"completion_rejections":1,"retired_sequence":{},"fs_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[0],
        call.arguments[1],
        call.arguments[2],
        state.raw_calls,
        call.fs_base,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    for (key, words) in ["frame_before_hex", "frame_after_hex"]
        .into_iter()
        .zip(&state.reply_frames[index])
    {
        relro::emit_words(serial, key, &projection::frame(words, call.sequence));
    }
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[index]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[index + 1],
    );
    let _ = writeln!(
        serial,
        r#","argument_count":3,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"contents_preserved":true,"write_denied":{denied},"adjacent_writable":true,"names_preserved":true,"registration_preserved":true,"guard_preserved":true,"permissions_restored":true,"resources_restored":true{extra}}}"#
    );
}
