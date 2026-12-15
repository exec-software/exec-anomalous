//! Register a retirement address under one sealed, suspended caller.

use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_word_observation,
};
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::exit_word_stage::exit_word_stage_call;

pub(super) const sequence: u64 = 19;
const next_sequence: u64 = sequence + 1;
const fs_sequence: u64 = sequence - 1;
const reply_index: usize = sequence as usize - 1;

struct proposal {
    witness: loader_word_observation,
    request: [u8; 80],
    report: [u8; 80],
    fs_base: u64,
}

#[derive(Default)]
pub(super) struct tid_observation {
    staged: Option<proposal>,
    at_commit: [u8; 4],
    retired: Option<loader_word_observation>,
    tid: u64,
    next_correlation: [u64; 4],
    attempts: u64,
    rejections: u64,
    pub(super) completion_rejections: u64,
}

impl tid_observation {
    pub(super) fn committed(&self) -> bool {
        self.tid != 0
    }

    pub(super) fn needs_token(&self) -> bool {
        self.staged.is_some() && !self.committed()
    }

    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.needs_token()
            && self
                .staged
                .as_ref()
                .is_some_and(|staged| staged.witness.correlation == authority.correlation_words())
    }

    pub(super) fn terminal_allowed(&self, pending: u64) -> bool {
        pending == next_sequence
            && self.committed()
            && self.retired.is_none()
            && self.next_correlation != [0; 4]
    }

    pub(super) fn observe_next(&mut self, pending: u64, correlation: [u64; 4], observed_fs: u64) {
        if pending != next_sequence
            || !self.committed()
            || self.next_correlation != [0; 4]
            || !self.staged.as_ref().is_some_and(|staged| {
                staged.fs_base == observed_fs && follows(staged.witness.correlation, correlation)
            })
        {
            fail("loader_tid_next");
        }
        self.next_correlation = correlation;
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario == 15 {
            self.committed()
                && self.retired.is_some()
                && self.attempts == 3
                && self.rejections == 2
                && self.completion_rejections == 2
                && state.raw_calls == next_sequence
                && state.caller_returns == sequence
                && state.last_committed == sequence
                && state.calls == 926
                && state.context_queries == 29
                && self.next_correlation == state.reply_correlations[reply_index + 1]
                && closed_report_valid(&state.service_report, 15, next_sequence, sequence)
        } else {
            self.staged.is_none()
                && !self.committed()
                && self.retired.is_none()
                && self.next_correlation == [0; 4]
                && self.at_commit == [0; 4]
                && self.attempts == 0
                && self.rejections == 0
                && self.completion_rejections == 0
        }
    }
}

fn observe_word(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    context: lifetime_context<'_>,
    address: u64,
) -> Result<loader_word_observation, native_status> {
    memory::with_frame_allocator(|allocator| {
        execution.inspect_loader_retirement_word(allocator, context, circles, address)
    })
    .unwrap_or_else(|error| fail(error.reason()))
}

