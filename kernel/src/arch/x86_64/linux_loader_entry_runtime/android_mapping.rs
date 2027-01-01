//! Native operation 35 from the fourth launch onward. Only the observer recognizes
//! the foreign syscall. The supervisor chooses each placement, checks the live
//! owners and holds the sealed successor.
use super::*;
use crate::arch::x86_64::owned_execution::android_mapping::{
    allocator_start, length, proposal, stack_length, state_length,
};
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::anonymous_mapping::anonymous_mapping_call;

#[derive(Default, Eq, PartialEq)]
pub(super) struct receipt {
    staged: Option<proposal>,
    attempts: u64,
    refusals: u64,
    rejected_base: Option<u64>,
    rejected_length: u64,
    inspected: bool,
    pointers: Option<[u64; 2]>,
}

impl observation {
    pub(in super::super) fn mapping_pending(&self) -> bool {
        self.mapping.staged.is_some()
            || self.state_mapping.staged.is_some()
            || self.stack_mapping.staged.is_some()
            || self.allocator_mapping.staged.is_some()
    }
}

fn placement(state: &runtime) -> proposal {
    let before = memory::with_frame_allocator(|allocator| allocator.accounting())
        .unwrap_or_else(|e| fail(e.reason()));
    let has_state = matches!(state.sequence, 12 | 23);
    let has_stack = state.sequence == 23;
    if state.execution.has_android_mapping() != matches!(state.sequence, 9 | 12 | 23)
        || state.execution.has_android_state_mapping() != has_state
        || state.execution.android_state_named() != has_state
        || state.execution.has_android_stack_mapping() != has_stack
        || state.execution.has_android_allocator_page()
        || (has_stack
            && (!state.execution.has_android_stack_guard()
                || !state.execution.android_stack_named()
                || !state.execution.android_bss_named()
                || !bss::globals_qualified(state)))
        || before
            != state
                .execution
                .android_mapping_baseline(state.allocator_live_accounting)
        || !state.fs.update.storage_is_cleared()
        || state.file_binding.is_some()
        || state.file_source.is_some()
        || pending_fs(state) != state.android.stack.unwrap().base
    {
        fail("android_mapping_pending");
    }
    state
        .execution
        .propose_android_mapping(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.pending.as_ref().unwrap(),
            before,
        )
        .0
}

pub(in super::super) fn stage_mapping(
    state: &mut runtime,
    value: scheduler_frame,
) -> (u64, u64, u64) {
    let request = anonymous_mapping_call::decode(
        state.sequence,
        [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ],
    )
    .unwrap_or_else(|_| fail("android_mapping_registers"));
    let proposed = placement(state);
    let (event, control) = match state.sequence {
        4 => (&mut state.android.mapping, 8192),
        9 => (&mut state.android.state_mapping, paging::page_size),
        12 => (&mut state.android.stack_mapping, 4 * paging::page_size),
        23 => (&mut state.android.allocator_mapping, 2 * paging::page_size),
        _ => fail("android_mapping_sequence"),
    };
    let old = event.staged;
    let refused = request.byte_length() != proposed.requested || old.is_some();
    if proposed.requested != state.boundaries[state.sequence as usize - 1].arguments[1] {
        fail("android_mapping_length");
    }
    event.attempts += 1;
    match (event.attempts, old, refused) {
        (1, None, true) if request.byte_length() == control => event.rejected_length = control,
        (2, None, false) => event.staged = Some(proposed),
        (3, Some(saved), true)
            if saved == proposed && request.byte_length() == proposed.requested => {}
        _ => fail("android_mapping_order"),
    }
    if refused {
        event.refusals += 1;
        if event.staged != old || placement(state) != proposed {
            fail("android_mapping_refusal_effect");
        }
        return (native_status::invalid as u64, 0, 0);
    }
    (0, proposed.address, request.rounded_byte_length())
}

pub(super) fn reject_base(state: &mut runtime, result: u64) {
    let proposed = placement(state);
    let (event, wrong_base) = match state.sequence {
        4 => (
            &mut state.android.mapping,
            proposed.address + paging::page_size,
        ),
        9 => (
            &mut state.android.state_mapping,
            state.boundaries[3].result_bits,
        ),
        12 => (
            &mut state.android.stack_mapping,
            state.boundaries[8].result_bits,
        ),
        23 => (
            &mut state.android.allocator_mapping,
            state.boundaries[11].result_bits,
        ),
        _ => fail("android_mapping_rejection_sequence"),
    };
    if event.staged != Some(proposed)
        || event.refusals != 2
        || event.rejected_base.is_some()
        || result == proposed.address
        || result != wrong_base
    {
        fail("android_mapping_rejection");
    }
    event.rejected_base = Some(result);
}

impl receipt {
    pub(super) fn matches(&self, result: u64) -> bool {
        self.staged.is_some_and(|s| s.address == result)
    }

