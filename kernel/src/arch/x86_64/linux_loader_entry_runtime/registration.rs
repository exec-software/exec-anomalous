//! Register a fixed span under a sealed caller. The userspace veil selects
//! syscall policy. Head bytes are observations, never authority to follow links.

use super::close_reply::{closed_report_valid, follows};
use super::mapping_zero::preserved_path;
use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    lifetime_context, loader_registration_observation as witness,
};
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::exit_word_stage::{exit_word_bytes, exit_word_stage_call};
use anomalous_veil_protocol::robust_list_stage::{robust_list_bytes, robust_list_stage_call};

pub(super) type tid_observation = registration<{ exit_word_bytes as usize }>;
pub(super) type head_observation = registration<{ robust_list_bytes as usize }>;

struct proposal<const byte_count: usize> {
    witness: witness<byte_count>,
    request: [u8; 80],
    report: [u8; 80],
    fs_base: u64,
}

#[derive(Default)]
pub(super) struct registration<const byte_count: usize> {
    staged: Option<proposal<byte_count>>,
    at_commit: Option<([u8; byte_count], u64)>,
    retired: Option<witness<byte_count>>,
    next_correlation: [u64; 4],
    attempts: u64,
    rejections: u64,
    pub(super) completion_rejections: u64,
}

// Keep the operation, width, slot and ownership check paired at compile time.
// Both registrations use the same stage, sealed recheck and retirement path.
pub(super) trait target<const byte_count: usize> {
    const sequence: u64;
    fn slot(state: &mut runtime) -> &mut registration<byte_count>;
    fn address(arguments: [u64; 6]) -> Result<u64, native_status>;
    fn observe(
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        context: lifetime_context<'_>,
        address: u64,
    ) -> Result<witness<byte_count>, native_status>;
}

impl target<4> for tid_observation {
    const sequence: u64 = fs_reply::sequence + 1;

    fn slot(state: &mut runtime) -> &mut Self {
        &mut state.tid
    }
    fn address(arguments: [u64; 6]) -> Result<u64, native_status> {
        Ok(exit_word_stage_call::decode(Self::sequence, arguments)?.address())
    }
    fn observe(
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        context: lifetime_context<'_>,
        address: u64,
    ) -> Result<witness<4>, native_status> {
        memory::with_frame_allocator(|allocator| {
            execution.inspect_loader_retirement_word(allocator, context, circles, address)
        })
        .unwrap_or_else(|error| fail(error.reason()))
    }
}

impl target<24> for head_observation {
    const sequence: u64 = tid_observation::sequence + 1;

    fn slot(state: &mut runtime) -> &mut Self {
        &mut state.head
    }
    fn address(arguments: [u64; 6]) -> Result<u64, native_status> {
        Ok(robust_list_stage_call::decode(Self::sequence, arguments)?.address())
    }
    fn observe(
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        context: lifetime_context<'_>,
        address: u64,
    ) -> Result<witness<24>, native_status> {
        memory::with_frame_allocator(|allocator| {
            execution.inspect_loader_retirement_head(allocator, context, circles, address)
        })
        .unwrap_or_else(|error| fail(error.reason()))
    }
}

