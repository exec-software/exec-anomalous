//! Sealed replies for thread storage and the later allocation after startup.

use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_anonymous_base, loader_anonymous_context,
    loader_anonymous_observation, loader_anonymous_terminal_observation, loader_heap_base,
    loader_heap_bytes, loader_heap_sequence, loader_zero_observation,
};
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::anonymous_mapping::anonymous_mapping_call;

pub(super) const sequence: u64 = 17;
const next_sequence: u64 = sequence + 1;
const close_sequence: u64 = sequence - 1;
const reply_index: usize = sequence as usize - 1;
const byte_length: u64 = 2 * paging::page_size;

pub(super) const heap_sequence: u64 = loader_heap_sequence;
const heap_index: usize = heap_sequence as usize - 1;

pub(super) fn heap_scenario(scenario: u64) -> bool {
    echo_profile && matches!(scenario, 27..=last_scenario)
}

struct staged_placement {
    sequence: u64,
    base: u64,
    correlation: [u64; 4],
    close_correlation: [u64; 4],
    request: [u8; 80],
    report: [u8; 80],
}

#[derive(Default)]
pub(super) struct anonymous_observation {
    staged: Option<staged_placement>,
    pub(super) ready: loader_anonymous_observation,
    pub(super) terminal: Option<loader_anonymous_terminal_observation>,
    entry_after_detach: Option<u64>,
    seam: Option<[u8; 8]>,
    next_correlation: [u64; 4],
    attempts: u64,
    rejections: u64,
    pub(super) completion_rejections: u64,
    pub(super) committed: bool,
}

impl anonymous_observation {
    pub(super) fn terminal_allowed(&self, active_sequence: u64) -> bool {
        active_sequence == next_sequence && self.committed && self.next_correlation != [0; 4]
    }

    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.staged.as_ref().is_some_and(|staged| {
            !self.committed && staged.correlation == authority.correlation_words()
        })
    }

    pub(super) fn observe_next(&mut self, active_sequence: u64, correlation: [u64; 4]) {
        if !self.committed
            || self.ready.sequence.checked_add(1) != Some(active_sequence)
            || self.next_correlation != [0; 4]
            || !follows(self.ready.correlation, correlation)
        {
            fail("loader_anonymous_next_sequence");
        }
        self.next_correlation = correlation;
    }

    pub(super) fn heap_qualified(&self, state: &runtime) -> bool {
        if !heap_scenario(state.scenario) {
            return !self.committed && self.staged.is_none() && self.ready.sequence == 0;
        }
        self.committed
            && self.ready.sequence == heap_sequence
            && self.ready.base == loader_heap_base
            && self.seam.is_some()
            && self.next_correlation == state.reply_correlations[heap_index + 1]
            && self.ready.correlation == state.reply_correlations[heap_index]
            && self.ready.close_correlation == state.reply_correlations[heap_index - 1]
            && self.staged.as_ref().is_some_and(|staged| {
                staged.sequence == heap_sequence
                    && staged.correlation == self.ready.correlation
                    && staged.close_correlation == self.ready.close_correlation
                    && staged.base == self.ready.base
            })
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if matches!(state.scenario, 13..=last_scenario) {
            self.terminal_allowed(next_sequence)
                && self.seam.is_some()
                && self.ready.sequence == sequence
                && self.attempts == 2
                && self.rejections == 1
                && self.completion_rejections == 2
                && self.next_correlation == state.reply_correlations[reply_index + 1]
                && (state.scenario >= 14
                    || (state.raw_calls == next_sequence
                        && state.last_committed == sequence
                        && state.caller_returns == sequence
                        && state.calls == 908
                        && state.context_queries == 25
                        && closed_report_valid(&state.service_report, 13, next_sequence, sequence)))
        } else {
            self.staged.is_none()
                && self.ready.sequence == 0
                && self.terminal.is_none()
                && self.entry_after_detach.is_none()
                && self.seam.is_none()
                && !self.committed
                && self.next_correlation == [0; 4]
                && self.attempts == 0
                && self.rejections == 0
                && self.completion_rejections == 0
        }
    }
}