    pub(super) fn ready(&self) -> bool {
        self.attempts == 3 && self.refusals == 2 && self.rejected_base.is_some()
    }

    pub(super) fn take(&mut self) -> proposal {
        self.staged
            .take()
            .unwrap_or_else(|| fail("android_mapping_missing"))
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 3 {
            return self == &Self::default() && !state.execution.has_android_mapping();
        }
        let base = state.boundaries[3].result_bits;
        self.ready()
            && self.staged.is_none()
            && state.execution.has_android_mapping()
            && self.rejected_base == Some(base + paging::page_size)
            && self.pointers == Some([base; 2])
            && self.rejected_length == 8192
            && self.inspected
    }

    pub(super) fn state_qualified(&self, state: &runtime) -> bool {
        if state.scenario < 8 {
            return self == &Self::default() && !state.execution.has_android_state_mapping();
        }
        self.ready()
            && self.staged.is_none()
            && self.inspected
            && state.execution.has_android_state_mapping()
            && self.rejected_base == Some(state.boundaries[3].result_bits)
            && self.rejected_length == paging::page_size
            && state.boundaries[8].arguments[1] == state_length
    }

    pub(super) fn stack_qualified(&self, state: &runtime) -> bool {
        if state.scenario < 11 {
            return self == &Self::default() && !state.execution.has_android_stack_mapping();
        }
        self.ready()
            && self.staged.is_none()
            && self.inspected
            && state.execution.has_android_stack_mapping()
            && self.rejected_base == Some(state.boundaries[8].result_bits)
            && self.rejected_length == 4 * paging::page_size
            && state.boundaries[11].arguments[1] == stack_length
            && state.boundaries[12].arguments[0] == state.boundaries[11].result_bits
    }

    pub(super) fn allocator_qualified(&self, state: &runtime) -> bool {
        if state.scenario < 19 {
            return self == &Self::default() && !state.execution.has_android_allocator_page();
        }
        let allocation = &state.boundaries[22];
        let name = &state.boundaries[23];
        self.ready()
            && self.staged.is_none()
            && self.inspected
            && state.execution.has_android_allocator_page()
            && self.rejected_base == Some(state.boundaries[11].result_bits)
            && self.rejected_length == 2 * paging::page_size
            && allocation.number == 9
            && allocation.arguments[1] == paging::page_size
            && allocation.result_bits == allocator_start
            && name.number == 157
            && name.arguments[2] == allocation.result_bits
            && name.arguments[3] == allocation.arguments[1]
            && (state.scenario < 20 || {
                let next = &state.boundaries[24];
                next.number == allocation.number
                    && next.arguments == allocation.arguments
                    && next.result_bits == 0
            })
    }

    pub(super) fn inspect_allocator(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        base: u64,
    ) {
        if base != allocator_start
            || !execution.has_android_allocator_page()
            || !execution.has_android_stack_guard()
            || self.staged.is_some()
            || self.inspected != execution.android_allocator_named()
        {
            fail("android_allocator_successor");
        }
        inspect_extent(execution, circles, prepared, base, paging::page_size);
        self.inspected = true;
    }

    pub(super) fn inspect_stack(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        base: u64,
    ) {
        if !execution.has_android_stack_mapping()
            || !execution.android_state_named()
            || self.staged.is_some()
            || self.inspected
        {
            fail("android_stack_successor");
        }
        inspect_extent(execution, circles, prepared, base, stack_length);
        self.inspected = true;
    }

    pub(super) fn inspect_state(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        base: u64,
    ) {
        if !execution.has_android_state_mapping()
            || self.staged.is_some()
            || self.inspected != execution.android_state_named()
        {
            fail("android_state_successor");
        }
        inspect_extent(execution, circles, prepared, base, paging::page_size);
        self.inspected = true;
    }

    pub(super) fn inspect(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        stack: &android_stack::witness,
        base: u64,
    ) {
        if !execution.has_android_mapping()
            || self.staged.is_some()
            || self.pointers.is_some_and(|words| words != [base; 2])
        {
            fail("android_mapping_successor");
        }
        let tasks = prepared.tasks();
        let scheduler = prepared.scheduler();
        let call = prepared.authorization();
        inspect_extent(execution, circles, prepared, base, length);
        let mut read = |address| {
            let mut bytes = [0; 8];
            execution
                .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut bytes)
                .unwrap_or_else(|_| fail("android_mapping_readback"));
            u64::from_le_bytes(bytes)
        };
        for seam in [base + paging::page_size, base + 2 * paging::page_size] {
            if read(seam - 4) != 0 {
                fail("android_mapping_seam");
            }
        }
        // Fixed fixture observations only. Neither sampled word determines
        // placement, supplies a dereference address or authorizes a reply.
        let pointers = [
            read(stack.base + stack.bytes.len() as u64),
            read(0x6019_d380),
        ];
        if pointers != [base; 2] {
            fail("android_mapping_pointer_change");
        }
        self.pointers = Some(pointers);
        self.inspected = true;
    }
}

