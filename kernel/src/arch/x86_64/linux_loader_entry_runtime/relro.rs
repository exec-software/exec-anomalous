//! A one-use permission reduction on the suspended caller's existing image.
//! The Linux veil selects the request. The kernel owns the physical effect.
use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
pub(super) use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::private_byte_count;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_readonly_observation as witness, readonly_sample,
};
use anomalous_veil_protocol::readonly_stage::{
    readonly_bytes, readonly_pages, readonly_stage_call,
};

pub(super) const sequence: u64 = registration::unavailable_sequence + 1;
const index: usize = sequence as usize - 1;

struct proposal {
    request: [u8; 80],
    report: [u8; 80],
    before: witness,
}

#[derive(Default)]
pub(super) struct observation {
    staged: Option<proposal>,
    pub(super) after: Option<witness>,
    terminal: Option<witness>,
    attempts: u64,
    rejections: u64,
    pub(super) completion_rejections: u64,
}

impl observation {
    pub(super) fn needs_token(&self) -> bool {
        self.staged.is_some() && self.after.is_none()
    }

    pub(super) fn matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.needs_token()
            && self
                .staged
                .as_ref()
                .is_some_and(|staged| staged.before.correlation == authority.correlation_words())
    }

    pub(super) fn before(&self) -> &witness {
        &self.staged.as_ref().unwrap().before
    }
}

impl runtime {
    fn readonly_pending(&self) -> bool {
        self.scenario == 18
            && self.authenticated_request(sequence)
            && self.unavailable_successor()
            && self.raw_calls == sequence
            && self.waiting.is_none()
            && !self.deliveries[self.delivery_index].staged
            && !self.fs.update.is_pending()
            && !self.head.needs_token()
            && !self.tid.needs_token()
            && self.copy.is_clear()
            && self.scratch_is_clear()
    }