impl<const byte_count: usize> registration<byte_count>
where
    Self: target<byte_count>,
{
    const index: usize = Self::sequence as usize - 1;

    pub(super) fn committed(&self) -> bool {
        self.at_commit.is_some()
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
        pending == Self::sequence + 1
            && self.committed()
            && self.retired.is_none()
            && self.next_correlation != [0; 4]
    }

    pub(super) fn observe_next(&mut self, pending: u64, correlation: [u64; 4], observed_fs: u64) {
        if pending != Self::sequence + 1
            || !self.committed()
            || self.next_correlation != [0; 4]
            || !self.staged.as_ref().is_some_and(|staged| {
                staged.fs_base == observed_fs && follows(staged.witness.correlation, correlation)
            })
        {
            fail("loader_registration_next");
        }
        self.next_correlation = correlation;
    }

    fn qualified(&self, state: &runtime, enabled: bool) -> bool {
        if !enabled {
            return self.staged.is_none()
                && !self.committed()
                && self.retired.is_none()
                && self.next_correlation == [0; 4]
                && self.attempts == 0
                && self.rejections == 0
                && self.completion_rejections == 0;
        }
        self.committed()
            && self.retired.is_some()
            && self.attempts == 3
            && self.rejections == 2
            && self.completion_rejections == 2
            && self.next_correlation == state.reply_correlations[Self::index + 1]
    }

    #[inline(never)]
    pub(super) fn stage(state: &mut runtime, value: scheduler_frame) -> (u64, u64, u64) {
        let sequence = Self::sequence;
        if !state.authenticated_request(sequence)
            || state.waiting.is_some()
            || state.deliveries[state.delivery_index].staged
            || !state.copy.is_clear()
            || !state.scratch_is_clear()
        {
            return (native_status::invalid as u64, 0, 0);
        }
        let caller = state.execution.frame(0).unwrap_or_else(|error| fail(error));
        if !state.execution.frame_owned(0, caller) {
            fail("loader_registration_stage_owner");
        }
        // SAFETY: The exact suspended caller owns this complete saved frame.
        let before = frame_words(unsafe { ptr::read(caller) });
        let correlation = state.pending.as_ref().unwrap().correlation_words();
        let request = state.request;
        if before != state.reply_frames[Self::index][0]
            || correlation != state.reply_correlations[Self::index]
            || state.raw_calls != sequence
            || state.last_committed != sequence - 1
        {
            fail("loader_registration_stage_frame");
        }
        Self::slot(state).attempts += 1;
        let result = Self::propose(state, value);
        // SAFETY: No task selection or frame relocation occurs while staging.
        if !state.authenticated_request(sequence)
            || state.request != request
            || state.pending.as_ref().unwrap().correlation_words() != correlation
            || frame_words(unsafe { ptr::read(caller) }) != before
        {
            fail("loader_registration_stage_effect");
        }
        match result {
            Ok(staged) => {
                Self::slot(state).staged = Some(staged);
                (0, sequence, 0)
            }
            Err(_) => {
                Self::slot(state).rejections += 1;
                (native_status::invalid as u64, 0, 0)
            }
        }
    }

    fn propose(
        state: &mut runtime,
        value: scheduler_frame,
    ) -> Result<proposal<byte_count>, native_status> {
        let slot = Self::slot(state);
        if slot.staged.is_some() || slot.completion_rejections != 1 {
            return Err(native_status::invalid);
        }
        let address = Self::address([
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ])?;
        let mut report = [0; 80];
        state.read_service_report(&mut report);
        if !closed_report_valid(&report, state.scenario, Self::sequence, Self::sequence - 1) {
            return Err(native_status::invalid);
        }
        let binding = state.require_file_binding();
        let witness = Self::observe(
            &mut state.execution,
            &state.circles,
            lifetime_context {
                tasks: &state.tasks,
                scheduler: &state.scheduler,
                authorization: state.pending.as_ref().unwrap(),
                binding,
                sequence: Self::sequence,
                incarnation: state.incarnation,
            },
            address,
        )?;
        // The held invocation, not just a valid native address, identifies
        // the extent. The later span shares the exit word's private page.
        if address != state.boundaries[Self::index].arguments[0] {
            return Err(native_status::invalid);
        }
        if Self::sequence == head_observation::sequence {
            let word = &state
                .tid
                .staged
                .as_ref()
                .ok_or(native_status::invalid)?
                .witness;
            let old = word.owner;
            let new = witness.owner;
            if state.tid.next_correlation != witness.correlation
                || old.caller_root != new.caller_root
                || old.candidate_root != new.candidate_root
                || old.data_physical_base != new.data_physical_base
                || old.base / paging::page_size != address / paging::page_size
                || old.physical_address / paging::page_size
                    != new.physical_address / paging::page_size
                || !preserved_path(&old.path, &new.path, true)
                || (address < old.base + exit_word_bytes && old.base < address + robust_list_bytes)
            {
                return Err(native_status::invalid);
            }
        }
        Ok(proposal {
            witness,
            request: state.request,
            report,
            fs_base: state.fs.after,
        })
    }

    pub(super) fn inspect(state: &mut runtime) -> bool {
        let mut report = [0; 80];
        state.read_service_report(&mut report);
        let request = state.request;
        let correlation = state.pending.as_ref().unwrap().correlation_words();
        let slot = Self::slot(state);
        slot.attempts == 3
            && slot.rejections == 2
            && slot.completion_rejections == 2
            && slot.needs_token()
            && slot.staged.as_ref().is_some_and(|staged| {
                staged.witness.correlation == correlation
                    && report == staged.report
                    && request == staged.request
            })
    }

    #[inline(never)]
    pub(super) fn commit(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: prepared_scheduler_call_reply<'_>,
        binding: source_binding,
        incarnation: u64,
        result: u64,
    ) {
        let staged = &self.staged.as_ref().unwrap().witness;
        let current = Self::observe(
            execution,
            circles,
            lifetime_context {
                tasks: prepared.tasks(),
                scheduler: prepared.scheduler(),
                authorization: prepared.authorization(),
                binding,
                sequence: Self::sequence,
                incarnation,
            },
            staged.owner.base,
        )
        .unwrap_or_else(|_| fail("loader_registration_commit_owner"));
        if current != *staged {
            fail("loader_registration_commit_observation");
        }
        prepared.commit();
        self.at_commit = Some((current.bytes, result));
    }

    #[inline(never)]
    fn retire(state: &mut runtime) {
        let sequence = state.sequence;
        let correlation = state.pending.as_ref().unwrap().correlation_words();
        let slot = Self::slot(state);
        let original = slot.staged.as_ref().unwrap().witness.owner;
        if sequence <= Self::sequence
            || !slot.committed()
            || slot.retired.is_some()
            || slot.next_correlation == [0; 4]
            || correlation != state.reply_correlations[sequence as usize - 1]
        {
            fail("loader_registration_retire_phase");
        }
        let binding = state.require_file_binding();
        let current = Self::observe(
            &mut state.execution,
            &state.circles,
            lifetime_context {
                tasks: &state.tasks,
                scheduler: &state.scheduler,
                authorization: state.pending.as_ref().unwrap(),
                binding,
                sequence,
                incarnation: state.incarnation,
            },
            original.base,
        )
        .unwrap_or_else(|_| fail("loader_registration_retire_owner"));
        if current.correlation != correlation
            || current.owner.base != original.base
            || current.owner.caller_root != original.caller_root
            || current.owner.candidate_root != original.candidate_root
            || current.owner.data_physical_base != original.data_physical_base
            || current.owner.physical_address != original.physical_address
            || !preserved_path(&original.path, &current.owner.path, true)
        {
            fail("loader_registration_retire_binding");
        }
        Self::slot(state).retired = Some(current);
    }
}

