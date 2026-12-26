//! Inert native write transport followed by the real sealed completion.
//! Linux flags, descriptors and range recognition remain in userspace.

use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::loader_write_observation;
use anomalous_veil_protocol::source_mapping_execute::source_mapping_retained_context;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_mapping_write::{
    source_mapping_write_call, source_mapping_write_request, write_words,
};

#[derive(Default)]
pub(super) struct write_observation {
    pub(super) request: Option<source_mapping_write_request>,
    pub(super) ready: loader_write_observation,
    pub(super) terminal: Option<loader_write_observation>,
    pub(super) committed: bool,
    pub(super) completion_rejections: u64,
    attempts: u64,
    rejections: u64,
    next_sequence: u64,
}

impl write_observation {
    pub(super) fn observe_next(&mut self, sequence: u64) {
        if !self.committed
            || self.next_sequence != 0
            || self.ready.sequence.checked_add(1) != Some(sequence)
        {
            fail("loader_write_next_sequence");
        }
        self.next_sequence = sequence;
    }

    pub(super) fn terminal_allowed(&self, sequence: u64) -> bool {
        self.committed && self.next_sequence == sequence && sequence == 15
    }

    pub(super) fn qualified(&self, scenario: u64) -> bool {
        if matches!(scenario, 10..=last_scenario) {
            self.committed
                && self.request.is_some_and(|request| request.sequence() == 14)
                && self.ready.creation_sequence == 11
                && self.ready.execute_sequence == 12
                && self.ready.sequence == 14
                && self.next_sequence == 15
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
    /// Require supervisor observations of the actual RX and intervening scalar
    /// completion. The public request/history words cannot create this chain.
    /// The shared owner independently authenticates its private history again
    /// while holding the real prepared scheduler reply during completion.
    pub(super) fn write_history_valid(&self) -> bool {
        let Some(execute) = self.mapping_execute.ready.as_ref() else {
            return false;
        };
        let Some(request) = self.mapping_execute.request else {
            return false;
        };
        let Some(after) = self.retained_reply.after.as_ref() else {
            return false;
        };
        let Some(pending) = self.pending.as_ref() else {
            return false;
        };
        let readonly = &self.retained_reply.owner;
        let correlation = pending.correlation_words();
        matches!(self.scenario, 10..=last_scenario)
            && self.sequence == 14
            && self.raw_calls == 14
            && self.last_committed == 13
            && self.mapping_lifetime.qualified(self.scenario)
            && self.mapping_execute.qualified(self.scenario)
            && self.retained_reply.qualified(self.scenario)
            && self.retained_reply.terminal_allowed(self.sequence)
            && self
                .mapping_creation
                .is_some_and(|creation| creation.sequence() == 11)
            && request.sequence() == execute.sequence
            && request.base() == execute.base
            && request.byte_length() == execute.byte_length
            && request.source_offset() == execute.source_offset
            && request.binding() == self.require_file_binding()
            && request.handle().incarnation() == self.incarnation
            && readonly.sequence == 13
            && readonly.correlation == self.reply_correlations[12]
            && readonly.result == self.boundaries[12].result_bits
            && self.boundaries[12].sequence == readonly.sequence
            && retained_reply::preserved(execute, &readonly.execute, false)
            && retained_reply::preserved(&readonly.execute, after, false)
            && correlation[..2] == readonly.correlation[..2]
            && correlation[2] > readonly.correlation[2]
            && correlation == self.reply_correlations[13]
    }

    #[inline(never)]
    pub(super) fn mapping_write_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !self.authenticated_request(self.sequence)
            || self.waiting.is_some()
            || interrupts::interrupts_enabled()
            || !self.file_proof_complete
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
            || self.execute_bytes != [0; 96]
        {
            fail("loader_write_phase");
        }
        let caller = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_write_frame_owner");
        }
        // SAFETY: Exact retained frame of the authenticated suspended caller.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[self.raw_calls as usize - 1][0] {
            fail("loader_write_pending_frame");
        }
        let sequence = self.sequence;
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let invocation = self.request;
        let acknowledged = self.last_committed;
        self.mapping_write.attempts += 1;
        let arguments = [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ];
        let result = (|| -> Result<(u64, u64), native_status> {
            if !self.write_history_valid()
                || self.mapping_write.request.is_some()
                || self.mapping_write.committed
                || self.deliveries[self.delivery_index].staged
            {
                return Err(native_status::invalid);
            }
            let transport = source_mapping_write_call::decode(sequence, arguments)?;
            let copied = self.execution.copy_from_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                transport.address(),
                &mut self.execute_bytes,
            );
            // Decode only a complete private copy. Every ordinary outcome
            // volatile-clears this bounded scratch before native return.
            let words = if copied.is_ok() {
                write_words(self.execute_bytes)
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
            let request = source_mapping_write_request::decode(
                sequence,
                self.require_file_binding(),
                retained_context,
                self.mapping_execute.request.ok_or(native_status::invalid)?,
                words,
            )?;
            // Inert metadata only: no permission store, owner transaction,
            // acknowledgement or scheduler completion occurs under operation 32.
            self.mapping_write.request = Some(request);
            Ok((request.page_count(), request.byte_length()))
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
            fail("loader_write_call_effect");
        }
        match result {
            Ok((pages, bytes)) => (0, pages, bytes),
            Err(status) => {
                self.mapping_write.rejections += 1;
                (status as u64, 0, 0)
            }
        }
    }

