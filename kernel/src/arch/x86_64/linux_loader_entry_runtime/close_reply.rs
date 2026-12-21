//! Scalar reply qualification after the pinned loader's zero-backed mapping.
//! The veil interprets the request and owns the file-service descriptor.

use super::mapping_zero::preserved_path;
use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::loader_zero_terminal_observation;
use anomalous_veil_protocol::invocation;

const close_sequence: u64 = 16;
const close_index: usize = close_sequence as usize - 1;
const next_sequence: u64 = close_sequence + 1;
const next_index: usize = next_sequence as usize - 1;
const report_magic: u64 = u64::from_le_bytes(*b"ANFSPR01");

struct scalar_probe {
    request: [u8; 80],
    report: [u8; 80],
    correlation: [u64; 4],
}

#[derive(Default)]
pub(super) struct close_observation {
    probe: Option<scalar_probe>,
    before: Option<loader_zero_terminal_observation>,
    pub(super) committed: bool,
    pub(super) rejections: u64,
    next_correlation: [u64; 4],
}

fn report_matches(bytes: &[u8; 80], words: [u64; 10]) -> bool {
    bytes
        .chunks_exact(8)
        .zip(words)
        .all(|(bytes, word)| bytes == word.to_le_bytes())
}

pub(super) fn follows(previous: [u64; 4], current: [u64; 4]) -> bool {
    current[..2] == previous[..2]
        && current[2] > previous[3]
        && current[2].checked_add(1) == Some(current[3])
}

impl close_observation {
    pub(super) fn observe_next(&mut self, sequence: u64, correlation: [u64; 4]) {
        if sequence != next_sequence
            || self.next_correlation != [0; 4]
            || !self
                .probe
                .as_ref()
                .is_some_and(|probe| follows(probe.correlation, correlation))
        {
            fail("loader_close_next_sequence");
        }
        self.next_correlation = correlation;
    }

    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.before.is_some()
            && self
                .probe
                .as_ref()
                .is_some_and(|probe| probe.correlation == authority.correlation_words())
    }

    pub(super) fn terminal_allowed(&self, sequence: u64) -> bool {
        self.committed && self.next_correlation != [0; 4] && sequence == next_sequence
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if matches!(state.scenario, 12..=last_scenario) {
            self.terminal_allowed(next_sequence)
                && self.before.is_some()
                && self.rejections == 1
                && self.next_correlation == state.reply_correlations[next_index]
                && (state.scenario >= 13
                    || (state.raw_calls == next_sequence
                        && state.caller_returns == close_sequence
                        && state.last_committed == close_sequence
                        && state.calls == 900
                        && state.context_queries == 23
                        && closed_report_valid(
                            &state.service_report,
                            12,
                            next_sequence,
                            close_sequence,
                        )))
        } else {
            self.probe.is_none()
                && self.before.is_none()
                && !self.committed
                && self.rejections == 0
                && self.next_correlation == [0; 4]
        }
    }

    pub(super) fn paths_before(&self) -> Option<&[[u64; 4]; 6]> {
        self.before.as_ref().map(|before| &before.paths)
    }
}

pub(super) fn closed_report_valid(
    bytes: &[u8; 80],
    mode: u64,
    active_sequence: u64,
    acknowledged: u64,
) -> bool {
    report_matches(
        bytes,
        [
            report_magic,
            mode,
            active_sequence,
            acknowledged,
            close_sequence,
            0,
            0,
            0,
            u64::MAX,
            0,
        ],
    )
}

