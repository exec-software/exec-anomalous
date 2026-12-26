//! Inert native zero-backing transport and evidence for its sealed completion.

use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    loader_zero_observation, loader_zero_terminal_observation,
};
use anomalous_veil_protocol::source_mapping_execute::source_mapping_retained_context;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_mapping_zero::{
    source_mapping_zero_call, source_mapping_zero_request, zero_words,
};

#[derive(Default)]
pub(super) struct zero_observation {
    pub(super) request: Option<source_mapping_zero_request>,
    pub(super) ready: loader_zero_observation,
    pub(super) terminal: Option<loader_zero_terminal_observation>,
    pub(super) committed: bool,
    pub(super) completion_rejections: u64,
    attempts: u64,
    rejections: u64,
    next_sequence: u64,
}

impl zero_observation {
    pub(super) fn observe_next(&mut self, sequence: u64) {
        if !self.committed
            || self.next_sequence != 0
            || self.ready.sequence.checked_add(1) != Some(sequence)
        {
            fail("loader_zero_next_sequence");
        }
        self.next_sequence = sequence;
    }

    pub(super) fn terminal_allowed(&self, sequence: u64) -> bool {
        self.committed && self.next_sequence == sequence && sequence == 16
    }

    pub(super) fn qualified(&self, scenario: u64) -> bool {
        if matches!(scenario, 11..=last_scenario) {
            self.committed
                && self.request.is_some_and(|request| request.sequence() == 15)
                && self.ready.sequence == 15
                && self.next_sequence == 16
                && self.attempts == 7
                && self.rejections == 6
                && self.completion_rejections == 3
        } else {
            self.request.is_none()
                && self.ready.sequence == 0
                && self.terminal.is_none()
                && !self.committed
                && self.next_sequence == 0
                && self.attempts == 0
                && self.rejections == 0
                && self.completion_rejections == 0
        }
    }
}

impl runtime {
    /// Authenticate the real retained history before staging or completing.
    /// The sealed owner repeats independent binding and frame validation.
    pub(super) fn zero_history_valid(&self) -> bool {
        let Some(write) = self.mapping_write.request else {
            return false;
        };
        let Some(pending) = self.pending.as_ref() else {
            return false;
        };
        let ready = &self.mapping_write.ready;
        let correlation = pending.correlation_words();
        matches!(self.scenario, 11..=last_scenario)
            && self.sequence == 15
            && self.raw_calls == 15
            && self.last_committed == 14
            && self.mapping_lifetime.qualified(self.scenario)
            && self.mapping_execute.qualified(self.scenario)
            && self.retained_reply.qualified(self.scenario)
            // The explicit RW14 replay probe runs before op34 staging.
            && self.mapping_write.qualified(self.scenario)
            && self.mapping_write.terminal_allowed(self.sequence)
            && self.mapping_creation.is_some_and(|creation| creation.sequence() == 11)
            && self.mapping_execute.request == Some(write.previous_execute())
            && ready.sequence == write.sequence()
            && ready.base == write.base()
            && ready.byte_length == write.byte_length()
            && ready.source_offset == write.source_offset()
            && ready.destination_offset == write.destination_offset()
            && ready.initialized_source_fnv64 == ready.initialized_destination_fnv64
            && write.binding() == self.require_file_binding()
            && write.handle().incarnation() == self.incarnation
            && ready.correlation == self.reply_correlations[13]
            && self.boundaries[13].sequence == ready.sequence
            && self.boundaries[13].result_bits == ready.base
            && correlation[..2] == ready.correlation[..2]
            && correlation[2] > ready.correlation[2]
            && correlation == self.reply_correlations[14]
    }