pub(super) const unavailable_sequence: u64 = head_observation::sequence + 1;

impl runtime {
    // The veil decides which service is unavailable. A scalar failure resumes
    // this caller, unlike a terminal disposition carrying the same result bits.
    pub(super) fn inspect_unavailable_reply(&mut self, result: u64) -> bool {
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        self.head.terminal_allowed(self.sequence)
            && self.last_committed == head_observation::sequence
            && self.raw_calls == unavailable_sequence
            && self.head.next_correlation == self.pending.as_ref().unwrap().correlation_words()
            && self.copy.is_clear()
            && self.scratch_is_clear()
            && self.waiting.is_none()
            && result == (-38i64) as u64
            && closed_report_valid(&report, self.scenario, self.sequence, self.last_committed)
    }

    pub(super) fn unavailable_successor(&self) -> bool {
        let Some(authority) = self.pending.as_ref() else {
            return false;
        };
        let current = authority.correlation_words();

        let index = unavailable_sequence as usize - 1;
        self.sequence == unavailable_sequence + 1
            && self.last_committed == unavailable_sequence
            && self.head.terminal_allowed(unavailable_sequence)
            && self.reply_correlations[index] == self.head.next_correlation
            && follows(self.head.next_correlation, current)
            && self.boundaries[index].result_bits == (-38i64) as u64
            && self.boundaries[index + 1].fs_base == self.fs.after
            && self.path_copies[index].is_clear()
    }