    pub(super) fn inspect_write_terminal(&mut self, allocator: &frame_allocator<'_>) {
        if self.mapping_write.committed {
            // Preserve an uncertain inspection as failed evidence and still
            // proceed through verified owner withdrawal; it grants no release.
            self.mapping_write.terminal = self
                .execution
                .inspect_loader_write(
                    allocator,
                    (&mut self.copy_scratch, &mut self.mapping_readback),
                )
                .ok();
        }
    }
}

fn emit_words(serial: &mut serial_port, words: &[u64]) {
    for word in words {
        emit_hex(serial, &word.to_le_bytes());
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 10..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let value = &state.mapping_write;
    let ready = &value.ready;
    let terminal = value
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_write_missing_terminal"));
    let request = value
        .request
        .unwrap_or_else(|| fail("loader_write_missing_request"));
    let readonly = &state.retained_reply.owner;
    if !value.qualified(state.scenario)
        || ready.creation_correlation != state.reply_correlations[10]
        || ready.execute_correlation != state.reply_correlations[11]
        || ready.correlation != state.reply_correlations[13]
        || ready.execute_epoch != readonly.execute.mutation_epoch
        || ready.mutation_epoch <= ready.execute_epoch
        || ready.caller_root != readonly.execute.caller_root
        || ready.candidate_root != readonly.execute.candidate_root
        || ready.base != request.base()
        || ready.byte_length != request.byte_length()
        || ready.source_offset != request.source_offset()
        || ready.destination_offset != request.destination_offset()
        || ready.initialized_bytes != request.byte_length()
        || ready.initialized_source_fnv64 != ready.initialized_destination_fnv64
        || ready.page_count != request.page_count()
        || ready.verified_bytes != state.require_file_binding().length()
        || ready.immutable_bytes != state.require_file_binding().length()
        || ready.mutable_bytes != 0
        || ready.source_fnv64 != state.require_file_binding().fnv64()
        || terminal.creation_sequence != ready.creation_sequence
        || terminal.execute_sequence != ready.execute_sequence
        || terminal.sequence != ready.sequence
        || terminal.creation_correlation != ready.creation_correlation
        || terminal.execute_correlation != ready.execute_correlation
        || terminal.correlation != ready.correlation
        || terminal.execute_epoch != ready.execute_epoch
        || terminal.mutation_epoch != ready.mutation_epoch
        || terminal.caller_root != ready.caller_root
        || terminal.candidate_root != ready.candidate_root
        || terminal.base != ready.base
        || terminal.byte_length != ready.byte_length
        || terminal.source_offset != ready.source_offset
        || terminal.destination_offset != ready.destination_offset
        || terminal.initialized_bytes != ready.initialized_bytes
        || terminal.initialized_source_fnv64 != ready.initialized_source_fnv64
        || terminal.page_count != ready.page_count
        || terminal.verified_bytes != ready.verified_bytes
        || terminal.immutable_bytes.checked_add(terminal.mutable_bytes)
            != Some(ready.verified_bytes)
        || terminal.mutable_bytes != ready.byte_length
        || terminal.source_fnv64 != ready.source_fnv64
        || terminal.addresses != ready.addresses
        || !state.scratch_is_clear()
        || state.mapping_readback != [0; 4096]
        || state.execution.has_loader_mapping()
    {
        fail("loader_write_observation_identity");
    }
    // Five samples accompany complete owner verification of every leaf: original
    // creation RO, original RX, RW first/last and upper RO. Samples alone do not
    // establish the six-page transaction or permit Dirty on any other leaf.
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.write","level":"info","scenario":{},"creation_sequence":{},"execute_sequence":{},"readonly_sequence":{},"sequence":{},"next_sequence":{},"execute_epoch":{},"epoch":{},"caller_root":{},"candidate_root":{},"base":{},"byte_length":{},"source_offset":{},"destination_offset":{},"initialized_bytes":{},"initialized_source_fnv64":{},"initialized_destination_fnv64":{},"confirmed_pages":{},"invalidations":2,"verified_bytes":{},"ready_immutable_bytes":{},"ready_mutable_bytes":{},"immutable_bytes":{},"mutable_bytes":{},"source_fnv64":{},"destination_fnv64":{},"terminal_destination_fnv64":{},"attempts":{},"rejections":{},"completion_rejections":{},"creation_correlation_hex":""#,
        state.scenario,
        ready.creation_sequence,
        ready.execute_sequence,
        readonly.sequence,
        ready.sequence,
        value.next_sequence,
        ready.execute_epoch,
        ready.mutation_epoch,
        ready.caller_root,
        ready.candidate_root,
        ready.base,
        ready.byte_length,
        ready.source_offset,
        ready.destination_offset,
        ready.initialized_bytes,
        ready.initialized_source_fnv64,
        ready.initialized_destination_fnv64,
        ready.page_count,
        ready.verified_bytes,
        ready.immutable_bytes,
        ready.mutable_bytes,
        terminal.immutable_bytes,
        terminal.mutable_bytes,
        ready.source_fnv64,
        ready.destination_fnv64,
        terminal.destination_fnv64,
        value.attempts,
        value.rejections,
        value.completion_rejections
    );
    emit_words(serial, &ready.creation_correlation);
    let _ = write!(serial, r#"","execute_correlation_hex":""#);
    emit_words(serial, &ready.execute_correlation);
    let _ = write!(serial, r#"","readonly_correlation_hex":""#);
    emit_words(serial, &readonly.correlation);
    let _ = write!(serial, r#"","correlation_hex":""#);
    emit_words(serial, &ready.correlation);
    let _ = write!(serial, r#"","addresses_hex":""#);
    emit_words(serial, &ready.addresses);
    let _ = write!(serial, r#"","paths_ready_hex":""#);
    for path in &ready.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","paths_terminal_hex":""#);
    for path in &terminal.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, &state.reply_frames[13][0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &state.reply_frames[13][1]);
    let _ = writeln!(
        serial,
        r#"","committed":true,"whole_tree_verified":true,"source_bytes_preserved":true,"immutable_bytes_preserved":true,"zero_slack_preserved":true,"source_independent":true,"scratch_cleared":true,"terminal_release":true}}"#
    );
}
