//! Evidence for a fresh scalar reply while the composed mapping stays retained.
//! Linux range recognition remains in userspace, not in these native records.

use super::*;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::{
    loader_execute_observation, loader_retained_reply_observation,
};

#[derive(Default)]
pub(super) struct retained_reply_observation {
    pub(super) owner: loader_retained_reply_observation,
    pub(super) after: Option<loader_execute_observation>,
    pub(super) committed: bool,
    pub(super) rejections: u64,
    next_sequence: u64,
}

impl retained_reply_observation {
    pub(super) fn observe_next(&mut self, sequence: u64) {
        if !self.committed
            || self.next_sequence != 0
            || self.owner.sequence.checked_add(1) != Some(sequence)
        {
            fail("loader_retained_reply_next_sequence");
        }
        self.next_sequence = sequence;
    }

    pub(super) fn terminal_allowed(&self, sequence: u64) -> bool {
        self.committed && self.next_sequence == sequence && sequence == 14
    }

    pub(super) fn qualified(&self, scenario: u64) -> bool {
        if matches!(scenario, 9..=last_scenario) {
            self.committed
                && self.owner.sequence == 13
                && self.after.is_some()
                && self.next_sequence == 14
                && self.rejections == 5
        } else {
            !self.committed
                && self.owner.sequence == 0
                && self.after.is_none()
                && self.next_sequence == 0
                && self.rejections == 0
        }
    }
}

pub(super) fn preserved(
    before: &loader_execute_observation,
    after: &loader_execute_observation,
    write_terminal: bool,
) -> bool {
    before.creation_sequence == after.creation_sequence
        && before.sequence == after.sequence
        && before.creation_correlation == after.creation_correlation
        && before.correlation == after.correlation
        && before.mutation_epoch == after.mutation_epoch
        && before.caller_root == after.caller_root
        && before.candidate_root == after.candidate_root
        && before.base == after.base
        && before.byte_length == after.byte_length
        && before.source_offset == after.source_offset
        && before.page_count == after.page_count
        && before.verified_bytes == after.verified_bytes
        && before.source_fnv64 == after.source_fnv64
        && (write_terminal || before.destination_fnv64 == after.destination_fnv64)
        && before.addresses == after.addresses
        && before.paths.iter().zip(&after.paths).all(|(left, right)| {
            left.iter()
                .zip(right)
                .enumerate()
                .all(|(depth, (old, new))| {
                    // Hardware may set Accessed; no permission/address bit may
                    // change. The later write transaction republishes only the
                    // shared PDPTE (depth 1), whose canonical value clears Accessed.
                    // Every other already observed Accessed bit must remain set.
                    (old ^ new) & !0x20 == 0
                        && ((write_terminal && depth == 1) || old & 0x20 & !new == 0)
                })
        })
}

fn emit_words(serial: &mut serial_port, words: &[u64]) {
    for word in words {
        emit_hex(serial, &word.to_le_bytes());
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if !matches!(state.scenario, 9..=last_scenario) || state.fault_vector != 0 {
        return;
    }
    let value = &state.retained_reply;
    let before = &value.owner.execute;
    let after = value
        .after
        .as_ref()
        .unwrap_or_else(|| fail("loader_retained_reply_after_missing"));
    let terminal = state
        .mapping_execute
        .terminal
        .as_ref()
        .unwrap_or_else(|| fail("loader_retained_reply_terminal_missing"));
    let execute = state
        .mapping_execute
        .ready
        .as_ref()
        .unwrap_or_else(|| fail("loader_retained_reply_execute_missing"));
    if !value.qualified(state.scenario)
        || value.owner.correlation != state.reply_correlations[12]
        || value.owner.result != state.boundaries[12].result_bits
        || !preserved(execute, before, false)
        || !preserved(before, after, false)
        || !preserved(
            after,
            terminal,
            matches!(state.scenario, 10..=last_scenario),
        )
        || (matches!(state.scenario, 10..=last_scenario)
            && state
                .mapping_write
                .terminal
                .as_ref()
                .is_none_or(|write| terminal.destination_fnv64 != write.destination_fnv64))
        || before.verified_bytes != state.require_file_binding().length()
        || before.source_fnv64 != state.require_file_binding().fnv64()
        || before.destination_fnv64 != state.require_file_binding().fnv64()
        || !state.scratch_is_clear()
        || state.mapping_readback != [0; 4096]
        || state.execution.has_loader_mapping()
    {
        fail("loader_retained_reply_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.retained_reply","level":"info","scenario":{},"creation_sequence":{},"execute_sequence":{},"sequence":{},"result_bits":{},"epoch":{},"caller_root":{},"candidate_root":{},"verified_bytes":{},"source_fnv64":{},"destination_fnv64":{},"completion_rejections":{},"table_writes":0,"invalidations":0,"correlation_hex":""#,
        state.scenario,
        before.creation_sequence,
        before.sequence,
        value.owner.sequence,
        value.owner.result,
        before.mutation_epoch,
        before.caller_root,
        before.candidate_root,
        before.verified_bytes,
        before.source_fnv64,
        before.destination_fnv64,
        value.rejections
    );
    emit_words(serial, &value.owner.correlation);
    let _ = write!(serial, r#"","addresses_hex":""#);
    emit_words(serial, &before.addresses);
    let _ = write!(serial, r#"","paths_before_hex":""#);
    for path in &before.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","paths_after_hex":""#);
    for path in &after.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","paths_terminal_hex":""#);
    for path in &terminal.paths {
        emit_words(serial, path);
    }
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, &state.reply_frames[12][0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &state.reply_frames[12][1]);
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
        r#", "committed":true,"whole_tree_verified":true,"source_bytes_preserved":true,"permissions_unchanged":true,"scratch_cleared":true,"terminal_release":true}}"#
    );
}