    #[inline(never)]
    pub(super) fn mapping_zero_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !self.authenticated_request(self.sequence)
            || self.waiting.is_some()
            || interrupts::interrupts_enabled()
            || !self.file_proof_complete
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
            || self.execute_bytes != [0; 96]
        {
            fail("loader_zero_phase");
        }
        let caller = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_zero_frame_owner");
        }
        // SAFETY: The current authenticated call owns the entire suspended frame.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[self.raw_calls as usize - 1][0] {
            fail("loader_zero_pending_frame");
        }
        let sequence = self.sequence;
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let invocation = self.request;
        let acknowledged = self.last_committed;
        self.mapping_zero.attempts += 1;
        let arguments = [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ];
        let result = (|| -> Result<(u64, u64), native_status> {
            if !self.zero_history_valid()
                || self.mapping_zero.request.is_some()
                || self.mapping_zero.committed
                || self.deliveries[self.delivery_index].staged
            {
                return Err(native_status::invalid);
            }
            let transport = source_mapping_zero_call::decode(sequence, arguments)?;
            let copied = self.execution.copy_from_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                transport.address(),
                &mut self.execute_bytes,
            );
            let words = if copied.is_ok() {
                zero_words(self.execute_bytes)
            } else {
                [0; 12]
            };
            for byte in &mut self.execute_bytes {
                // SAFETY: Exclusive initialized retained supervisor scratch.
                unsafe { ptr::write_volatile(byte, 0) };
            }
            copied.map_err(|_| native_status::bad_copy)?;
            let retained_context = source_mapping_retained_context::new(
                self.mapping_creation.ok_or(native_status::invalid)?,
                self.require_file_binding(),
                source_mapping_handle::new(1, self.incarnation)?,
            )?;
            let request = source_mapping_zero_request::decode(
                sequence,
                self.require_file_binding(),
                retained_context,
                self.mapping_execute.request.ok_or(native_status::invalid)?,
                self.mapping_write.request.ok_or(native_status::invalid)?,
                words,
            )?;
            // Only supervisor metadata is staged. No owner, page, accounting
            // or completion state can change through this operation.
            self.mapping_zero.request = Some(request);
            Ok((request.page_count(), request.rounded_byte_length()))
        })();
        if !self.authenticated_request(sequence)
            || self.sequence != sequence
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || self.request != invocation
            || self.last_committed != acknowledged
            || self.waiting.is_some()
            || frame_words(unsafe { ptr::read(caller) }) != before
            || self.execute_bytes != [0; 96]
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
        {
            fail("loader_zero_call_effect");
        }
        match result {
            Ok((pages, bytes)) => (0, pages, bytes),
            Err(status) => {
                self.mapping_zero.rejections += 1;
                (status as u64, 0, 0)
            }
        }
    }

    pub(super) fn inspect_zero_terminal(&mut self, allocator: &frame_allocator<'_>) {
        if self.mapping_zero.committed {
            self.mapping_zero.terminal = self
                .execution
                .inspect_loader_zero_terminal(
                    allocator,
                    (&mut self.copy_scratch, &mut self.mapping_readback),
                    &self.mapping_zero.ready,
                )
                .ok();
        }
    }
}

pub(super) fn preserved_path(old: &[u64; 4], new: &[u64; 4], writable: bool) -> bool {
    old.iter().zip(new).enumerate().all(|(depth, (a, b))| {
        let hardware = 0x20 | if writable && depth == 3 { 0x40 } else { 0 };
        (a ^ b) & !hardware == 0 && a & hardware & !b == 0
    })
}

