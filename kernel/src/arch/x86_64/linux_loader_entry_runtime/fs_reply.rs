//! Bind a native FS update to the held caller and its live anonymous lease.

use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_fs_observation,
};
use crate::scheduler::prepared_scheduler_call_reply;

pub(super) const sequence: u64 = 18;
const next_sequence: u64 = sequence + 1;
const mapping_sequence: u64 = sequence - 1;
const reply_index: usize = sequence as usize - 1;
const witness_bytes: usize = 24;

struct fs_proposal {
    owner: loader_fs_observation,
    bytes: [u8; witness_bytes],
    correlation: [u64; 4],
    request: [u8; 80],
    report: [u8; 80],
}

pub(super) struct fs_observation {
    pub(super) update: task_tls::suspended_fs_update,
    staged: Option<fs_proposal>,
    pub(super) after: u64,
    observed: u64,
    pub(super) retired_fs: u64,
    next_correlation: [u64; 4],
    pub(super) zero_task_entries: u8,
    attempts: u64,
    rejections: u64,
    completion_rejections: u64,
}

impl Default for fs_observation {
    fn default() -> Self {
        Self {
            update: task_tls::suspended_fs_update::new(),
            staged: None,
            after: 0,
            observed: 0,
            retired_fs: 0,
            next_correlation: [0; 4],
            zero_task_entries: 0,
            attempts: 0,
            rejections: 0,
            completion_rejections: 0,
        }
    }
}

impl fs_observation {
    pub(super) fn committed(&self) -> bool {
        self.after != 0
    }

    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.staged.as_ref().is_some_and(|staged| {
            staged.correlation == authority.correlation_words()
                && self.update.proposed_base() == Some(staged.owner.base)
                && !self.committed()
        })
    }

    pub(super) fn terminal_allowed(&self, pending_sequence: u64) -> bool {
        pending_sequence == next_sequence
            && self.committed()
            && self.after == self.observed
            && self.next_correlation != [0; 4]
            && self.update.storage_is_cleared()
    }

    pub(super) fn observe_next(&mut self, pending_sequence: u64, correlation: [u64; 4], base: u64) {
        if pending_sequence != next_sequence
            || !self.committed()
            || base != self.after
            || self.next_correlation != [0; 4]
            || !self.update.storage_is_cleared()
            || !self
                .staged
                .as_ref()
                .is_some_and(|staged| follows(staged.correlation, correlation))
        {
            fail("loader_fs_next_entry");
        }
        self.next_correlation = correlation;
        self.observed = base;
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if matches!(state.scenario, 14..=last_scenario) {
            self.terminal_allowed(next_sequence)
                && self.after == self.retired_fs
                && self.staged.is_some()
                && self.zero_task_entries == 0b110
                && self.attempts == 3
                && self.rejections == 2
                && self.completion_rejections == 2
                && self.next_correlation == state.reply_correlations[reply_index + 1]
                && (state.scenario >= 15
                    || (state.raw_calls == next_sequence
                        && state.last_committed == sequence
                        && state.caller_returns == sequence
                        && state.calls == 917
                        && state.context_queries == 27
                        && closed_report_valid(&state.service_report, 14, next_sequence, sequence)))
        } else {
            self.staged.is_none()
                && !self.committed()
                && self.observed == 0
                && self.retired_fs == 0
                && self.next_correlation == [0; 4]
                && self.zero_task_entries == 0
                && self.attempts == 0
                && self.rejections == 0
                && self.completion_rejections == 0
                && self.update.storage_is_cleared()
        }
    }
}

fn witness(
    execution: &mut owned_execution_group<3>,
    context: lifetime_context<'_>,
    circles: &circle_table,
    base: u64,
) -> Result<(loader_fs_observation, [u8; witness_bytes]), native_status> {
    let (tasks, scheduler, authority) = (context.tasks, context.scheduler, context.authorization);
    let owner = memory::with_frame_allocator(|allocator| {
        execution.inspect_loader_fs_base(allocator, context, circles, base)
    })
    .unwrap_or_else(|error| fail(error.reason()))?;
    let mut bytes = [0; witness_bytes];
    execution
        .copy_from_suspended_caller(tasks, circles, scheduler, authority, base, &mut bytes)
        .map_err(|_| native_status::bad_copy)?;
    Ok((owner, bytes))
}

impl runtime {
    fn fs_pending_value(&self) -> u64 {
        if !self.authenticated_request(self.sequence) {
            fail("loader_fs_query_authority");
        }
        // SAFETY: This is the exact sealed suspended caller under the live veil.
        unsafe {
            self.tls.query_suspended_fs(
                &self.tasks,
                &self.scheduler,
                self.pending.as_ref().unwrap(),
            )
        }
        .unwrap_or_else(|error| fail(error.reason()))
    }

