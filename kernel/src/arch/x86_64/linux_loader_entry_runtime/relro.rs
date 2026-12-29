//! One-use permission reductions on the suspended caller’s retained images.
//! The Linux veil selects the request. The kernel owns the physical effect.
use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
pub(super) use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::readonly_target as target;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_readonly_observation as witness, readonly_restoration, readonly_sample,
};
use anomalous_veil_protocol::readonly_stage::readonly_stage_call;

pub(super) const sequence: u64 = target::private.sequence();
pub(super) const executable_sequence: u64 = target::executable.sequence();
pub(super) const interpreter_sequence: u64 = target::interpreter.sequence();

pub(super) fn target_for(scenario: u64, held: u64) -> Option<target> {
    match held {
        sequence if scenario >= 18 => Some(target::private),
        executable_sequence if scenario >= 19 => Some(target::executable),
        interpreter_sequence if scenario >= 20 => Some(target::interpreter),
        _ => None,
    }
}

// All image snapshots live in BSS. They overlap in lifetime from the second
// proposal through the final held call and must never share a buffer.
pub(super) struct images {
    private: [u8; target::private.image_bytes()],
    executable: [u8; target::executable.image_bytes()],
    interpreter: [u8; target::interpreter.image_bytes()],
    // Test-only journal for the writable interpreter load, including the
    // initialized page. The runtime zeros this in place, off the kernel stack.
    #[cfg(feature = "android_linker_test")]
    pub(super) android_data:
        [[u8; 4096]; crate::arch::x86_64::linux_loader_plan::android_bss_span::pages],
}

#[cfg(feature = "android_linker_test")]
impl images {
    // Linux and Android are mutually exclusive launches. Reuse the six
    // and four-page BSS buffers for the relocated interpreter, keeping
    // every byte off the kernel stack and out of the serial transcript.
    pub(super) fn android_pages(&mut self) -> impl Iterator<Item = &mut [u8]> {
        const { assert!(target::private.image_bytes() + target::interpreter.image_bytes() == 40960) };
        self.private
            .chunks_exact_mut(4096)
            .chain(self.interpreter.chunks_exact_mut(4096))
    }

    pub(super) fn android_cleared(&self) -> bool {
        self.private
            .iter()
            .chain(&self.interpreter)
            .chain(self.android_data.iter().flatten())
            .all(|byte| *byte == 0)
    }
}

impl images {
    pub(super) fn buffer(&mut self, region: target) -> &mut [u8] {
        match region {
            target::private => &mut self.private,
            target::executable => &mut self.executable,
            target::interpreter => &mut self.interpreter,
        }
    }
}

pub(super) struct observations {
    pub(super) private: observation,
    pub(super) executable: observation,
    pub(super) interpreter: observation,
    executable_base: u64,
    interpreter_base: u64,
    restored: Option<readonly_restoration>,
}

impl observations {
    pub(super) fn new(executable_base: u64, interpreter_base: u64) -> Self {
        Self {
            private: observation::default(),
            executable: observation::default(),
            interpreter: observation::default(),
            executable_base,
            interpreter_base,
            restored: None,
        }
    }

    pub(super) fn get(&self, region: target) -> &observation {
        match region {
            target::private => &self.private,
            target::executable => &self.executable,
            target::interpreter => &self.interpreter,
        }
    }

    pub(super) fn get_mut(&mut self, region: target) -> &mut observation {
        match region {
            target::private => &mut self.private,
            target::executable => &mut self.executable,
            target::interpreter => &mut self.interpreter,
        }
    }

