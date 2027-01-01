#![forbid(unsafe_code)]

//! The observer selects the naming call. Copy a bounded label from the
//! suspended caller under the same ticket that changes its allocation.

use super::*;
use crate::arch::x86_64::linux_loader_plan::android_read_window;
use crate::scheduler::prepared_scheduler_call_reply;

const width: usize = 16;

#[derive(Default, Eq, PartialEq)]
pub(super) enum event<const size: usize = width> {
    #[default]
    empty,
    refused([u64; 4]),
    installed([u8; size]),
    verified([u8; size], u64),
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
    state.android.name = event::refused(state.reply_correlations[9]);
}

pub(super) fn reject_stack(state: &mut runtime, result: u64) {
    if result != 1
        || state.android.stack_name != event::empty
        || !state.execution.android_state_named()
        || state.execution.android_stack_named()
        || !altstack::can_advance(state)
    {
        fail("android_stack_name_refusal");
    }
    state.android.stack_name = event::refused(state.reply_correlations[14]);
}

pub(super) fn reject_allocator(state: &mut runtime, result: u64) {
    let call = &state.boundaries[23];
    let allocation = &state.boundaries[22];
    if result != 1
        || state.android.allocator_name != event::empty
        || !state.execution.has_android_allocator_page()
        || state.execution.android_allocator_named()
        || !state.execution.android_bss_named()
        || !state.execution.android_stack_named()
        || !state.execution.android_state_named()
        || !altstack::can_advance(state)
        || !bss::globals_qualified(state)
        || call.number != 157
        || call.arguments[2..4] != [allocation.result_bits, allocation.arguments[1]]
    {
        fail("android_allocator_name_refusal");
    }
    state.android.allocator_name = event::refused(state.reply_correlations[23]);
}

pub(super) fn observe<const size: usize>(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    prepared: &prepared_scheduler_call_reply<'_>,
    window: android_read_window,
    source: u64,
) -> [u8; size] {
    let mut bytes = [0; size];
    if !window.contains(source, size)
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

impl<const size: usize> event<size> {
    pub(super) fn ready(&self, ticket: [u64; 4]) -> bool {
        *self == Self::refused(ticket)
    }

    pub(super) fn committed(&mut self, label: [u8; size]) {
        *self = Self::installed(label);
    }

    pub(super) fn checked(&mut self, fresh: [u8; size], sequence: u64, installation: u64) {
        let expected = if sequence == installation + 1 {
            Self::installed(fresh)
        } else {
            Self::verified(fresh, sequence - 1)
        };
        if *self != expected {
            fail("android_name_readback");
        }
        *self = Self::verified(fresh, sequence);
    }

    fn qualified(&self, state: &runtime, installation: usize, named: bool) -> bool {
        if state.raw_calls <= installation as u64 {
            return *self == Self::empty && !named;
        }
        matches!(self, Self::verified(_, through) if *through == state.raw_calls)
            && named
            && state.boundaries[installation - 1].result_bits == 0
    }
}

pub(super) fn qualified(state: &runtime) -> bool {
    state
        .android
        .name
        .qualified(state, 10, state.execution.android_state_named())
        && (state.scenario < 9
            || (state.boundaries[9].arguments[2] == state.boundaries[8].result_bits
                && state.boundaries[9].arguments[3] == state.boundaries[8].arguments[1]))
        && state
            .android
            .stack_name
            .qualified(state, 15, state.execution.android_stack_named())
        && state
            .android
            .bss_name
            .qualified(state, 17, state.execution.android_bss_named())
        && state.android.allocator_name.qualified(
            state,
            24,
            state.execution.android_allocator_named(),
        )
}

#[derive(Clone, Copy)]
pub(super) enum kind {
    random_state,
    stack,
    bss,
    allocator,
}

impl<const size: usize> event<size> {
    fn retired(&self, live: bool) -> &[u8] {
        match self {
            Self::verified(label, _) if !live => label,
            _ => fail("android_name_not_retired"),
        }
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port, which: kind) {
    let (index, kind, label) = match which {
        kind::random_state => (
            9,
            "vma_name_reply",
            state.android.name.retired(
                state.execution.has_android_state_mapping()
                    || state.execution.android_state_named(),
            ),
        ),
        kind::stack => (
            14,
            "stack_name_reply",
            state.android.stack_name.retired(
                state.execution.has_android_stack_mapping()
                    || state.execution.android_stack_named(),
            ),
        ),
        kind::allocator => (
            23,
            "allocator_name_reply",
            state.android.allocator_name.retired(
                state.execution.has_android_allocator_page()
                    || state.execution.android_allocator_named(),
            ),
        ),
        kind::bss => (
            16,
            "bss_name_reply",
            state.android.bss_name.retired(
                state.execution.has_android_mapping() || state.execution.android_bss_named(),
            ),
        ),
    };
    let call = &state.boundaries[index];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.{kind}","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":{},"name_address":{},"name_bytes":{},"rejected_result":1,"completion_rejections":1,"retired_sequence":{},"fs_base":{}"#,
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
    for (key, words) in ["frame_before_hex", "frame_after_hex"]
        .into_iter()
        .zip(&state.reply_frames[index])
    {
        if !matches!(which, kind::random_state) {
            relro::emit_words(serial, key, &projection::frame(words, call.sequence));
        } else {
            relro::emit_words(serial, key, words);
        }
    }
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[index]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[index + 1],
    );
    if matches!(which, kind::allocator) {
        let _ = writeln!(
            serial,
            r#","argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"stack_name_preserved":true,"bss_name_preserved":true,"relro_preserved":true,"globals_preserved":true,"resources_restored":true}}"#
        );
        return;
    }
    if matches!(which, kind::bss) {
        let _ = writeln!(
            serial,
            r#","argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"stack_name_preserved":true,"relro_preserved":true,"initialized_page_excluded":true,"contents_preserved":true,"adjacent_writable":true,"resources_restored":true}}"#
        );
        return;
    }
    if matches!(which, kind::stack) {
        let _ = writeln!(
            serial,
            r#","argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"resources_restored":true}}"#
        );
        return;
    }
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