impl runtime {
    #[inline(never)]
    pub(super) fn tid_stage_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if self.scenario != 15
            || !self.authenticated_request(sequence)
            || !self.fs.terminal_allowed(sequence)
            || self.waiting.is_some()
            || self.deliveries[self.delivery_index].staged
            || !self.copy.is_clear()
        {
            return (native_status::invalid as u64, 0, 0);
        }
        let caller = self.execution.frame(0).unwrap_or_else(|error| fail(error));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_tid_stage_owner");
        }
        // SAFETY: This is the complete saved frame of the held suspended caller.
        let before = frame_words(unsafe { ptr::read(caller) });
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let request = self.request;
        if before != self.reply_frames[reply_index][0]
            || correlation != self.reply_correlations[reply_index]
            || self.raw_calls != sequence
            || self.last_committed != fs_sequence
        {
            fail("loader_tid_stage_frame");
        }
        self.tid.attempts += 1;
        let result = self.propose_tid_word(value);
        if !self.authenticated_request(sequence)
            || self.request != request
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_tid_stage_effect");
        }
        match result {
            Ok(staged) => {
                self.tid.staged = Some(staged);
                (0, sequence, 0)
            }
            Err(_) => {
                self.tid.rejections += 1;
                (native_status::invalid as u64, 0, 0)
            }
        }
    }

    fn propose_tid_word(&mut self, value: scheduler_frame) -> Result<proposal, native_status> {
        if self.tid.staged.is_some() || self.tid.completion_rejections != 1 {
            return Err(native_status::invalid);
        }
        let call = exit_word_stage_call::decode(
            sequence,
            [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ],
        )?;
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, 15, sequence, fs_sequence) {
            return Err(native_status::invalid);
        }
        let witness = observe_word(
            &mut self.execution,
            &self.circles,
            lifetime_context {
                tasks: &self.tasks,
                scheduler: &self.scheduler,
                authorization: self.pending.as_ref().unwrap(),
                binding: self.file_binding,
                sequence,
                incarnation: self.incarnation,
            },
            call.address(),
        )?;
        Ok(proposal {
            witness,
            request: self.request,
            report,
            fs_base: self.fs.after,
        })
    }

    #[inline(never)]
    pub(super) fn inspect_tid_reply(&mut self, result: u64) -> bool {
        if result == 0
            || u32::try_from(result).is_err()
            || self.tid.attempts != 3
            || self.tid.rejections != 2
            || self.tid.completion_rejections != 2
            || !self.tid.prepared_matches(self.pending.as_ref().unwrap())
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        self.tid
            .staged
            .as_ref()
            .is_some_and(|staged| report == staged.report && self.request == staged.request)
    }

    #[inline(never)]
    pub(super) fn retire_tid_registration(&mut self) {
        if !self.tid.terminal_allowed(self.sequence)
            || self.fs.retired_fs != self.fs.after
            || !closed_report_valid(&self.service_report, 15, next_sequence, sequence)
        {
            fail("loader_tid_retire_phase");
        }
        let proposal = self.tid.staged.as_ref().unwrap();
        let word = observe_word(
            &mut self.execution,
            &self.circles,
            lifetime_context {
                tasks: &self.tasks,
                scheduler: &self.scheduler,
                authorization: self.pending.as_ref().unwrap(),
                binding: self.file_binding,
                sequence: next_sequence,
                incarnation: self.incarnation,
            },
            proposal.witness.owner.base,
        )
        .unwrap_or_else(|_| fail("loader_tid_retire_owner"));
        let original = proposal.witness.owner;
        let current = word.owner;
        if word.correlation != self.tid.next_correlation
            || current.base != original.base
            || current.caller_root != original.caller_root
            || current.candidate_root != original.candidate_root
            || current.data_physical_base != original.data_physical_base
            || current.physical_address != original.physical_address
            || !preserved_path(&original.path, &current.path, true)
        {
            fail("loader_tid_retire_binding");
        }
        // The single caller has a private mapping. Retirement records the
        // exact retained word and consumes its registration before cleanup.
        self.tid.retired = Some(word);
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn commit(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    prepared: prepared_scheduler_call_reply<'_>,
    binding: source_binding,
    incarnation: u64,
    observed: &mut tid_observation,
    result: u64,
) {
    let staged = &observed.staged.as_ref().unwrap().witness;
    let word = observe_word(
        execution,
        circles,
        lifetime_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: prepared.authorization(),
            binding,
            sequence,
            incarnation,
        },
        staged.owner.base,
    )
    .unwrap_or_else(|_| fail("loader_tid_commit_owner"));
    if word != *staged {
        fail("loader_tid_commit_observation");
    }
    prepared.commit();
    observed.at_commit = word.bytes;
    observed.tid = result;
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.scenario != 15 || state.fault_vector != 0 {
        return;
    }
    let tid = &state.tid;
    let staged = tid
        .staged
        .as_ref()
        .unwrap_or_else(|| fail("loader_tid_proposal"));
    let retired = tid
        .retired
        .as_ref()
        .unwrap_or_else(|| fail("loader_tid_retirement"));
    let owner = staged.witness.owner;
    let mapping = &state.anonymous.ready;
    let terminal = state
        .anonymous
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_tid_mapping"));
    let offset = owner
        .base
        .checked_sub(mapping.base)
        .filter(|offset| *offset < mapping.byte_length)
        .unwrap_or_else(|| fail("loader_tid_offset"));
    let page = (offset / paging::page_size) as usize;
    let previous = state.reply_correlations[reply_index - 1];
    let [before, after] = &state.reply_frames[reply_index];
    let word_at_retirement = u32::from_le_bytes(retired.bytes);
    if !tid.qualified(state)
        || state.execution.has_loader_mapping()
        || owner.caller_root != mapping.caller_root
        || owner.candidate_root != mapping.candidate_root
        || owner.physical_address != mapping.data_physical_base + offset
        || !preserved_path(&mapping.paths[page], &owner.path, true)
        || !preserved_path(&retired.owner.path, &terminal.paths[page], true)
        || !follows(previous, staged.witness.correlation)
        || staged.witness.correlation != state.reply_correlations[reply_index]
        || staged.witness.bytes != tid.at_commit
        || u64::from(word_at_retirement) != tid.tid
        || after[0] != tid.tid
        || before[1..] != after[1..]
        || state.boundaries[reply_index].fs_base != staged.fs_base
        || state.boundaries[reply_index + 1].fs_base != staged.fs_base
        || state.terminal_frames != [state.reply_frames[reply_index + 1][0]; 2]
        || !state.path_copies[reply_index].is_clear()
        || !state.path_copies[reply_index + 1].is_clear()
    {
        fail("loader_tid_observation");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.tid","level":"info","scenario":15,"sequence":19,"next_sequence":20,"tid":{},"address":{},"anonymous_base":{},"anonymous_candidate_root":{},"caller_root":{},"physical_address":{},"fs_base":{},"word_before":{},"word_at_commit":{},"word_at_retirement":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":{}"#,
        tid.tid,
        owner.base,
        mapping.base,
        owner.candidate_root,
        owner.caller_root,
        owner.physical_address,
        staged.fs_base,
        u32::from_le_bytes(staged.witness.bytes),
        u32::from_le_bytes(tid.at_commit),
        word_at_retirement,
        tid.attempts,
        tid.rejections,
        tid.completion_rejections
    );
    for (field, words) in [
        ("fs_correlation_hex", previous),
        ("correlation_hex", staged.witness.correlation),
        ("next_correlation_hex", tid.next_correlation),
        ("path_hex", owner.path),
        ("retirement_path_hex", retired.owner.path),
    ] {
        let _ = write!(serial, r#","{field}":""#);
        for word in words {
            emit_hex(serial, &word.to_le_bytes());
        }
        let _ = write!(serial, "\"");
    }
    for (field, data) in [
        ("request_hex", staged.request.as_slice()),
        ("service_before_hex", staged.report.as_slice()),
    ] {
        let _ = write!(serial, r#","{field}":""#);
        emit_hex(serial, data);
        let _ = write!(serial, "\"");
    }
    let _ = writeln!(
        serial,
        r#","committed":true,"request_memory_preserved":true,"rejection_preserved":true,"registration_retired":true,"private_mapping_released":true,"supervised_retirement":true}}"#
    );
}