// Check the complete page-rounded allocation. Neither guard-crossing
// read may change even the prefix of its destination.
fn inspect_extent(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    prepared: &prepared_scheduler_call_reply<'_>,
    base: u64,
    extent: u64,
) {
    let tasks = prepared.tasks();
    let scheduler = prepared.scheduler();
    let call = prepared.authorization();
    for address in (base..base + extent).step_by(paging::page_size as usize) {
        execution
            .preflight_to_suspended_caller(
                tasks,
                circles,
                scheduler,
                call,
                address,
                paging::page_size as usize,
            )
            .unwrap_or_else(|_| fail("android_mapping_writable"));
    }
    for address in [base - 4, base + extent - 4] {
        let mut canary = [0xa5; 8];
        if execution
            .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut canary)
            .is_ok()
            || canary != [0xa5; 8]
        {
            fail("android_mapping_guard");
        }
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.execution.has_android_mapping() {
        fail("android_mapping_not_withdrawn");
    }
    let event = &state.android.mapping;
    let call = &state.boundaries[3];
    let [stack, thread] = event.pointers.unwrap();
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.mapping_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"byte_length":{},"stage_token":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":1,"rejected_base":{},"fs_base":{},"added_data_frames":3,"added_table_frames":4,"added_leases":2,"stack_pointer_value":{},"thread_pointer_value":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        length,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_base.unwrap(),
        call.fs_base,
        stack,
        thread,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[3][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[3][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[3]);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[4]);
    let _ = writeln!(
        serial,
        r#","zero_verified":true,"writable":true,"nonexecutable":true,"seam_verified":true,"guard_refused":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true}}"#
    );
}

pub(super) fn emit_state(state: &runtime, serial: &mut serial_port) {
    let event = &state.android.state_mapping;
    let call = &state.boundaries[8];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.state_mapping_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"byte_length":{},"rounded_bytes":{},"stage_token":{},"stage_attempts":{},"stage_rejections":{},"rejected_length":{},"completion_rejections":1,"rejected_base":{},"fs_base":{},"added_data_frames":1,"added_table_frames":4,"added_leases":2,"thread_mapping_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[1],
        paging::page_size,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_length,
        event.rejected_base.unwrap(),
        call.fs_base,
        state.boundaries[3].result_bits,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[8][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[8][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[8]);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[9]);
    let _ = writeln!(
        serial,
        r#","zero_verified":true,"writable":true,"nonexecutable":true,"guard_refused":true,"thread_mapping_preserved":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true}}"#
    );
}

pub(super) fn emit_stack(state: &runtime, serial: &mut serial_port) {
    emit_extent(
        state,
        serial,
        11,
        &state.android.stack_mapping,
        "stack",
        stack_length,
    );
}

pub(super) fn emit_allocator(state: &runtime, serial: &mut serial_port) {
    emit_extent(
        state,
        serial,
        22,
        &state.android.allocator_mapping,
        "allocator",
        paging::page_size,
    );
}

fn emit_extent(
    state: &runtime,
    serial: &mut serial_port,
    index: usize,
    event: &receipt,
    owner: &str,
    bytes: u64,
) {
    let call = &state.boundaries[index];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.{}_mapping_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"byte_length":{},"rounded_bytes":{},"stage_token":{},"stage_attempts":{},"stage_rejections":{},"rejected_length":{},"completion_rejections":1,"rejected_base":{},"fs_base":{},"added_data_frames":{},"added_table_frames":4,"added_leases":2,"thread_mapping_base":{},"state_mapping_base":{}"#,
        owner,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[1],
        bytes,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_length,
        event.rejected_base.unwrap(),
        call.fs_base,
        bytes / paging::page_size,
        state.boundaries[3].result_bits,
        state.boundaries[8].result_bits,
    );
    if index == 22 {
        let _ = write!(
            serial,
            r#","stack_mapping_base":{}"#,
            state.boundaries[11].result_bits
        );
    }
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    for (field, words) in ["frame_before_hex", "frame_after_hex"]
        .into_iter()
        .zip(&state.reply_frames[index])
    {
        relro::emit_words(serial, field, &projection::frame(words, call.sequence));
    }
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[index]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[index + 1],
    );
    let stack = if index == 22 {
        r#","stack_mapping_preserved":true"#
    } else {
        ""
    };
    let _ = writeln!(
        serial,
        r#","zero_verified":true,"writable":true,"nonexecutable":true,"guard_refused":true,"thread_mapping_preserved":true,"state_mapping_preserved":true{stack},"withdrawn":true,"resources_restored":true,"pending_preserved":true,"argument_count":6,"frame_projected":true}}"#
    );
}