fn emit_words(serial: &mut serial_port, words: &[u64]) {
    for word in words {
        emit_hex(serial, &word.to_le_bytes());
    }
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 11..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let zero = &state.mapping_zero;
    let ready = &zero.ready;
    let terminal = zero
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_zero_terminal"));
    let request = zero.request.unwrap_or_else(|| fail("loader_zero_request"));
    let write = &state.mapping_write.ready;
    let write_terminal = state
        .mapping_write
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_zero_write_history"));
    let execute_terminal = state
        .mapping_execute
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_zero_execute_history"));
    if !zero.qualified(state.scenario)
        || ready.correlation != state.reply_correlations[14]
        || ready.write_epoch != write.mutation_epoch
        || ready.mutation_epoch <= ready.write_epoch
        || ready.caller_root != write.caller_root
        || ready.candidate_root != write.candidate_root
        || ready.base != request.base()
        || ready.byte_length != request.byte_length()
        || ready.rounded_byte_length != request.rounded_byte_length()
        || ready.page_count != request.page_count()
        || ready.replaced_pages != request.replaced_page_count()
        || ready.newly_populated_pages != request.newly_populated_page_count()
        || ready.verified_zero_bytes != ready.rounded_byte_length
        || ready.verified_snapshot_bytes != write.byte_length
        || ready.verified_source_bytes != state.require_file_binding().length()
        || ready.source_fnv64 != state.require_file_binding().fnv64()
        || terminal.source_fnv64 != ready.source_fnv64
        || terminal.destination_fnv64 != write_terminal.destination_fnv64
        || terminal.destination_fnv64 != execute_terminal.destination_fnv64
        || ready.destination_fnv64 != ready.original_before_fnv64
        || !ready
            .paths
            .iter()
            .zip(&terminal.paths)
            .enumerate()
            .all(|(index, (prior, next))| state.prior_path_to_terminal(index, prior, next))
        || terminal.paths[0] != execute_terminal.paths[1]
        || terminal.paths[1] != write_terminal.paths[2]
        || terminal.paths[2] != write_terminal.paths[4]
        || !preserved_path(&write.paths[4], &ready.displaced_paths[0], false)
        || !ready
            .displaced_paths
            .iter()
            .zip(&ready.paths[2..4])
            .all(|(old, new)| {
                // The replaced leaves move from original RO into fresh RW/NX.
                // Their ancestor addresses stay fixed across republication.
                old[..3]
                    .iter()
                    .zip(&new[..3])
                    .enumerate()
                    .all(|(depth, (a, b))| {
                        (a ^ b) & !0x20 == 0 && (depth == 1 || a & 0x20 & !b == 0)
                    })
                    && paging::entry_address(old[3]) != paging::entry_address(new[3])
            })
        || !state.scratch_is_clear()
        || state.mapping_readback != [0; 4096]
        || state.execution.has_loader_mapping()
    {
        fail("loader_zero_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.zero","level":"info","scenario":{},"sequence":{},"next_sequence":{},"write_epoch":{},"epoch":{},"caller_root":{},"candidate_root":{},"base":{},"byte_length":{},"rounded_byte_length":{},"confirmed_pages":{},"replaced_pages":{},"newly_populated_pages":{},"fresh_physical_base":{},"snapshot_physical_base":{},"verified_zero_bytes":{},"verified_snapshot_bytes":{},"verified_source_bytes":{},"source_fnv64":{},"original_before_fnv64":{},"original_destination_fnv64":{},"terminal_original_destination_fnv64":{},"invalidations":2,"attempts":{},"rejections":{},"completion_rejections":{},"write_correlation_hex":""#,
        state.scenario,
        ready.sequence,
        zero.next_sequence,
        ready.write_epoch,
        ready.mutation_epoch,
        ready.caller_root,
        ready.candidate_root,
        ready.base,
        ready.byte_length,
        ready.rounded_byte_length,
        ready.page_count,
        ready.replaced_pages,
        ready.newly_populated_pages,
        ready.fresh_physical_base,
        ready.snapshot_physical_base,
        ready.verified_zero_bytes,
        ready.verified_snapshot_bytes,
        ready.verified_source_bytes,
        ready.source_fnv64,
        ready.original_before_fnv64,
        ready.destination_fnv64,
        terminal.destination_fnv64,
        zero.attempts,
        zero.rejections,
        zero.completion_rejections,
    );
    emit_words(serial, &write.correlation);
    let _ = write!(serial, r#"","correlation_hex":""#);
    emit_words(serial, &ready.correlation);
    let _ = write!(serial, r#"","addresses_hex":""#);
    emit_words(serial, &ready.addresses);
    for (field, paths) in [
        ("displaced_paths_hex", ready.displaced_paths.as_slice()),
        ("paths_ready_hex", ready.paths.as_slice()),
        ("paths_terminal_hex", terminal.paths.as_slice()),
    ] {
        let _ = write!(serial, r#"","{field}":""#);
        for path in paths {
            emit_words(serial, path);
        }
    }
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, &state.reply_frames[14][0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &state.reply_frames[14][1]);
    let _ = writeln!(
        serial,
        r#"","committed":true,"whole_tree_verified":true,"source_bytes_preserved":true,"immutable_bytes_preserved":true,"snapshot_preserved":true,"scratch_cleared":true,"terminal_release":true}}"#
    );
}