impl runtime {
    #[inline(never)]
    pub(super) fn inspect_close_reply(&mut self, result: u64) -> bool {
        let pending = self.pending.as_ref().unwrap();
        let correlation = pending.correlation_words();
        let boundary = &self.boundaries[close_index];
        let invocation = invocation::new(close_sequence, boundary.number, boundary.arguments)
            .unwrap_or_else(|_| fail("loader_close_invocation"));
        if !self.authenticated_request(close_sequence)
            || !self.mapping_zero.terminal_allowed(close_sequence)
            || !self.mapping_zero.qualified(self.scenario)
            || self.mapping_zero.ready.correlation != self.reply_correlations[close_index - 1]
            || !follows(self.mapping_zero.ready.correlation, correlation)
            || correlation != self.reply_correlations[close_index]
            || self.request != invocation.encode()
            || boundary.sequence != close_sequence
            || self.raw_calls != close_sequence
            || self.last_committed != close_sequence - 1
            || self.waiting.is_some()
            || self.close.committed
            || self.close.before.is_some()
            || self.deliveries[self.delivery_index].staged
            || self.stage_bytes.iter().any(|byte| *byte != 0)
            || !self.copy.is_clear()
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !report_matches(
            &report,
            [
                report_magic,
                self.scenario,
                close_sequence,
                15,
                10,
                1,
                3,
                1,
                832,
                0,
            ],
        ) {
            return false;
        }
        if result == 1 && self.close.rejections == 0 && self.close.probe.is_none() {
            // The completion dispatcher returns its ordinary inert refusal.
            // Only the exact subsequent correct reply can use this evidence.
            self.close.probe = Some(scalar_probe {
                request: self.request,
                report,
                correlation,
            });
        }
        if result != 0
            || self.close.rejections != 1
            || !self.close.probe.as_ref().is_some_and(|probe| {
                probe.report == report
                    && probe.request == self.request
                    && probe.correlation == correlation
            })
        {
            return false;
        }

        // Both Linux mapping roots are inactive while this independently
        // owned veil gate is running. Recheck the original leases, source and
        // entire composed tree before the scalar prepared reply is consumed.
        self.close.before = Some(
            memory::with_frame_allocator(|allocator| {
                self.execution
                    .inspect_loader_zero_terminal(
                        allocator,
                        (&mut self.copy_scratch, &mut self.mapping_readback),
                        &self.mapping_zero.ready,
                    )
                    .unwrap_or_else(|_| fail("loader_close_mapping_before"))
            })
            .unwrap_or_else(|e| fail(e.reason())),
        );
        let caller = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.authenticated_request(close_sequence)
            || self.pending.as_ref().unwrap().correlation_words() != correlation
            || self.request != invocation.encode()
            || !self.execution.frame_owned(0, caller)
            // SAFETY: The same pending call exclusively owns this saved frame.
            || frame_words(unsafe { ptr::read(caller) }) != self.reply_frames[close_index][0]
            || !self.scratch_is_clear()
            || self.mapping_readback != [0; 4096]
        {
            fail("loader_close_prepare_effect");
        }
        true
    }
}

#[inline(never)]
pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 12..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let close = &state.close;
    let probe = close
        .probe
        .as_ref()
        .unwrap_or_else(|| fail("loader_close_probe"));
    let before = close
        .before
        .as_ref()
        .unwrap_or_else(|| fail("loader_close_before"));
    let zero = &state.mapping_zero.ready;
    let terminal = state
        .mapping_zero
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_close_terminal"));
    let boundary = &state.boundaries[close_index];
    let next = &state.boundaries[next_index];
    let [before_frame, after_frame] = &state.reply_frames[close_index];
    if !close.qualified(state)
        || probe.correlation != state.reply_correlations[close_index]
        || boundary.sequence != close_sequence
        || boundary.result_bits != 0
        || after_frame[0] != 0
        || before_frame[1..] != after_frame[1..]
        || next.sequence != next_sequence
        || (state.scenario == 12 && state.terminal_frames != [state.reply_frames[next_index][0]; 2])
        || !state.path_copies[close_index].is_clear()
        || before.source_fnv64 != zero.source_fnv64
        || terminal.source_fnv64 != zero.source_fnv64
        || !zero
            .paths
            .iter()
            .zip(&before.paths)
            .zip(&terminal.paths)
            .enumerate()
            .all(|(index, ((ready, before), terminal))| {
                preserved_path(ready, before, index != 0)
                    && state.prior_path_to_terminal(index, before, terminal)
            })
        || state.execution.has_loader_mapping()
        || !state.scratch_is_clear()
        || state.mapping_readback != [0; 4096]
    {
        fail("loader_close_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.close","level":"info","scenario":{},"sequence":{},"next_sequence":{},"result_bits":{},"completion_rejections":{},"zero_epoch":{},"caller_root":{},"candidate_root":{},"source_fnv64":{},"destination_before_reply_fnv64":{},"terminal_destination_fnv64":{},"zero_correlation_hex":""#,
        state.scenario,
        boundary.sequence,
        next.sequence,
        boundary.result_bits,
        close.rejections,
        zero.mutation_epoch,
        zero.caller_root,
        zero.candidate_root,
        before.source_fnv64,
        before.destination_fnv64,
        terminal.destination_fnv64,
    );
    for word in &zero.correlation {
        emit_hex(serial, &word.to_le_bytes());
    }
    for (field, correlation) in [
        ("correlation_hex", probe.correlation),
        ("next_correlation_hex", close.next_correlation),
    ] {
        let _ = write!(serial, r#"","{field}":""#);
        for word in correlation {
            emit_hex(serial, &word.to_le_bytes());
        }
    }
    let _ = write!(serial, r#"","request_hex":""#);
    emit_hex(serial, &probe.request);
    let _ = write!(serial, r#"","service_before_hex":""#);
    emit_hex(serial, &probe.report);
    let _ = write!(serial, r#"","paths_before_hex":""#);
    for word in before.paths.iter().flatten() {
        emit_hex(serial, &word.to_le_bytes());
    }
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, before_frame);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, after_frame);
    let _ = writeln!(
        serial,
        r#"","committed":true,"rejection_preserved":true,"whole_tree_verified":true,"source_bytes_preserved":true,"scratch_cleared":true,"terminal_release":true}}"#
    );
}