    pub(super) fn registration_terminal_allowed(&self) -> bool {
        let Some(authority) = self.pending.as_ref() else {
            return false;
        };
        let current = authority.correlation_words();
        match self.scenario {
            15 => self.tid.terminal_allowed(self.sequence) && current == self.tid.next_correlation,
            16 => {
                self.head.terminal_allowed(self.sequence) && current == self.head.next_correlation
            }
            17 => self.unavailable_successor(),
            18 => self.readonly_successor(relro::target::private),
            19 => self.readonly_successor(relro::target::executable),
            20 => self.readonly_successor(relro::target::interpreter),
            21 => self.stack_output_successor(),
            22 if command_profile => {
                self.sequence == stack_output::sequence + 2 && self.startup_scalar_successor()
            }
            23 | 24 if command_profile => {
                self.sequence == stack_output::clock_sequence + self.scenario - 22
                    && self.clock_successor()
            }
            25 | 26 if command_profile => {
                self.sequence == stack_output::repeat_initial_sequence + self.scenario - 24
                    && self.startup_scalar_successor()
            }
            27 if command_profile => self.heap_successor(),
            28 if command_profile => self.stat_successor(),
            29 if cat_profile => self.input_stat_successor(),
            30 if cat_profile => {
                self.last_committed == stack_output::advice_sequence
                    && self.startup_scalar_successor()
            }
            31 if cat_profile => self.input_read_successor(),
            32 if cat_profile => self.stdout_successor(),
            33..=37 if cat_profile => {
                self.last_committed == stdout::sequence + self.scenario.min(36) - 32
                    && self.stream_finish_successor()
            }
            29 if echo_profile => self.stdout_successor(),
            30 | 31 if echo_profile => {
                self.last_committed == stdout::sequence + self.scenario - 29
                    && self.stream_finish_successor()
            }
            _ => false,
        }
    }

    pub(super) fn registrations_qualified(&self) -> bool {
        if !self.tid.qualified(self, self.scenario >= 15)
            || !self.head.qualified(self, self.scenario >= 16)
        {
            return false;
        }
        let (last, calls, queries) = match self.scenario {
            15 => (tid_observation::sequence, 926, 29),
            16 => (head_observation::sequence, 935, 31),
            17 => (unavailable_sequence, 939, 33),
            18 => (relro::sequence, 948, 35),
            19 => (relro::executable_sequence, 957, 37),
            20 => (relro::interpreter_sequence, 966, 39),
            21 => (stack_output::sequence, 984, 41),
            22 if command_profile => (stack_output::sequence + 1, 988, 43),
            23 if command_profile => (stack_output::clock_sequence, 1010, 45),
            24 if command_profile => (stack_output::clock_sequence + 1, 1032, 47),
            25 if command_profile => (stack_output::repeat_initial_sequence, 1036, 49),
            26 if command_profile => (stack_output::unchanged_sequence, 1040, 51),
            27 if command_profile => (anonymous_reply::heap_sequence, 1044, 53),
            28 if command_profile => (stack_output::stat_sequence, 1062, 55),
            29 if cat_profile => (stack_output::input_stat_sequence, 1080, 57),
            30 if cat_profile => (stack_output::advice_sequence, 1084, 59),
            31 if cat_profile => (stack_output::read_sequence, 1102, 61),
            32..=37 if cat_profile => {
                // Each successful caller-byte read costs one native operation.
                // The remaining dispositions use two queries and four operations.
                let following = self.scenario.min(36) - 32;
                let bytes =
                    self.deliveries[stack_output::target::stdin_read.delivery()].length as u64;
                (
                    stdout::sequence + following,
                    1108 + bytes + 4 * following,
                    63 + 2 * following,
                )
            }
            29 if echo_profile => (stdout::sequence, 1078, 57),
            30 if echo_profile => (stdout::sequence + 1, 1082, 59),
            31 if echo_profile => (stdout::sequence + 2, 1086, 61),
            _ => return true,
        };
        self.raw_calls == last + 1
            && self.caller_returns == last
            && self.last_committed == last
            && self.calls == calls
            && self.context_queries == queries
            && closed_report_valid(&self.service_report, self.scenario, last + 1, last)
    }

    pub(super) fn retire_registrations(&mut self) {
        if !self.registration_terminal_allowed()
            || self.fs.retired_fs != self.fs.after
            || !closed_report_valid(
                &self.service_report,
                self.scenario,
                self.sequence,
                self.last_committed,
            )
            || self.tid.next_correlation != self.reply_correlations[tid_observation::index + 1]
        {
            fail("loader_registration_terminal_owner");
        }
        if self.scenario >= 16 {
            head_observation::retire(self);
        }
        tid_observation::retire(self);
    }
}

