//! Operation 36 for the single-threaded Android test. Re-read the same
//! original load word under each sealed call, including prepared retirement.
//! This profile has no surviving address-space peer or futex waiter.
use super::*;
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::exit_word_stage::exit_word_stage_call;
use exit_word::{location, registration as binding, sample};

#[derive(Default, Eq, PartialEq)]
pub(super) struct event {
    pub(super) binding: binding,
    attempts: u64,
    refusals: u64,
    rejected_address: u64,
    rejected_token: u64,
    pub(super) rejected_result: u64,
    pub(super) query_refused: Option<[u64; 4]>,
    pub(super) reused_token: u64,
}

impl observation {
    pub(in super::super) fn word_pending(&self) -> bool {
        matches!(self.tid.binding, binding::staged(_))
    }
}

pub(super) struct context {
    pub(super) address: u64,
    pub(super) fs: u64,
    pub(super) incarnation: u64,
}

fn observe_word(
    execution: &mut owned_execution_group<3>,
    tasks: &task_table,
    circles: &circle_table,
    scheduler: &scheduler_table,
    call: &scheduler_call_authorization,
    ctx: context,
) -> Option<sample> {
    // Even the negative control must pass the live writable preflight.
    // Only original-region membership may distinguish it from the real word.
    execution
        .preflight_to_suspended_caller(tasks, circles, scheduler, call, ctx.address, 4)
        .unwrap_or_else(|_| fail("android_tid_writable"));
    let (region, data) = execution
        .android_thread_region(call)
        .unwrap_or_else(|| fail("android_tid_region"));
    let extent = region.extent();
    let location = location::checked(
        ctx.address,
        [extent.start(), extent.end()],
        region.permissions(),
        data,
    )?;
    let mut bytes = [0; 4];
    execution
        .copy_from_suspended_caller(tasks, circles, scheduler, call, ctx.address, &mut bytes)
        .unwrap_or_else(|_| fail("android_tid_read"));
    Some(sample {
        caller: call.caller(),
        veil: call.veil(),
        incarnation: ctx.incarnation,
        root: execution.root(0).unwrap_or_else(|e| fail(e)),
        fs: ctx.fs,
        location,
        word: u32::from_le_bytes(bytes),
        correlation: call.correlation_words(),
    })
}

fn pending_word(state: &mut runtime, address: u64) -> Option<sample> {
    let fs = pending_fs(state);
    if fs != state.android.stack.unwrap().base
        || !state.fs.update.storage_is_cleared()
        || state.android.mapping_pending()
    {
        fail("android_tid_owner");
    }
    let sample = observe_word(
        &mut state.execution,
        &state.tasks,
        &state.circles,
        &state.scheduler,
        state.pending.as_ref().unwrap(),
        context {
            address,
            fs,
            incarnation: state.incarnation,
        },
    );
    if pending_fs(state) != fs {
        fail("android_tid_changed");
    }
    sample
}