impl runtime {
    // The veil selects the Linux policy. Only the pinned successor of the
    // unchanged scalar can propose this fixed, independently backed extent.
    pub(super) fn inspect_heap_reply(&mut self, result: u64) -> bool {
        if !heap_scenario(self.scenario)
            || !self.authenticated_request(heap_sequence)
            || !self.startup_scalar_successor()
            || !self.anonymous.committed
            || self.heap.staged.is_some()
            || self.heap.committed
            || result != loader_heap_base
            || self.waiting.is_some()
            || !self.copy.is_clear()
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
            || self.stage_bytes.iter().any(|&byte| byte != 0)
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, heap_sequence, heap_sequence - 1) {
            return false;
        }
        self.heap.staged = Some(staged_placement {
            sequence: heap_sequence,
            base: result,
            correlation: self.reply_correlations[heap_index],
            close_correlation: self.reply_correlations[heap_index - 1],
            request: self.request,
            report,
        });
        true
    }

    pub(super) fn heap_successor(&self) -> bool {
        let prior = self.heap.ready.correlation;
        heap_scenario(self.scenario)
            && self.heap.committed
            && self.sequence == heap_sequence + 1
            && self.raw_calls == self.sequence
            && self.last_committed == heap_sequence
            && self.caller_returns == self.last_committed
            && self.boundaries[heap_index].result_bits == loader_heap_base
            && self.boundaries[heap_index].fs_base == self.fs.after
            && self.boundaries[heap_index + 1].fs_base == self.fs.after
            && self.path_copies[heap_index].is_clear()
            && prior == self.reply_correlations[heap_index]
            && follows(self.reply_correlations[heap_index - 1], prior)
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.heap.next_correlation
                    && follows(prior, self.heap.next_correlation)
            })
    }

    fn anonymous_request_ready(&self) -> bool {
        matches!(self.scenario, 13..=last_scenario)
            && self.authenticated_request(sequence)
            && self.raw_calls == sequence
            && self.last_committed == close_sequence
            && self.waiting.is_none()
            && self.close.terminal_allowed(sequence)
            && self.close.qualified(self)
            && self.mapping_zero.qualified(self.scenario)
            && !self.anonymous.committed
            && !self.deliveries[self.delivery_index].staged
            && self.stage_bytes.iter().all(|byte| *byte == 0)
            && self.copy.is_clear()
            && self.scratch_is_clear()
            && self.mapping_readback == [0; 4096]
    }

    #[inline(never)]
    pub(super) fn anonymous_mapping_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !self.anonymous_request_ready() {
            return (native_status::invalid as u64, 0, 0);
        }
        let caller = self.execution.frame(0).unwrap_or_else(|err| fail(err));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_anonymous_frame_owner");
        }
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let request = self.request;
        let prior = self.reply_correlations[reply_index - 1];
        // SAFETY: The actual authorized suspended caller owns the full frame.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[reply_index][0] || !follows(prior, correlation) {
            fail("loader_anonymous_frame_binding");
        }
        self.anonymous.attempts += 1;
        let result = self.stage_anonymous(value, request, correlation, prior);
        if !self.anonymous_request_ready()
            || self.request != request
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            // SAFETY: Frame ownership stayed exclusive to the same held call.
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_anonymous_stage_effect");
        }
        match result {
            Ok(base) => (0, base, byte_length),
            Err(status) => {
                self.anonymous.rejections += 1;
                (status as u64, 0, 0)
            }
        }
    }

    fn stage_anonymous(
        &mut self,
        value: scheduler_frame,
        request: [u8; 80],
        correlation: [u64; 4],
        close_correlation: [u64; 4],
    ) -> Result<u64, native_status> {
        let geometry = anonymous_mapping_call::decode(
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
        if self.anonymous.staged.is_some()
            || geometry.byte_length() != byte_length
            || self.anonymous.completion_rejections != 1
        {
            return Err(native_status::invalid);
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, sequence, close_sequence) {
            return Err(native_status::invalid);
        }
        let context = lifetime_context {
            tasks: &self.tasks,
            scheduler: &self.scheduler,
            authorization: self.pending.as_ref().unwrap(),
            binding: self.file_binding,
            sequence,
            incarnation: self.incarnation,
        };
        let base = self.execution.plan_loader_anonymous(
            context,
            &self.circles,
            close_correlation,
            geometry.byte_length(),
        )?;
        self.anonymous.staged = Some(staged_placement {
            sequence,
            base,
            correlation,
            close_correlation,
            request,
            report,
        });
        Ok(base)
    }

    #[inline(never)]
    pub(super) fn inspect_anonymous_reply(&mut self, result: u64) -> bool {
        if !self.anonymous_request_ready()
            || self.anonymous.attempts != 2
            || self.anonymous.rejections != 1
            || self.anonymous.completion_rejections != 2
            || !self.anonymous.staged.as_ref().is_some_and(|staged| {
                result == staged.base
                    && self.request == staged.request
                    && self.pending.as_ref().unwrap().correlation_words() == staged.correlation
            })
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        self.anonymous
            .staged
            .as_ref()
            .is_some_and(|staged| staged.report == report)
    }

    #[inline(never)]
    pub(super) fn capture_anonymous_copy(&mut self, heap: bool) {
        let observed = if heap {
            &mut self.heap
        } else {
            &mut self.anonymous
        };
        let ready = &observed.ready;
        if !closed_report_valid(
            &self.service_report,
            self.scenario,
            self.sequence,
            self.last_committed,
        ) || observed.seam.is_some()
        {
            fail("loader_anonymous_terminal_report");
        }
        let authority = self.pending.as_ref().unwrap();
        let mut seam = [0; 8];
        self.execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                authority,
                ready.base + paging::page_size - 4,
                &mut seam,
            )
            .unwrap_or_else(|_| fail("loader_anonymous_seam_copy"));
        let mut guard = [0xa5; 8];
        if self
            .execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                authority,
                ready.base + ready.byte_length - 4,
                &mut guard,
            )
            .is_ok()
            || guard != [0xa5; 8]
        {
            fail("loader_anonymous_guard_copy");
        }
        observed.seam = Some(seam);
    }

    #[inline(never)]
    pub(super) fn finish_anonymous(&mut self, allocator: &mut frame_allocator<'_>) {
        // Both observations were captured while the caller was suspended.
        // Removing the newest directory restores the exact older composition.
        for observed in [&mut self.heap, &mut self.anonymous] {
            if !observed.committed {
                continue;
            }
            let terminal = self
                .execution
                .inspect_loader_anonymous_terminal(
                    allocator,
                    &mut self.copy_scratch,
                    &observed.ready,
                )
                .unwrap_or_else(|_| fail("loader_anonymous_terminal"));
            if observed.seam != Some(terminal.seam)
                || self.copy_scratch.iter().any(|&byte| byte != 0)
            {
                fail("loader_anonymous_terminal_copy");
            }
            observed.terminal = Some(terminal);
            // SAFETY: Bootstrap was restored and all execution owners fenced.
            observed.entry_after_detach = Some(
                unsafe {
                    self.execution
                        .release_loader_anonymous_storage(allocator, &mut self.circles)
                }
                .unwrap_or_else(|_| fail("loader_anonymous_release")),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn commit(
    execution: &mut owned_execution_group<3>,
    circles: &mut circle_table,
    prepared: prepared_scheduler_call_reply<'_>,
    binding: source_binding,
    incarnation: u64,
    zero: &loader_zero_observation,
    scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    observed: &mut anonymous_observation,
) {
    let staged = observed.staged.as_ref().unwrap();
    let context = loader_anonymous_context {
        sequence: staged.sequence,
        incarnation,
        binding,
        close_correlation: staged.close_correlation,
        byte_length: if staged.sequence == heap_sequence {
            loader_heap_bytes
        } else {
            byte_length
        },
        result_base: staged.base,
        zero,
    };
    memory::with_frame_allocator(|allocator| {
        execution
            .complete_loader_anonymous(
                allocator,
                prepared,
                circles,
                context,
                scratch,
                &mut observed.ready,
            )
            .unwrap_or_else(|_| fail("loader_anonymous_commit"));
    })
    .unwrap_or_else(|error| fail(error.reason()));
    observed.committed = true;
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 13..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let observed = &state.anonymous;
    let ready = &observed.ready;
    let staged = observed
        .staged
        .as_ref()
        .unwrap_or_else(|| fail("loader_anonymous_stage_missing"));
    let terminal = observed
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_anonymous_terminal_missing"));
    let before = state
        .close
        .paths_before()
        .unwrap_or_else(|| fail("loader_anonymous_close_missing"));
    let old = state
        .mapping_zero
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_anonymous_prior_missing"));
    let [frame_before, frame_after] = &state.reply_frames[reply_index];
    if !observed.qualified(state)
        || ready.correlation != staged.correlation
        || ready.correlation != state.reply_correlations[reply_index]
        || ready.close_correlation != staged.close_correlation
        || ready.close_correlation != state.reply_correlations[reply_index - 1]
        || ready.base != loader_anonymous_base
        || ready.base != staged.base
        || ready.base != state.boundaries[reply_index].result_bits
        || ready.verified_zero_bytes != byte_length
        || frame_after[0] != ready.base
        || frame_before[1..] != frame_after[1..]
        || (state.scenario == 13
            && state.terminal_frames != [state.reply_frames[reply_index + 1][0]; 2])
        || !state.path_copies[reply_index].is_clear()
        || !state.path_copies[reply_index + 1].is_clear()
        || !ready
            .paths
            .iter()
            .zip(&terminal.paths)
            .all(|(a, b)| preserved_path(a, b, true))
        || !before
            .iter()
            .zip(&ready.prior_paths)
            .zip(&old.paths)
            .enumerate()
            .all(|(idx, ((a, b), c))| {
                preserved_path(a, b, idx != 0) && state.prior_path_to_terminal(idx, b, c)
            })
        || ready.prior_source_fnv64 != old.source_fnv64
        || observed.entry_after_detach != Some(0)
        || !state.scratch_is_clear()
    {
        fail("loader_anonymous_observation_identity");
    }
    emit_placement(
        serial,
        state.scenario,
        observed,
        staged,
        terminal,
        state.mapping_zero.ready.candidate_root,
    );
}

#[inline(never)]
pub(super) fn emit_heap(state: &runtime, serial: &mut serial_port) {
    if !heap_scenario(state.scenario) {
        return;
    }
    let observed = &state.heap;
    let terminal = observed
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_heap_terminal_missing"));
    let ready = &observed.ready;
    let [before, after] = &state.reply_frames[heap_index];
    if !observed.heap_qualified(state)
        || ready.verified_zero_bytes != loader_heap_bytes
        || ready.byte_length != loader_heap_bytes
        || ready.base != state.boundaries[heap_index].result_bits
        || after[0] != ready.base
        || before[1..] != after[1..]
        // The heap's immediate successor is always call 32. Its frame
        // stays terminal only in the launch that stops before the copy.
        || state.terminal_frames != [state.reply_frames[state.caller_returns as usize][0]; 2]
        || !state.path_copies[heap_index].is_clear()
        || !state.path_copies[heap_index + 1].is_clear()
        || !ready
            .paths
            .iter()
            .zip(&terminal.paths)
            .all(|(a, b)| preserved_path(a, b, true))
        || observed.entry_after_detach != Some(0)
        || !state.scratch_is_clear()
    {
        fail("loader_heap_observation_identity");
    }
    emit_placement(
        serial,
        state.scenario,
        observed,
        observed.staged.as_ref().unwrap(),
        terminal,
        state.mapping_zero.ready.candidate_root,
    );
}

fn emit_placement(
    serial: &mut serial_port,
    scenario: u64,
    observed: &anonymous_observation,
    staged: &staged_placement,
    terminal: &loader_anonymous_terminal_observation,
    primary_root: u64,
) {
    let ready = &observed.ready;
    let heap = ready.sequence == heap_sequence;
    let name = if heap { "heap" } else { "anonymous" };
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.{name}","level":"info","scenario":{scenario},"sequence":{},"next_sequence":{},"result_bits":{},"base":{},"byte_length":{}"#,
        ready.sequence,
        ready.sequence + 1,
        ready.base,
        ready.base,
        ready.byte_length
    );
    if !heap {
        let _ = write!(
            serial,
            r#","stage_attempts":{},"stage_rejections":{},"completion_rejections":{}"#,
            observed.attempts, observed.rejections, observed.completion_rejections
        );
    }
    let _ = write!(
        serial,
        r#","verified_zero_bytes":{},"initial_fnv64":{},"terminal_fnv64":{},"terminal_nonzero_bytes":{}"#,
        ready.verified_zero_bytes, ready.zero_fnv64, terminal.data_fnv64, terminal.nonzero_bytes
    );
    if !heap {
        let _ = write!(
            serial,
            r#","prior_source_fnv64":{}"#,
            ready.prior_source_fnv64
        );
    }
    let _ = write!(
        serial,
        r#","caller_root":{},"primary_root":{},"candidate_root":{},"table_base":{},"data_base":{},"added_data_frames":{},"added_table_frames":{},"added_active_leases":{},"added_bound_leases":{},"parent_slot":{},"entry_before":{},"installed_entry":{},"parent_terminal":{},"entry_after_detach":{}"#,
        ready.caller_root,
        primary_root,
        ready.candidate_root,
        ready.candidate_root,
        ready.data_physical_base,
        ready.data_pages,
        ready.table_frames,
        ready.leases,
        ready.leases,
        ready.base >> 30,
        ready.parent_before,
        ready.parent_ready,
        terminal.parent_terminal,
        observed.entry_after_detach.unwrap()
    );
    for (field, words) in [
        ("ready_paths_hex", ready.paths.as_flattened()),
        ("terminal_paths_hex", terminal.paths.as_flattened()),
        ("prior_paths_hex", ready.prior_paths.as_flattened()),
        (
            if heap {
                "prior_correlation_hex"
            } else {
                "close_correlation_hex"
            },
            ready.close_correlation.as_slice(),
        ),
        ("correlation_hex", ready.correlation.as_slice()),
        ("next_correlation_hex", observed.next_correlation.as_slice()),
    ] {
        if heap && field == "prior_paths_hex" {
            continue;
        }
        let _ = write!(serial, r#","{field}":""#);
        for word in words {
            emit_hex(serial, &word.to_le_bytes());
        }
        let _ = write!(serial, "\"");
    }
    for (field, data) in [
        ("request_hex", staged.request.as_slice()),
        ("service_before_hex", staged.report.as_slice()),
        ("seam_hex", terminal.seam.as_slice()),
    ] {
        let _ = write!(serial, r#","{field}":""#);
        emit_hex(serial, data);
        let _ = write!(serial, "\"");
    }
    if heap {
        let _ = writeln!(
            serial,
            r#","committed":true,"whole_tree_verified":true,"guard_copy_rejected":true,"translations_invalidated":true,"terminal_release":true}}"#
        );
        return;
    }
    let _ = writeln!(
        serial,
        r#","committed":true,"rejection_preserved":true,"whole_tree_verified":true,"source_bytes_preserved":true,"guard_copy_rejected":true,"translations_invalidated":true,"terminal_release":true}}"#
    );
}
