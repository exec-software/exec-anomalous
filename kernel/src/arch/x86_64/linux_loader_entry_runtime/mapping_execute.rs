//! Fresh native execution invocation for the retained Linux loader source.
//! Foreign flags, descriptors and source-offset policy stay in userspace.

use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    execute_context, loader_execute_observation,
};
use anomalous_veil_protocol::source_mapping_execute::{
    execute_words, source_mapping_execute_call, source_mapping_execute_request,
    source_mapping_retained_context,
};
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;

#[derive(Default)]
pub(super) struct execute_observation {
    pub(super) request: Option<source_mapping_execute_request>,
    pub(super) ready: Option<loader_execute_observation>,
    pub(super) terminal: Option<loader_execute_observation>,
    pub(super) committed: bool,
    next_sequence: u64,
    attempts: u64,
    rejections: u64,
    pub(super) resume_rejections: u64,
}

impl execute_observation {
    pub(super) fn observe_next(&mut self, sequence: u64) {
        if !self.committed
            || self.next_sequence != 0
            || self
                .ready
                .is_none_or(|ready| ready.sequence.checked_add(1) != Some(sequence))
        {
            fail("loader_execute_next_sequence");
        }
        self.next_sequence = sequence;
    }

    pub(super) fn qualified(&self, scenario: u64) -> bool {
        if matches!(scenario, 8..=last_scenario) {
            self.committed
                && self.request.is_some_and(|request| request.sequence() == 12)
                && self.next_sequence == 13
                && self.attempts == 7
                && self.rejections == 6
                && self.resume_rejections == 1
                && self
                    .ready
                    .is_some_and(|ready| ready.creation_sequence == 11 && ready.sequence == 12)
        } else {
            self.request.is_none()
                && self.ready.is_none()
                && self.terminal.is_none()
                && !self.committed
                && self.next_sequence == 0
                && self.attempts == 0
                && self.rejections == 0
                && self.resume_rejections == 0
        }
    }

    pub(super) fn terminal_allowed(&self, sequence: u64) -> bool {
        self.committed && self.next_sequence == sequence && sequence == 13
    }
}