pub(in super::super) fn stage_word(state: &mut runtime, value: scheduler_frame) -> (u64, u64, u64) {
    let request = exit_word_stage_call::decode(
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
    .unwrap_or_else(|_| fail("android_tid_registers"));
    let address = request.address();
    let original = state.boundaries[4].arguments[0];
    let result = state.boundaries[2].result_bits;
    let observed = pending_word(state, address);
    let event = &mut state.android.tid;
    let old = event.binding;
    event.attempts += 1;
    let accepted = observed.is_some_and(|s| event.binding.stage(s, original, result));
    match (event.attempts, observed, old, accepted) {
        (1, None, binding::empty, false) if address == state.boundaries[3].result_bits => {
            event.rejected_address = address;
        }
        (2, Some(_), binding::empty, true) => return (0, request.sequence(), 0),
        (3, Some(now), binding::staged(saved), false) if now == saved => (),
        _ => fail("android_tid_stage_order"),
    }
    event.refusals += 1;
    if event.binding != old || pending_word(state, address) != observed {
        fail("android_tid_stage_effect");
    }
    (native_status::invalid as u64, 0, 0)
}

pub(super) fn reject(state: &mut runtime, value: scheduler_frame) {
    let current = pending_word(state, state.boundaries[4].arguments[0])
        .unwrap_or_else(|| fail("android_tid_refusal_owner"));
    let result = state.boundaries[2].result_bits;
    let event = &mut state.android.tid;
    match state.calls {
        23 if event.binding.prepare(current, value.source_index).is_some()
            && event.refusals == 2
            && event.rejected_token == 0 =>
        {
            event.rejected_token = value.register_10;
        }
        24 if event.rejected_token == 4
            && result.checked_add(1) == Some(value.source_index)
            && event.binding.prepare(current, value.source_index).is_none()
            && event.binding.prepare(current, result).is_some() =>
        {
            event.rejected_result = value.source_index;
        }
        27 if value.source_index == result
            && event.reused_token == 0
            && event.binding.successor(current, false).is_some() =>
        {
            event.reused_token = value.register_10;
        }
        _ => fail("android_tid_refusal"),
    }
}

// A refusal observes the live binding without advancing it. The prepared
// reply must read the word again on this same ticket before it can commit.
pub(super) fn reject_query(state: &mut runtime, result: u64) {
    let index = state.sequence as usize - 1;
    let call = &state.boundaries[index];
    if call.number != 186
        || call.arguments != [0; 6]
        || result != state.android.tid.rejected_result
        || state.android.tid.query_refused.is_some()
        || !bss::globals_qualified(state)
        || !altstack::can_advance(state)
    {
        fail("android_thread_refusal");
    }
    let sample = pending_word(state, state.boundaries[4].arguments[0])
        .unwrap_or_else(|| fail("android_thread_owner"));
    if state.android.tid.binding.successor(sample, false).is_none()
        || u64::from(sample.word) != state.boundaries[2].result_bits
    {
        fail("android_thread_binding");
    }
    state.android.tid.query_refused = Some(sample.correlation);
}

impl event {
    pub(super) fn ready(&self) -> bool {
        self.attempts == 3
            && self.refusals == 2
            && self.rejected_token == 4
            && self.rejected_result != 0
    }

    pub(super) fn prepare(
        &self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        ctx: context,
        result: Option<u64>,
        retire: bool,
    ) -> binding {
        let call = prepared.authorization();
        if prepared.transition().sequence() != call.correlation_words()[3] {
            fail("android_tid_ticket");
        }
        let current = observe_word(
            execution,
            prepared.tasks(),
            circles,
            prepared.scheduler(),
            call,
            ctx,
        )
        .unwrap_or_else(|| fail("android_tid_commit_owner"));
        match result {
            Some(bits) if !retire => self.binding.prepare(current, bits),
            None => self.binding.successor(current, retire),
            _ => None,
        }
        .unwrap_or_else(|| fail("android_tid_transition"))
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 4 {
            return self == &Self::default();
        }
        let binding::retired(record) = self.binding else {
            return false;
        };
        let result = state.boundaries[2].result_bits;
        self.ready()
            && self.query_refused.is_none()
            && (state.scenario < 18
                || (state.boundaries[20..22].iter().all(|call| {
                    call.number == 186 && call.arguments == [0; 6] && call.result_bits == result
                }) && state.boundaries[22].number == 9))
            && self.rejected_address == state.boundaries[3].result_bits
            && result.checked_add(1) == Some(self.rejected_result)
            && record.address == state.boundaries[4].arguments[0]
            && state.boundaries[4].result_bits == result
            && u64::from(record.before) == result
            && record.before == record.at_commit
            && record.at_commit == record.retired
            && match state.scenario {
                4 => self.reused_token == 0,
                5..=last_launch => {
                    self.reused_token == 5 && state.boundaries[5].result_bits == result
                }
                _ => false,
            }
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let event = &state.android.tid;
    let binding::retired(record) = event.binding else {
        fail("android_tid_not_retired")
    };
    let call = &state.boundaries[4];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.tid_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"address":{},"byte_length":4,"stage_token":{},"stage_attempts":{},"stage_rejections":{},"rejected_address":{},"completion_rejections":2,"rejected_token":{},"rejected_result":{},"fs_base":{},"region_start":{},"region_end":{},"word_before":{},"word_at_commit":{},"word_at_retirement":{},"retired_sequence":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        record.address,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_address,
        event.rejected_token,
        event.rejected_result,
        call.fs_base,
        record.region[0],
        record.region[1],
        record.before,
        record.at_commit,
        record.retired,
        state.raw_calls,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[4][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[4][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[4]);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[5]);
    let _ = writeln!(
        serial,
        r#","writable":true,"nonexecutable":true,"original_owner":true,"pending_preserved":true,"pointers_preserved":true,"registration_retired":true,"stage_cleared":true}}"#
    );
}
