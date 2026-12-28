#![forbid(unsafe_code)]

//! The observer selects the naming call. Copy a bounded label from the
//! suspended caller under the same ticket that changes its allocation.

use super::*;
use crate::arch::x86_64::linux_loader_plan::android_read_window;
use crate::scheduler::prepared_scheduler_call_reply;

const width: usize = 16;

#[derive(Default, Eq, PartialEq)]
pub(super) enum event {
    #[default]
    empty,
    refused,
    installed([u8; width]),
    verified([u8; width], u64),
}

pub(super) fn reject(state: &mut runtime, result: u64) {
    if result != 1
        || state.android.name != event::empty
        || !state.execution.has_android_state_mapping()
        || state.execution.android_state_named()
        || state.boundaries[8].result_bits != state.boundaries[9].arguments[2]
        || state.boundaries[8].arguments[1] != state.boundaries[9].arguments[3]
    {
        fail("android_name_refusal");
    }
    state.android.name = event::refused;
}

pub(super) fn observe(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    prepared: &prepared_scheduler_call_reply<'_>,
    window: android_read_window,
    source: u64,
) -> [u8; width] {
    let mut bytes = [0; width];
    if !window.contains(source, width)
        || execution
            .copy_from_suspended_caller(
                prepared.tasks(),
                circles,
                prepared.scheduler(),
                prepared.authorization(),
                source,
                &mut bytes,
            )
            .is_err()
    {
        fail("android_name_read");
    }
    bytes
}

impl event {
    pub(super) fn ready(&self) -> bool {
        matches!(self, Self::refused)
    }

    pub(super) fn committed(&mut self, label: [u8; width]) {
        *self = Self::installed(label);
    }

    pub(super) fn checked(&mut self, fresh: [u8; width], sequence: u64) {
        let expected = if sequence == 11 {
            Self::installed(fresh)
        } else {
            Self::verified(fresh, sequence - 1)
        };
        if *self != expected {
            fail("android_name_readback");
        }
        *self = Self::verified(fresh, sequence);
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 9 {
            return *self == Self::empty && !state.execution.android_state_named();
        }
        matches!(self, Self::verified(_, through) if *through == state.raw_calls)
            && state.execution.android_state_named()
            && state.boundaries[9].result_bits == 0
            && state.boundaries[9].arguments[2] == state.boundaries[8].result_bits
            && state.boundaries[9].arguments[3] == state.boundaries[8].arguments[1]
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let event::verified(label, _) = &state.android.name else {
        fail("android_name_not_verified");
    };
    if state.execution.has_android_state_mapping() || state.execution.android_state_named() {
        fail("android_name_not_retired");
    }
    let call = &state.boundaries[9];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.vma_name_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":{},"name_address":{},"name_bytes":{},"rejected_result":1,"completion_rejections":1,"retired_sequence":{},"fs_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[2],
        call.arguments[3],
        call.arguments[4],
        label.len(),
        state.raw_calls,
        call.fs_base,
    );
    registration::emit_field(serial, "name_hex", label);
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[9][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[9][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[9]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[10],
    );
    let _ = writeln!(
        serial,
        r#","pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"stack_guard_verified":true}}"#
    );
}

// The linker initializes FS+0x28 between the name return and the next
// suspended call. Compare its source in the original writable image, not in
// either anonymous attachment. Never retain or emit the initialized word.
pub(super) fn verify_guard(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    tasks: &task_table,
    scheduler: &scheduler_table,
    call: &scheduler_call_authorization,
    original: &android_stack::witness,
    live: &mut android_stack::witness,
) {
    const source: u64 = 0x6019_d080;
    let (region, _) = execution
        .android_thread_region(call)
        .unwrap_or_else(|| fail("android_guard_owner"));
    let permissions = region.permissions();
    let mut guard = [0; 8];
    let valid = permissions.user
        && permissions.writable
        && !permissions.executable
        && region.extent().start() <= source
        && source + 8 <= region.extent().end()
        && execution
            .copy_from_suspended_caller(tasks, circles, scheduler, call, source, &mut guard)
            .is_ok()
        && original.guard_matches(live, &guard);
    random::erase(&mut guard);
    random::erase(&mut live.bytes[40..48]);
    if !valid || original.verify(live).is_err() {
        fail("android_guard_change");
    }
}
