#![forbid(unsafe_code)]

//! Protect the leading pages of the third allocation. The running veil has
//! no address-selection operation. It acknowledges the suspended request.
use super::*;
use crate::arch::x86_64::{
    owned_execution::android_mapping::{stack_guard_length, stack_length},
    user_copy::user_copy_error,
};
use crate::scheduler::prepared_scheduler_call_reply;

#[derive(Default)]
pub(super) enum event {
    #[default]
    empty,
    refused([u64; 4]),
    verified([u64; 4], [u64; 4]),
}

fn matches_stack(state: &runtime) -> bool {
    let base = state.boundaries[11].result_bits;
    state.execution.has_android_stack_mapping()
        && state.execution.android_state_named()
        && state.boundaries[12].arguments == [base, stack_guard_length, 0, 0, 0, 0]
}

pub(super) fn reject(state: &mut runtime, result: u64) {
    if result != 1
        || !matches!(state.android.guard, event::empty)
        || !matches_stack(state)
        || state.execution.has_android_stack_guard()
    {
        fail("android_guard_refusal");
    }
    state.android.guard = event::refused(state.pending.as_ref().unwrap().correlation_words());
}

impl event {
    pub(super) fn ready(&self, state: &runtime) -> bool {
        matches!(self, Self::refused(ticket) if *ticket == state.reply_correlations[12])
            && matches_stack(state)
            && !state.execution.has_android_stack_guard()
    }

    // The successor owns a new ticket. Verify both directions of the actual
    // suspended-copy path and the seam without touching the caller's data.
    pub(super) fn inspect(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        base: u64,
    ) {
        let (ticket, previous) = match *self {
            Self::refused(ticket) => (ticket, ticket),
            Self::verified(ticket, previous) => (ticket, previous),
            Self::empty => fail("android_guard_receipt"),
        };
        let tasks = prepared.tasks();
        let scheduler = prepared.scheduler();
        let call = prepared.authorization();
        if !execution.has_android_stack_guard()
            || !crate::arch::x86_64::linux_loader_reply::follows_mapping(
                previous,
                call.correlation_words(),
                1,
            )
        {
            fail("android_guard_successor");
        }
        let suffix = base + stack_guard_length;
        for address in (base..suffix)
            .step_by(paging::page_size as usize)
            .chain([suffix - 4])
        {
            let mut canary = [0xa5; 8];
            if execution.copy_from_suspended_caller(
                tasks,
                circles,
                scheduler,
                call,
                address,
                &mut canary,
            ) != Err(user_copy_error::permission_denied)
                || canary != [0xa5; 8]
                || execution.preflight_to_suspended_caller(
                    tasks,
                    circles,
                    scheduler,
                    call,
                    address,
                    canary.len(),
                ) != Err(user_copy_error::permission_denied)
            {
                fail("android_guard_access");
            }
        }
        for address in (suffix..base + stack_length).step_by(paging::page_size as usize) {
            let mut byte = [0];
            if execution
                .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut byte)
                .is_err()
                || execution
                    .preflight_to_suspended_caller(
                        tasks,
                        circles,
                        scheduler,
                        call,
                        address,
                        paging::page_size as usize,
                    )
                    .is_err()
            {
                fail("android_guard_suffix");
            }
        }
        *self = Self::verified(ticket, call.correlation_words());
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 12 {
            return matches!(self, Self::empty) && !state.execution.has_android_stack_guard();
        }
        matches!(self, Self::verified(ticket, latest) if *ticket == state.reply_correlations[12] && *latest == state.reply_correlations[state.raw_calls as usize - 1])
            && matches_stack(state)
            && state.execution.has_android_stack_guard()
            && state.boundaries[12].result_bits == 0
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.execution.has_android_stack_guard() || state.execution.has_android_stack_mapping() {
        fail("android_guard_not_retired");
    }
    let call = &state.boundaries[12];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.stack_guard_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":{},"protection":{},"protected_pages":{},"writable_pages":{},"rejected_result":1,"completion_rejections":1,"fs_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[0],
        call.arguments[1],
        call.arguments[2],
        stack_guard_length / paging::page_size,
        (stack_length - stack_guard_length) / paging::page_size,
        call.fs_base,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(
        serial,
        "frame_before_hex",
        &projection::frame(&state.reply_frames[12][0], 13),
    );
    relro::emit_words(
        serial,
        "frame_after_hex",
        &projection::frame(&state.reply_frames[12][1], 13),
    );
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[12]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[13],
    );
    let _ = writeln!(
        serial,
        r#","argument_count":3,"frame_projected":true,"pending_preserved":true,"guard_refused":true,"suffix_verified":true,"thread_mapping_preserved":true,"state_mapping_preserved":true,"nonexecutable":true,"resources_restored":true}}"#
    );
}