impl<const byte_count: usize> registration<byte_count>
where
    Self: target<byte_count>,
{
    #[inline(never)]
    fn emit(&self, state: &runtime, serial: &mut serial_port, name: &str, prior: &str) {
        let staged = self
            .staged
            .as_ref()
            .unwrap_or_else(|| fail("loader_registration_proposal"));
        let retired = self
            .retired
            .as_ref()
            .unwrap_or_else(|| fail("loader_registration_retirement"));
        let (at_commit, result) = self
            .at_commit
            .unwrap_or_else(|| fail("loader_registration_commit"));
        let owner = staged.witness.owner;
        let mapping = &state.anonymous.ready;
        let terminal = state
            .anonymous
            .terminal
            .as_ref()
            .unwrap_or_else(|| fail("loader_registration_mapping"));
        let offset = owner
            .base
            .checked_sub(mapping.base)
            .filter(|offset| {
                offset
                    .checked_add(byte_count as u64)
                    .is_some_and(|end| end <= mapping.byte_length)
            })
            .unwrap_or_else(|| fail("loader_registration_offset"));
        let page = (offset / paging::page_size) as usize;
        let index = Self::index;
        let previous = state.reply_correlations[index - 1];
        let [before, after] = &state.reply_frames[index];
        if !state.registrations_qualified()
            || state.execution.has_loader_mapping()
            || owner.caller_root != mapping.caller_root
            || owner.candidate_root != mapping.candidate_root
            || owner.physical_address != mapping.data_physical_base + offset
            || !preserved_path(&mapping.paths[page], &owner.path, true)
            || !preserved_path(&retired.owner.path, &terminal.paths[page], true)
            || !follows(previous, staged.witness.correlation)
            || staged.witness.correlation != state.reply_correlations[index]
            || staged.witness.bytes != at_commit
            || after[0] != result
            || before[1..] != after[1..]
            || state.boundaries[index].fs_base != staged.fs_base
            || state.boundaries[index + 1].fs_base != staged.fs_base
            || state.terminal_frames != [state.reply_frames[state.raw_calls as usize - 1][0]; 2]
            || !state.path_copies[index].is_clear()
            || !state.path_copies[index + 1].is_clear()
        {
            fail("loader_registration_observation");
        }
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.{name}","level":"info","scenario":{},"sequence":{},"next_sequence":{}"#,
            state.scenario,
            Self::sequence,
            Self::sequence + 1
        );
        if Self::sequence == tid_observation::sequence {
            let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap());
            if u64::from(word(&retired.bytes)) != result {
                fail("loader_tid_retired_value");
            }
            let _ = write!(
                serial,
                r#","tid":{result},"word_before":{},"word_at_commit":{},"word_at_retirement":{}"#,
                word(&staged.witness.bytes),
                word(&at_commit),
                word(&retired.bytes)
            );
        } else {
            let _ = write!(serial, r#","length":{byte_count},"result_bits":{result}"#);
            for (key, data) in [
                ("head_before_hex", staged.witness.bytes),
                ("head_at_commit_hex", at_commit),
                ("head_at_retirement_hex", retired.bytes),
            ] {
                emit_field(serial, key, &data);
            }
        }
        let _ = write!(
            serial,
            r#","address":{},"anonymous_base":{},"anonymous_candidate_root":{},"caller_root":{},"physical_address":{},"fs_base":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":{}"#,
            owner.base,
            mapping.base,
            owner.candidate_root,
            owner.caller_root,
            owner.physical_address,
            staged.fs_base,
            self.attempts,
            self.rejections,
            self.completion_rejections
        );
        for (field, words) in [
            (prior, previous),
            ("correlation_hex", staged.witness.correlation),
            ("next_correlation_hex", self.next_correlation),
            ("path_hex", owner.path),
            ("retirement_path_hex", retired.owner.path),
        ] {
            let _ = write!(serial, r#","{field}":""#);
            for word in words {
                emit_hex(serial, &word.to_le_bytes());
            }
            let _ = write!(serial, "\"");
        }
        emit_field(serial, "request_hex", &staged.request);
        emit_field(serial, "service_before_hex", &staged.report);
        let _ = writeln!(
            serial,
            r#","committed":true,"request_memory_preserved":true,"rejection_preserved":true,"registration_retired":true,"private_mapping_released":true,"supervised_retirement":true}}"#
        );
    }
}

pub(super) fn emit_field(serial: &mut serial_port, key: &str, bytes: &[u8]) {
    let _ = write!(serial, r#","{key}":""#);
    emit_hex(serial, bytes);
    let _ = write!(serial, "\"");
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.fault_vector == 0 && state.scenario >= 15 {
        state.tid.emit(state, serial, "tid", "fs_correlation_hex");
        if state.scenario >= 16 {
            state
                .head
                .emit(state, serial, "robust_list", "tid_correlation_hex");
        }
    }
}