    #[inline(never)]
    pub(super) fn readonly_stage(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        let refused = (native_status::invalid as u64, 0, 0);
        if !self.readonly_pending() {
            return refused;
        }
        let caller = self.execution.frame(0).unwrap_or_else(|error| fail(error));
        if !self.execution.frame_owned(0, caller) {
            fail("loader_readonly_frame_owner");
        }
        let request = self.request;
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        // SAFETY: The held scheduler authority binds the complete saved frame.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[index][0] || correlation != self.reply_correlations[index] {
            fail("loader_readonly_pending_frame");
        }
        self.relro.attempts += 1;
        let result = self.propose_readonly(value);
        // SAFETY: Staging does not select a task or move the retained frame.
        if !self.readonly_pending()
            || self.request != request
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_readonly_stage_effect");
        }
        match result {
            Ok(staged) => {
                self.relro.staged = Some(staged);
                (0, sequence, 0)
            }
            Err(_) => {
                self.relro.rejections += 1;
                refused
            }
        }
    }

    fn propose_readonly(&mut self, value: scheduler_frame) -> Result<proposal, native_status> {
        if self.relro.staged.is_some() || self.relro.completion_rejections != 1 {
            return Err(native_status::invalid);
        }
        let address = readonly_stage_call::decode(
            sequence,
            [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ],
        )?
        .address();
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, sequence, sequence - 1)
            || address != self.mapping_write.ready.base
            || self.boundaries[index].arguments[..2] != [address, readonly_bytes]
        {
            return Err(native_status::invalid);
        }
        let before = memory::with_frame_allocator(|allocator| {
            self.execution.inspect_loader_readonly(
                allocator,
                lifetime_context {
                    tasks: &self.tasks,
                    scheduler: &self.scheduler,
                    authorization: self.pending.as_ref().unwrap(),
                    binding: self.file_binding,
                    sequence,
                    incarnation: self.incarnation,
                },
                &self.circles,
                address,
                readonly_sample::capture(&mut self.private_image),
            )
        })
        .unwrap_or_else(|error| fail(error.reason()))?;
        Ok(proposal {
            request: self.request,
            report,
            before,
        })
    }

    pub(super) fn inspect_readonly_reply(&mut self, result: u64) -> bool {
        if result != 0
            || !self.readonly_pending()
            || !self.relro.matches(self.pending.as_ref().unwrap())
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        let staged = self.relro.staged.as_ref().unwrap();
        self.relro.attempts == 3
            && self.relro.rejections == 2
            && self.relro.completion_rejections == 2
            && staged.request == self.request
            && staged.report == report
    }

    pub(super) fn readonly_successor(&self) -> bool {
        self.sequence == sequence + 1
            && self.last_committed == sequence
            && self.raw_calls == self.sequence
            && self.boundaries[index].result_bits == 0
            && self.boundaries[index + 1].fs_base == self.fs.after
            && self.path_copies[index].is_clear()
            && self.relro.after.is_some_and(|after| {
                after.correlation == self.reply_correlations[index]
                    && self.pending.as_ref().is_some_and(|pending| {
                        let next = pending.correlation_words();
                        next == self.reply_correlations[index + 1]
                            && follows(after.correlation, next)
                    })
            })
    }

    #[inline(never)]
    pub(super) fn retire_readonly(&mut self) {
        if !self.readonly_successor() || self.relro.terminal.is_some() {
            fail("loader_readonly_retirement");
        }
        let address = self.relro.before().base;
        let terminal = memory::with_frame_allocator(|allocator| {
            self.execution.inspect_loader_readonly(
                allocator,
                lifetime_context {
                    tasks: &self.tasks,
                    scheduler: &self.scheduler,
                    authorization: self.pending.as_ref().unwrap(),
                    binding: self.file_binding,
                    sequence: self.sequence,
                    incarnation: self.incarnation,
                },
                &self.circles,
                address,
                readonly_sample::compare(&self.private_image, &mut self.copy_scratch),
            )
        })
        .unwrap_or_else(|error| fail(error.reason()));
        for byte in &mut self.private_image {
            // SAFETY: Exclusive initialized snapshot, never shared with a task.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        self.relro.terminal =
            Some(terminal.unwrap_or_else(|_| fail("loader_readonly_terminal_image")));
    }

    pub(super) fn readonly_qualified(&self) -> bool {
        let observed = &self.relro;
        let enabled = self.scenario == 18;
        observed.staged.is_some() == enabled
            && observed.after.is_some() == enabled
            && observed.terminal.is_some() == enabled
            && observed.attempts == if enabled { 3 } else { 0 }
            && observed.rejections == if enabled { 2 } else { 0 }
            && observed.completion_rejections == if enabled { 2 } else { 0 }
            && self.private_image.iter().all(|&byte| byte == 0)
    }

    // In the earlier zero, close and anonymous observations only sample 1
    // names the first private writable page. Follow it through the later
    // permission reduction and the final held request.
    pub(super) fn prior_path_to_terminal(
        &self,
        sample: usize,
        prior: &[u64; 4],
        terminal: &[u64; 4],
    ) -> bool {
        if sample == 1 && self.scenario == 18 {
            return self.relro.staged.as_ref().is_some_and(|staged| {
                preserved_path(prior, &staged.before.paths[0], true)
                    && self
                        .relro
                        .terminal
                        .is_some_and(|end| end.paths[0] == *terminal)
            });
        }
        preserved_path(prior, terminal, sample != 0)
    }
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.scenario != 18 || state.fault_vector != 0 {
        return;
    }
    let observed = &state.relro;
    let staged = observed
        .staged
        .as_ref()
        .unwrap_or_else(|| fail("loader_readonly_stage_missing"));
    let before = &staged.before;
    let after = observed
        .after
        .as_ref()
        .unwrap_or_else(|| fail("loader_readonly_reply_missing"));
    let terminal = observed
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_readonly_terminal_missing"));
    let write = state.mapping_write.terminal.as_ref().unwrap();
    let previous = state.reply_correlations[index - 1];
    let [saved, returned] = &state.reply_frames[index];
    if !state.readonly_qualified()
        || state.execution.has_loader_mapping()
        || before.caller_root != write.caller_root
        || before.candidate_root != write.candidate_root
        || before.base != write.base
        || terminal.base != before.base
        || terminal.caller_root != before.caller_root
        || terminal.candidate_root != before.candidate_root
        || before.correlation != state.reply_correlations[index]
        || !follows(previous, before.correlation)
        || !follows(after.correlation, terminal.correlation)
        || terminal.correlation != state.reply_correlations[index + 1]
        || before.digest != after.digest
        || after.digest != terminal.digest
        || terminal.paths[0] != write.paths[2]
        || terminal.paths[5] != write.paths[3]
        || !after
            .paths
            .iter()
            .zip(&terminal.paths)
            .enumerate()
            .all(|(i, (a, b))| preserved_path(a, b, i as u64 >= readonly_pages))
        || returned[0] != 0
        || saved[1..] != returned[1..]
        || state.terminal_frames != [state.reply_frames[index + 1][0]; 2]
        || !state.path_copies[index + 1].is_clear()
    {
        fail("loader_readonly_evidence");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.relro","level":"info","scenario":{},"sequence":{sequence},"next_sequence":{},"base":{},"byte_length":{readonly_bytes},"caller_root":{},"candidate_root":{},"fs_base":{},"result_bits":{},"protected_pages":{readonly_pages},"writable_pages":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":{},"verified_bytes":{private_byte_count},"before_fnv64":{},"after_fnv64":{},"terminal_fnv64":{},"invalidations":1"#,
        state.scenario,
        sequence + 1,
        before.base,
        before.caller_root,
        before.candidate_root,
        state.boundaries[index].fs_base,
        returned[0],
        write.page_count - readonly_pages,
        observed.attempts,
        observed.rejections,
        observed.completion_rejections,
        before.digest,
        after.digest,
        terminal.digest
    );
    for (key, words) in [
        ("previous_correlation_hex", &previous[..]),
        ("correlation_hex", &before.correlation[..]),
        ("next_correlation_hex", &terminal.correlation[..]),
        ("paths_before_hex", before.paths.as_flattened()),
        ("paths_after_hex", after.paths.as_flattened()),
        ("paths_terminal_hex", terminal.paths.as_flattened()),
    ] {
        let _ = write!(serial, r#","{key}":""#);
        for word in words {
            emit_hex(serial, &word.to_le_bytes());
        }
        let _ = write!(serial, "\"");
    }
    registration::emit_field(serial, "request_hex", &staged.request);
    registration::emit_field(serial, "service_before_hex", &staged.report);
    let _ = writeln!(
        serial,
        r#","committed":true,"bytes_preserved":true,"mapping_released":true}}"#
    );
}