    pub(super) fn needs_token(&self) -> bool {
        self.private.needs_token()
            || self.executable.needs_token()
            || self.interpreter.needs_token()
    }
}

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
    fn readonly_pending(&self, region: target) -> bool {
        target_for(self.scenario, self.sequence) == Some(region)
            && self.authenticated_request(region.sequence())
            && match region {
                target::private => self.unavailable_successor(),
                target::executable => self.readonly_successor(target::private),
                target::interpreter => self.readonly_successor(target::executable),
            }
            && self.raw_calls == region.sequence()
            && self.waiting.is_none()
            && !self.deliveries[self.delivery_index].staged
            && !self.fs.update.is_pending()
            && !self.head.needs_token()
            && !self.tid.needs_token()
            && self.copy.is_clear()
            && self.scratch_is_clear()
    }

    #[inline(never)]
    pub(super) fn readonly_stage(
        &mut self,
        region: target,
        value: scheduler_frame,
    ) -> (u64, u64, u64) {
        let refused = (native_status::invalid as u64, 0, 0);
        if !self.readonly_pending(region) {
            return refused;
        }
        let index = region.sequence() as usize - 1;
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
        self.relro.get_mut(region).attempts += 1;
        let result = self.propose_readonly(region, value);
        // SAFETY: Staging does not select a task or move the retained frame.
        if !self.readonly_pending(region)
            || self.request != request
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_readonly_stage_effect");
        }
        match result {
            Ok(staged) => {
                self.relro.get_mut(region).staged = Some(staged);
                (0, region.sequence(), 0)
            }
            Err(_) => {
                self.relro.get_mut(region).rejections += 1;
                refused
            }
        }
    }

    fn propose_readonly(
        &mut self,
        region: target,
        value: scheduler_frame,
    ) -> Result<proposal, native_status> {
        let observed = self.relro.get(region);
        if observed.staged.is_some() || observed.completion_rejections != 1 {
            return Err(native_status::invalid);
        }
        let held = region.sequence();
        let arguments = [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ];
        let (address, expected) = match region {
            target::private => (
                readonly_stage_call::decode(held, arguments)?.address(),
                self.mapping_write.ready.base,
            ),
            target::executable => (
                readonly_stage_call::decode_executable(held, arguments)?.address(),
                self.relro.executable_base,
            ),
            target::interpreter => (
                readonly_stage_call::decode_interpreter(held, arguments)?.address(),
                self.relro.interpreter_base,
            ),
        };
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, held, held - 1)
            || address != expected
            || self.boundaries[held as usize - 1].arguments[..2]
                != [address, region.protected_pages() * paging::page_size]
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
                    binding: self.require_file_binding(),
                    sequence: held,
                    incarnation: self.incarnation,
                },
                &self.circles,
                region,
                address,
                readonly_sample::capture(self.readonly_images.buffer(region)),
            )
        })
        .unwrap_or_else(|error| fail(error.reason()))?;
        Ok(proposal {
            request: self.request,
            report,
            before,
        })
    }

    pub(super) fn inspect_readonly_reply(&mut self, region: target, result: u64) -> bool {
        if result != 0
            || !self.readonly_pending(region)
            || !self
                .relro
                .get(region)
                .matches(self.pending.as_ref().unwrap())
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        let observed = self.relro.get(region);
        let staged = observed.staged.as_ref().unwrap();
        observed.attempts == 3
            && observed.rejections == 2
            && observed.completion_rejections == 2
            && staged.request == self.request
            && staged.report == report
    }

    pub(super) fn readonly_successor(&self, region: target) -> bool {
        let index = region.sequence() as usize - 1;
        self.sequence == region.sequence() + 1
            && self.last_committed == region.sequence()
            && self.raw_calls == self.sequence
            && self.boundaries[index].result_bits == 0
            && self.boundaries[index + 1].fs_base == self.fs.after
            && self.path_copies[index].is_clear()
            && self.relro.get(region).after.is_some_and(|after| {
                after.correlation == self.reply_correlations[index]
                    && self.pending.as_ref().is_some_and(|pending| {
                        let next = pending.correlation_words();
                        next == self.reply_correlations[index + 1]
                            && follows(after.correlation, next)
                    })
            })
    }

    #[inline(never)]
    pub(super) fn retire_readonly(&mut self, region: target) {
        if !self.registration_terminal_allowed() || self.relro.get(region).terminal.is_some() {
            fail("loader_readonly_retirement");
        }
        let address = self.relro.get(region).before().base;
        let binding = self.require_file_binding();
        let bytes = self.readonly_images.buffer(region);
        let terminal = memory::with_frame_allocator(|allocator| {
            self.execution.inspect_loader_readonly(
                allocator,
                lifetime_context {
                    tasks: &self.tasks,
                    scheduler: &self.scheduler,
                    authorization: self.pending.as_ref().unwrap(),
                    binding,
                    sequence: self.sequence,
                    incarnation: self.incarnation,
                },
                &self.circles,
                region,
                address,
                readonly_sample::terminal(
                    &bytes[..region.terminal_bytes(self.sequence)],
                    &mut self.copy_scratch,
                ),
            )
        })
        .unwrap_or_else(|error| fail(error.reason()));
        for byte in bytes {
            // SAFETY: Exclusive initialized snapshot, never shared with a task.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        self.relro.get_mut(region).terminal =
            Some(terminal.unwrap_or_else(|_| fail("loader_readonly_terminal_image")));
    }

    pub(super) fn readonly_qualified(&self) -> bool {
        let qualified = |observed: &observation, enabled| {
            observed.staged.is_some() == enabled
                && observed.after.is_some() == enabled
                && observed.terminal.is_some() == enabled
                && observed.attempts == if enabled { 3 } else { 0 }
                && observed.rejections == if enabled { 2 } else { 0 }
                && observed.completion_rejections == if enabled { 2 } else { 0 }
        };
        qualified(&self.relro.private, self.scenario >= 18)
            && qualified(&self.relro.executable, self.scenario >= 19)
            && qualified(&self.relro.interpreter, self.scenario >= 20)
            && self
                .readonly_images
                .private
                .iter()
                .chain(&self.readonly_images.executable)
                .chain(&self.readonly_images.interpreter)
                .all(|&byte| byte == 0)
    }

    #[inline(never)]
    pub(super) fn withdraw_launch_readonly(&mut self, allocator: &frame_allocator<'_>) {
        if self.scenario < 19 {
            return;
        }
        if self.terminal != [true; 3]
            || self.pending.is_some()
            || self.waiting.is_some()
            || self.relro.restored.is_some()
            || !self.identities.iter().all(|&id| {
                self.tasks.snapshot(id).is_ok_and(|task| {
                    matches!(task.state(), task_state::faulted | task_state::exited)
                })
            })
        {
            fail("loader_executable_withdraw_context");
        }
        let terminal = self
            .relro
            .executable
            .terminal
            .as_ref()
            .unwrap_or_else(|| fail("loader_executable_terminal_missing"));
        // SAFETY: All tasks have retired on the bootstrap continuation.
        // The anonymous edge is gone. No selection precedes primary teardown.
        self.relro.restored = Some(
            unsafe {
                self.execution.withdraw_loader_launch_readonly(
                    allocator,
                    terminal,
                    self.relro.interpreter.terminal.as_ref(),
                )
            }
            .unwrap_or_else(|_| fail("loader_executable_withdraw")),
        );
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
        if sample == 1 && self.scenario >= 18 {
            return self.relro.private.staged.as_ref().is_some_and(|staged| {
                preserved_path(prior, &staged.before.paths()[0], true)
                    && self
                        .relro
                        .private
                        .terminal
                        .is_some_and(|end| end.paths()[0] == *terminal)
            });
        }
        preserved_path(prior, terminal, sample != 0)
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.fault_vector == 0 && state.scenario >= 18 {
        emit_region(state, serial, target::private);
        if state.scenario >= 19 {
            emit_region(state, serial, target::executable);
        }
        if state.scenario >= 20 {
            emit_region(state, serial, target::interpreter);
        }
    }
}

#[inline(never)]
fn emit_region(state: &runtime, serial: &mut serial_port, region: target) {
    let observed = state.relro.get(region);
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
    let held = region.sequence();
    let index = held as usize - 1;
    let previous = state.reply_correlations[index - 1];
    let next = state.reply_correlations[index + 1];
    let last = state.raw_calls as usize - 1;
    let [saved, returned] = &state.reply_frames[index];
    let protected = region.protected_pages();
    let length = protected * paging::page_size;
    let verified = region.image_bytes();
    let terminal_bytes = region.terminal_bytes(state.raw_calls);
    let digest = |sample: &witness| {
        if terminal_bytes == verified {
            sample.digest
        } else {
            sample.protected_digest
        }
    };
    if !state.readonly_qualified()
        || state.execution.has_loader_mapping()
        || before.caller_root != write.caller_root
        || before.target() != region
        || after.target() != region
        || terminal.target() != region
        || terminal.base != before.base
        || terminal.caller_root != before.caller_root
        || terminal.candidate_root != before.candidate_root
        || before.correlation != state.reply_correlations[index]
        || !follows(previous, before.correlation)
        || !follows(after.correlation, next)
        || terminal.correlation != state.reply_correlations[last]
        || before.digest != after.digest
        || digest(before) != digest(after)
        || digest(after) != terminal.digest
        || !after
            .paths()
            .iter()
            .zip(terminal.paths())
            .enumerate()
            .all(|(i, (a, b))| preserved_path(a, b, i as u64 >= protected))
        || returned[0] != 0
        || saved[1..] != returned[1..]
        || state.terminal_frames != [state.reply_frames[last][0]; 2]
        || !state.path_copies[index + 1].is_clear()
    {
        fail("loader_readonly_evidence");
    }
    let name = match region {
        target::private => {
            if before.base != write.base
                || before.candidate_root != Some(write.candidate_root)
                || terminal.paths()[0] != write.paths[2]
                || terminal.paths()[5] != write.paths[3]
            {
                fail("loader_readonly_private_evidence");
            }
            "relro"
        }
        target::executable => {
            if before.base != state.relro.executable_base
                || before.candidate_root.is_some()
                || state.relro.restored.is_none()
            {
                fail("loader_readonly_executable_evidence");
            }
            "executable_relro"
        }
        target::interpreter => {
            if before.base != state.relro.interpreter_base
                || before.candidate_root.is_some()
                || state
                    .relro
                    .restored
                    .as_ref()
                    .is_none_or(|restored| restored.interpreter.is_none())
            {
                fail("loader_readonly_interpreter_evidence");
            }
            "interpreter_relro"
        }
    };
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.{name}","level":"info","scenario":{},"sequence":{held},"next_sequence":{},"base":{},"byte_length":{length},"caller_root":{}"#,
        state.scenario,
        held + 1,
        before.base,
        before.caller_root
    );
    if let Some(root) = before.candidate_root {
        let _ = write!(serial, r#","candidate_root":{root}"#);
    }
    let _ = write!(
        serial,
        r#","fs_base":{},"result_bits":{},"protected_pages":{protected},"writable_pages":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":{},"verified_bytes":{verified},"before_fnv64":{},"after_fnv64":{},"terminal_fnv64":{},"invalidations":1"#,
        state.boundaries[index].fs_base,
        returned[0],
        before.paths().len() as u64 - protected,
        observed.attempts,
        observed.rejections,
        observed.completion_rejections,
        digest(before),
        digest(after),
        terminal.digest
    );
    if terminal_bytes != verified {
        let _ = write!(serial, r#","terminal_verified_bytes":{}"#, terminal_bytes);
    }
    for (key, words) in [
        ("previous_correlation_hex", &previous[..]),
        ("correlation_hex", &before.correlation[..]),
        ("next_correlation_hex", &next[..]),
        ("paths_before_hex", before.paths().as_flattened()),
        ("paths_after_hex", after.paths().as_flattened()),
        ("paths_terminal_hex", terminal.paths().as_flattened()),
    ] {
        emit_words(serial, key, words);
    }
    if region != target::private {
        let restored = state.relro.restored.as_ref().unwrap();
        let paths = match region {
            target::executable => restored.executable.as_flattened(),
            target::interpreter => restored.interpreter.as_ref().unwrap().as_flattened(),
            target::private => unreachable!(),
        };
        emit_words(serial, "paths_restored_hex", paths);
        let _ = write!(serial, r#","restored":true"#);
    }
    registration::emit_field(serial, "request_hex", &staged.request);
    registration::emit_field(serial, "service_before_hex", &staged.report);
    let _ = writeln!(
        serial,
        r#","committed":true,"bytes_preserved":true,"mapping_released":true}}"#
    );
}

pub(super) fn emit_words(serial: &mut serial_port, key: &str, words: &[u64]) {
    let _ = write!(serial, r#","{key}":""#);
    for word in words {
        emit_hex(serial, &word.to_le_bytes());
    }
    let _ = write!(serial, "\"");
}
