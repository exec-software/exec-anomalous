#![forbid(unsafe_code)]

//! Operation 42 stages an address and a ticket. Draw only at the prepared
//! reply. The observer, file journals and serial records never get the bytes.
use super::*;
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::entropy_stage::{entropy_bytes, entropy_stage_call};
use random::width;

#[derive(Default, Eq, PartialEq)]
pub(super) struct event {
    staged: Option<entropy_stage_call>,
    correlation: [u64; 4],
    before: Option<[u8; width]>,
    attempts: u64,
    refusals: u64,
    rejected_sequence: u64,
    rejected_address: u64,
    rejected_token: u64,
    rejected_result: u64,
    verified: bool,
}

impl observation {
    pub(in super::super) fn entropy_pending(&self) -> bool {
        self.entropy.staged.is_some()
    }
}

fn snapshot(
    execution: &mut owned_execution_group<3>,
    tasks: &task_table,
    circles: &circle_table,
    scheduler: &scheduler_table,
    call: &scheduler_call_authorization,
    boundary: &boundary,
) -> [u8; width] {
    let address = boundary.arguments[0];
    let bounds = execution.admission(0).unwrap_or_else(|e| fail(e)).bounds();
    if !random::admits(
        bounds.stack_start(),
        bounds.stack_end(),
        boundary.stack_pointer,
        address,
        boundary.arguments[1],
    ) {
        fail("android_entropy_stack");
    }
    execution
        .preflight_to_suspended_caller(tasks, circles, scheduler, call, address, width)
        .unwrap_or_else(|_| fail("android_entropy_writable"));
    let mut bytes = [0; width];
    execution
        .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut bytes)
        .unwrap_or_else(|_| fail("android_entropy_read"));
    bytes
}

fn check_pending(state: &mut runtime) {
    if pending_fs(state) != state.android.stack.unwrap().base
        || !state.fs.update.storage_is_cleared()
        || state.android.mapping_pending()
        || state.android.word_pending()
    {
        fail("android_entropy_owner");
    }
    let call = state.pending.as_ref().unwrap();
    let bytes = snapshot(
        &mut state.execution,
        &state.tasks,
        &state.circles,
        &state.scheduler,
        call,
        &state.boundaries[7],
    );
    let event = &mut state.android.entropy;
    if event.before.is_none() && event.attempts == 0 {
        event.before = Some(bytes);
        event.correlation = call.correlation_words();
    }
    if event.before != Some(bytes) || event.correlation != call.correlation_words() {
        fail("android_entropy_changed");
    }
}

pub(in super::super) fn stage_entropy(
    state: &mut runtime,
    value: scheduler_frame,
) -> (u64, u64, u64) {
    check_pending(state);
    let args = [
        value.destination_index,
        value.source_index,
        value.data,
        value.register_10,
        value.register_8,
        value.register_9,
    ];
    let address = state.boundaries[7].arguments[0];
    let request = entropy_stage_call::decode(state.sequence, args);
    let event = &mut state.android.entropy;
    event.attempts += 1;
    match (event.attempts, request, event.staged) {
        (1, Err(native_status::invalid), None)
            if args == entropy_stage_call::arguments_for(7, address) =>
        {
            event.rejected_sequence = args[0];
        }
        (2, Ok(proposal), None)
            if proposal.address() != address
                && proposal.address() == state.boundaries[3].result_bits =>
        {
            // Live writable caller memory is still the wrong destination.
            state
                .execution
                .preflight_to_suspended_caller(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.pending.as_ref().unwrap(),
                    proposal.address(),
                    width,
                )
                .unwrap_or_else(|_| fail("android_entropy_control"));
            event.rejected_address = proposal.address();
        }
        (3, Ok(proposal), None) if proposal.address() == address => {
            event.staged = Some(proposal);
            return (0, proposal.sequence(), proposal.byte_length());
        }
        (4, Ok(proposal), Some(saved)) if proposal == saved => (),
        _ => fail("android_entropy_order"),
    }
    event.refusals += 1;
    check_pending(state);
    (native_status::invalid as u64, 0, 0)
}

pub(super) fn reject(state: &mut runtime, value: scheduler_frame) {
    check_pending(state);
    let event = &mut state.android.entropy;
    if event.staged.is_none() || event.refusals != 3 {
        fail("android_entropy_pending");
    }
    match (state.calls, value.register_10, value.source_index) {
        (40, 7, entropy_bytes) if event.rejected_token == 0 => {
            event.rejected_token = value.register_10
        }
        (41, 8, result) if event.rejected_token == 7 && result == entropy_bytes - 1 => {
            event.rejected_result = result
        }
        _ => fail("android_entropy_refusal"),
    }
}

impl event {
    pub(super) fn ready(&self) -> bool {
        self.attempts == 4
            && self.refusals == 3
            && self.rejected_sequence == 7
            && self.rejected_token == 7
            && self.rejected_result == entropy_bytes - 1
    }

    pub(super) fn deliver(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        boundary: &boundary,
    ) {
        let proposal = self
            .staged
            .take()
            .unwrap_or_else(|| fail("android_entropy_missing"));
        let call = prepared.authorization();
        if proposal.sequence() != boundary.sequence
            || proposal.address() != boundary.arguments[0]
            || call.correlation_words() != self.correlation
            || self.before.take()
                != Some(snapshot(
                    execution,
                    prepared.tasks(),
                    circles,
                    prepared.scheduler(),
                    call,
                    boundary,
                ))
        {
            fail("android_entropy_ticket");
        }
        let mut bytes = [0; width];
        let mut observed = [0; width];
        if !random::acquire(&mut bytes) {
            fail("android_entropy_unavailable");
        }
        let copied = execution.copy_to_suspended_caller_observed(
            prepared.tasks(),
            circles,
            prepared.scheduler(),
            call,
            proposal.address(),
            &bytes,
            &mut observed,
        );
        self.verified = copied.is_ok() && observed == bytes;
        random::erase(&mut bytes);
        random::erase(&mut observed);
        if !self.verified {
            fail("android_entropy_readback");
        }
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 7 {
            return self == &Self::default();
        }
        self.ready()
            && self.verified
            && self.staged.is_none()
            && self.before.is_none()
            && self.correlation == state.reply_correlations[7]
            && self.rejected_address == state.boundaries[3].result_bits
            && state.boundaries[7].result_bits == entropy_bytes
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let event = &state.android.entropy;
    let call = &state.boundaries[7];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.entropy_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":{},"fs_base":{},"stage_token":{},"stage_attempts":{},"stage_rejections":{},"rejected_sequence":{},"rejected_address":{},"completion_rejections":2,"rejected_token":{},"rejected_result":{},"provider":"rdrand""#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[0],
        width,
        call.fs_base,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_sequence,
        event.rejected_address,
        event.rejected_token,
        event.rejected_result,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[7][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[7][1]);
    relro::emit_words(serial, "correlation_hex", &event.correlation);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[8]);
    let _ = writeln!(
        serial,
        r#","stack_owned":true,"pending_preserved":true,"readback_verified":true,"before_preserved":true,"stage_cleared":true}}"#
    );
}