impl runtime {
    #[inline(never)]
    pub(super) fn mapping_execute_call(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !self.authenticated_request(self.sequence)
            || self.waiting.is_some()
            || interrupts::interrupts_enabled()
            || !self.file_proof_complete
            || !self.scratch_is_clear()
            || self.mapping_readback.iter().any(|b| *b != 0)
            || self.execute_bytes != [0; 96]
        {
            fail("loader_execute_phase");
        }
        let caller = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_execute_frame_owner");
        }
        // SAFETY: Exact retained frame of the authenticated suspended caller.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[self.raw_calls as usize - 1][0] {
            fail("loader_execute_pending_frame");
        }
        let sequence = self.sequence;
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let invocation = self.request;
        self.mapping_execute.attempts += 1;
        let arguments = [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ];
        let result = (|| -> Result<(u64, u64), native_status> {
            if !matches!(self.scenario, 8..=last_scenario)
                || self.sequence != 12
                || self.mapping_execute.ready.is_some()
                || self.mapping_execute.committed
                || !self.mapping_lifetime.qualified(self.scenario)
                || self.deliveries[self.delivery_index].staged
            {
                return Err(native_status::invalid);
            }
            let transport = source_mapping_execute_call::decode(sequence, arguments)?;
            let copied = self.execution.copy_from_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                transport.address(),
                &mut self.execute_bytes,
            );
            // Decode only the complete private copy. Even a failed copy wipes
            // the whole bounded scratch before any ordinary native return.
            let words = if copied.is_ok() {
                execute_words(self.execute_bytes)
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
            let request = source_mapping_execute_request::decode(
                sequence,
                self.require_file_binding(),
                retained_context,
                words,
            )?;
            let context = execute_context {
                tasks: &self.tasks,
                scheduler: &self.scheduler,
                authorization: self.pending.as_ref().unwrap(),
                binding: self.require_file_binding(),
                sequence,
                incarnation: self.incarnation,
            };
            let observation = memory::with_frame_allocator(|allocator| {
                self.execution.prepare_loader_mapping_execute(
                    allocator,
                    context,
                    &self.circles,
                    request,
                    (&mut self.copy_scratch, &mut self.mapping_readback),
                )
            })
            .unwrap_or_else(|e| fail(e.reason()))?;
            self.mapping_execute.ready = Some(observation);
            self.mapping_execute.request = Some(request);
            Ok((observation.page_count, observation.byte_length))
        })();
        if !self.authenticated_request(sequence)
            || self.sequence != sequence
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || self.request != invocation
            || self.waiting.is_some()
            || frame_words(unsafe { ptr::read(caller) }) != before
            || self.execute_bytes != [0; 96]
            || !self.scratch_is_clear()
            || self.mapping_readback.iter().any(|b| *b != 0)
        {
            fail("loader_execute_call_effect");
        }
        match result {
            Ok((pages, bytes)) => (0, pages, bytes),
            Err(status) => {
                self.mapping_execute.rejections += 1;
                (status as u64, 0, 0)
            }
        }
    }

    pub(super) fn inspect_execute_terminal(&mut self, allocator: &frame_allocator<'_>) {
        if self.mapping_execute.ready.is_some() {
            // An uncertain transaction may no longer be inspectable. Preserve
            // that absence as failed evidence and still reach the owner's
            // verified terminal withdrawal; inspection never permits release.
            self.mapping_execute.terminal = self
                .execution
                .inspect_loader_execute(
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
    if !matches!(state.scenario, 8..=last_scenario) {
        return;
    }
    if state.fault_vector != 0 {
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.execute_fault","level":"error","scenario":{},"vector":{},"error_code":{},"cr2":{},"frame_hex":""#,
            state.scenario, state.fault_vector, state.fault_frame[16], state.fault_cr2
        );
        emit_words(serial, &state.fault_frame);
        let _ = writeln!(serial, r#""}}"#);
        return;
    }
    let ready = state
        .mapping_execute
        .ready
        .unwrap_or_else(|| fail("loader_execute_missing_ready"));
    let terminal = state
        .mapping_execute
        .terminal
        .unwrap_or_else(|| fail("loader_execute_missing_terminal"));
    if !state.mapping_execute.qualified(state.scenario)
        || terminal.creation_sequence != ready.creation_sequence
        || terminal.sequence != ready.sequence
        || terminal.creation_correlation != ready.creation_correlation
        || terminal.correlation != ready.correlation
        || terminal.mutation_epoch != ready.mutation_epoch
        || terminal.caller_root != ready.caller_root
        || terminal.candidate_root != ready.candidate_root
        || terminal.base != ready.base
        || terminal.byte_length != ready.byte_length
        || terminal.source_offset != ready.source_offset
        || terminal.page_count != ready.page_count
        || terminal.verified_bytes != state.require_file_binding().length()
        || terminal.source_fnv64 != state.require_file_binding().fnv64()
        || ready.destination_fnv64 != state.require_file_binding().fnv64()
        || if matches!(state.scenario, 10..=last_scenario) {
            state
                .mapping_write
                .terminal
                .as_ref()
                .is_none_or(|write| terminal.destination_fnv64 != write.destination_fnv64)
        } else {
            terminal.destination_fnv64 != state.require_file_binding().fnv64()
        }
        || terminal.addresses != ready.addresses
        || !state.scratch_is_clear()
        || state.mapping_readback != [0; 4096]
        || state.execution.has_loader_mapping()
    {
        fail("loader_execute_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.execute","level":"info","scenario":{},"creation_sequence":{},"sequence":{},"epoch":{},"caller_root":{},"candidate_root":{},"base":{},"byte_length":{},"source_offset":{},"confirmed_pages":{},"invalidations":2,"committed":true,"verified_bytes":{},"source_fnv64":{},"destination_fnv64":{},"attempts":{},"rejections":{},"resume_rejections":{},"creation_correlation_hex":""#,
        state.scenario,
        terminal.creation_sequence,
        terminal.sequence,
        terminal.mutation_epoch,
        terminal.caller_root,
        terminal.candidate_root,
        terminal.base,
        terminal.byte_length,
        terminal.source_offset,
        terminal.page_count,
        terminal.verified_bytes,
        terminal.source_fnv64,
        ready.destination_fnv64,
        state.mapping_execute.attempts,
        state.mapping_execute.rejections,
        state.mapping_execute.resume_rejections
    );
    emit_words(serial, &terminal.creation_correlation);
    let _ = write!(serial, r#"","correlation_hex":""#);
    emit_words(serial, &terminal.correlation);
    let _ = write!(serial, r#"","addresses_hex":""#);
    emit_words(serial, &terminal.addresses);
    let _ = write!(serial, r#"","paths_ready_hex":""#);
    for path in &ready.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","paths_terminal_hex":""#);
    for path in &terminal.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","creation_frame_hex":""#);
    emit_frame(serial, &state.reply_frames[10][0]);
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, &state.reply_frames[11][0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &state.reply_frames[11][1]);
    let _ = write!(serial, "\"");
    if matches!(state.scenario, 10..=last_scenario) {
        let _ = write!(
            serial,
            r#", "terminal_destination_fnv64":{}"#,
            terminal.destination_fnv64
        );
    }
    let _ = writeln!(
        serial,
        r#", "whole_tree_verified":true,"source_bytes_preserved":true,"scratch_cleared":true,"terminal_release":true}}"#
    );
}