    fn fs_proposal_preserved(&self) -> bool {
        self.fs_pending_value() == 0
            && match &self.fs.staged {
                Some(staged) => {
                    self.fs.prepared_matches(self.pending.as_ref().unwrap())
                        && self.request == staged.request
                }
                None => self.fs.update.storage_is_cleared(),
            }
    }

    #[inline(never)]
    pub(super) fn record_fs_completion_rejection(&mut self) {
        if self.sequence != sequence || !self.fs_proposal_preserved() {
            fail("loader_fs_refusal_effect");
        }
        self.fs.completion_rejections += 1;
    }

    #[inline(never)]
    pub(super) fn fs_stage_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !matches!(self.scenario, 14..=last_scenario)
            || !self.authenticated_request(sequence)
            || self.raw_calls != sequence
            || self.last_committed != mapping_sequence
            || !self.anonymous.terminal_allowed(sequence)
            || self.waiting.is_some()
            || self.deliveries[self.delivery_index].staged
            || !self.copy.is_clear()
        {
            return (native_status::invalid as u64, 0, 0);
        }
        let caller = self.execution.frame(0).unwrap_or_else(|error| fail(error));
        let authority = self.pending.as_ref().unwrap();
        let correlation = authority.correlation_words();
        if !self.execution.frame_owned(0, caller)
            || !follows(self.anonymous.ready.correlation, correlation)
            || correlation != self.reply_correlations[reply_index]
            || !self.fs_proposal_preserved()
        {
            fail("loader_fs_stage_owner");
        }
        // SAFETY: Exact retained frame, no caller can resume until completion.
        let before = frame_words(unsafe { ptr::read(caller) });
        let request = self.request;
        if before != self.reply_frames[reply_index][0] {
            fail("loader_fs_stage_frame");
        }
        self.fs.attempts += 1;
        let accepted = self.stage_fs(value, correlation).is_ok();
        if self.request != request
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || !self.fs_proposal_preserved()
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_fs_stage_effect");
        }
        if accepted {
            (0, sequence, 0)
        } else {
            self.fs.rejections += 1;
            (native_status::invalid as u64, 0, 0)
        }
    }

    fn stage_fs(
        &mut self,
        value: scheduler_frame,
        correlation: [u64; 4],
    ) -> Result<(), native_status> {
        if value.destination_index != sequence
            || (value.data | value.register_10 | value.register_8 | value.register_9) != 0
            || self.fs.staged.is_some()
            || self.fs.completion_rejections != 1
        {
            return Err(native_status::invalid);
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, sequence, mapping_sequence) {
            return Err(native_status::invalid);
        }
        let authority = self.pending.as_ref().unwrap();
        let binding = self.require_file_binding();
        let (owner, bytes) = witness(
            &mut self.execution,
            lifetime_context {
                tasks: &self.tasks,
                scheduler: &self.scheduler,
                authorization: authority,
                binding,
                sequence,
                incarnation: self.incarnation,
            },
            &self.circles,
            value.source_index,
        )?;
        // SAFETY: The witness authenticated the exact suspended caller and
        // live owned stack/root. Staging this proposal cannot change either FS.
        unsafe {
            self.tls.stage_suspended_fs(
                &self.tasks,
                &self.scheduler,
                authority,
                &mut self.fs.update,
                owner.base,
            )
        }
        .map_err(|_| native_status::invalid)?;
        self.fs.staged = Some(fs_proposal {
            owner,
            bytes,
            correlation,
            request: self.request,
            report,
        });
        Ok(())
    }

    #[inline(never)]
    pub(super) fn inspect_fs_reply(&mut self, result: u64) -> bool {
        if result != 0
            || self.fs.attempts != 3
            || self.fs.rejections != 2
            || self.fs.completion_rejections != 2
            || !self.fs.update.is_pending()
            || !self.fs_proposal_preserved()
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        self.fs
            .staged
            .as_ref()
            .is_some_and(|proposal| report == proposal.report)
    }

    #[inline(never)]
    pub(super) fn capture_fs_terminal(&mut self) {
        let observed = self.fs_pending_value();
        if self.fs.retired_fs != 0
            || observed != self.fs.after
            || !self.fs.terminal_allowed(next_sequence)
            || !closed_report_valid(
                &self.service_report,
                self.scenario,
                self.sequence,
                self.last_committed,
            )
        {
            fail("loader_fs_terminal_owner");
        }
        self.fs.retired_fs = observed;
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn commit(
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    tls: &mut task_tls::session_group<3>,
    prepared: prepared_scheduler_call_reply<'_>,
    binding: source_binding,
    incarnation: u64,
    observed: &mut fs_observation,
) {
    let proposal = observed.staged.as_ref().unwrap();
    let authority = prepared.authorization();
    let base = proposal.owner.base;
    let (owner, bytes) = witness(
        execution,
        lifetime_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: authority,
            binding,
            sequence,
            incarnation,
        },
        circles,
        base,
    )
    .unwrap_or_else(|_| fail("loader_fs_commit_owner"));
    if proposal.owner != owner || proposal.bytes != bytes || !observed.prepared_matches(authority) {
        fail("loader_fs_commit_observation");
    }
    // SAFETY: Both the exact retained byte window and the complete caller
    // frame were checked under this prepared reply. Commit it immediately
    // after the TLS owner update, with no fallible operation in between.
    unsafe {
        tls.commit_suspended_fs(
            prepared.tasks(),
            prepared.scheduler(),
            authority,
            &mut observed.update,
        )
    }
    .unwrap_or_else(|error| fail(error.reason()));
    prepared.commit();
    if !observed.update.storage_is_cleared() || !tls.kernel_is_clean() {
        fail("loader_fs_commit_cleanup");
    }
    observed.after = base;
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 14..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let fs = &state.fs;
    let proposal = fs
        .staged
        .as_ref()
        .unwrap_or_else(|| fail("loader_fs_proposal_missing"));
    let mapping = &state.anonymous.ready;
    let terminal = state
        .anonymous
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_fs_mapping_missing"));
    let owner = proposal.owner;
    let offset = owner
        .base
        .checked_sub(mapping.base)
        .filter(|offset| *offset < mapping.byte_length)
        .unwrap_or_else(|| fail("loader_fs_mapping_offset"));
    let page = (offset / paging::page_size) as usize;
    let [before, after] = &state.reply_frames[reply_index];
    let next = &state.boundaries[reply_index + 1];
    if !fs.qualified(state)
        || !state.tls.storage_is_cleared()
        || !tls_bases_are_zero()
        || owner.caller_root != mapping.caller_root
        || owner.candidate_root != mapping.candidate_root
        || owner.data_physical_base != mapping.data_physical_base
        || owner.physical_address != mapping.data_physical_base + offset
        || !preserved_path(&mapping.paths[page], &owner.path, true)
        || !preserved_path(&owner.path, &terminal.paths[page], true)
        || proposal.correlation != state.reply_correlations[reply_index]
        || !follows(mapping.correlation, proposal.correlation)
        || state.boundaries[reply_index].fs_base != 0
        || state.boundaries[reply_index].result_bits != 0
        || after[0] != 0
        || before[1..] != after[1..]
        || next.sequence != next_sequence
        || next.fs_base != fs.after
        || (state.scenario == 14
            && state.terminal_frames != [state.reply_frames[reply_index + 1][0]; 2])
        || !state.path_copies[reply_index].is_clear()
        || !state.path_copies[reply_index + 1].is_clear()
    {
        fail("loader_fs_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.tls","level":"info","scenario":{},"sequence":18,"next_sequence":19,"result_bits":0,"fs_before":0,"fs_after":{},"fs_observed":{},"retired_fs":{},"anonymous_base":{},"anonymous_candidate_root":{},"caller_root":{},"tcb_physical_address":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":{}"#,
        state.scenario,
        fs.after,
        fs.observed,
        fs.retired_fs,
        mapping.base,
        owner.candidate_root,
        owner.caller_root,
        owner.physical_address,
        fs.attempts,
        fs.rejections,
        fs.completion_rejections
    );
    for (field, words) in [
        ("path_hex", owner.path),
        ("anonymous_correlation_hex", mapping.correlation),
        ("correlation_hex", proposal.correlation),
        ("next_correlation_hex", fs.next_correlation),
    ] {
        let _ = write!(serial, r#","{field}":""#);
        for word in words {
            emit_hex(serial, &word.to_le_bytes());
        }
        let _ = write!(serial, "\"");
    }
    for (field, bytes) in [
        ("tcb_hex", proposal.bytes.as_slice()),
        ("request_hex", proposal.request.as_slice()),
        ("service_before_hex", proposal.report.as_slice()),
    ] {
        let _ = write!(serial, r#","{field}":""#);
        emit_hex(serial, bytes);
        let _ = write!(serial, "\"");
    }
    let _ = writeln!(
        serial,
        r#","committed":true,"rejection_preserved":true,"peer_zero":true,"kernel_zero":true,"tls_cleared":true,"resources_restored":true}}"#
    );
}
