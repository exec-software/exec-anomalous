//! One delayed output to the suspended caller's original stack. The veil
//! interprets the request and supplies the bytes. The kernel checks their
//! destination and carries the existing copy admission through the reply.

use super::close_reply::{closed_report_valid, follows};
use super::registration::emit_field;
use super::*;
use crate::arch::x86_64::linux_loader_reply::stack_output_address;

pub(super) const sequence: u64 = relro::interpreter_sequence + 1;
const index: usize = sequence as usize - 1;
const width: usize = 16;

struct held_output {
    address: u64,
    before: [u8; width],
    request: [u8; 80],
    report: [u8; 80],
    correlation: [u64; 4],
}

pub(super) struct observation {
    base: u64,
    bytes: u64,
    held: Option<held_output>,
    pub(super) early_rejections: u64,
}

impl observation {
    pub(super) fn new(plan: &native_plan) -> Self {
        let stack = &plan.regions[8];
        Self {
            base: stack.virtual_address,
            bytes: stack.page_count * paging::page_size,
            held: None,
            early_rejections: 0,
        }
    }

    pub(super) fn matches_probe(&self, value: &scheduler_frame) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| value.data == held.address && value.register_10 == width as u64)
    }

    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.correlation == authority.correlation_words())
    }
}

impl runtime {
    pub(super) fn stack_output_pending(&self) -> bool {
        self.scenario >= 21
            && self.readonly_successor(relro::target::interpreter)
            && self.stack_output.early_rejections == 1
            && self.stack_output.held.as_ref().is_some_and(|held| {
                held.request == self.request && held.correlation == self.reply_correlations[index]
            })
    }

    // The early, tokenless completion must fail. Capture the real destination
    // before refusing it, then recheck it against the independent stage probe
    // and the still-suspended caller immediately before preparing the reply.
    #[inline(never)]
    pub(super) fn inspect_stack_output(&mut self, result: u64) -> bool {
        if result != 0
            || !self.readonly_successor(relro::target::interpreter)
            || !self.copy.is_clear()
            || !self.scratch_is_clear()
            || self.waiting.is_some()
        {
            return false;
        }
        let frame = &self.boundaries[index];
        let address = frame.arguments[3];
        if !stack_output_address(
            self.stack_output.base,
            self.stack_output.bytes,
            frame.stack_pointer,
            address,
            width as u64,
        ) {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, sequence, sequence - 1) {
            return false;
        }
        let mut before = [0; width];
        if self
            .execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.pending.as_ref().unwrap(),
                address,
                &mut before,
            )
            .is_err()
        {
            return false;
        }
        let Some(held) = self.stack_output.held.as_ref() else {
            if self.delivery_index == file_deliveries - 1
                && self.deliveries[self.delivery_index].committed
                && self.deliveries[file_deliveries].is_pristine()
                && self.stage_bytes.iter().all(|byte| *byte == 0)
                && self.stack_output.early_rejections == 0
            {
                self.stack_output.held = Some(held_output {
                    address,
                    before,
                    request: self.request,
                    report,
                    correlation: self.reply_correlations[index],
                });
            }
            return false;
        };
        let delivery = &self.deliveries[file_deliveries];
        self.stack_output_pending()
            && self.delivery_index == file_deliveries
            && held.report == report
            && held.address == address
            && held.before == before
            && delivery.staged
            && !delivery.committed
            && delivery.sequence == sequence
            && delivery.address == address
            && delivery.length == width
            && delivery.before[..width] == before
            && self.stage_bytes[..width] == delivery.bytes[..width]
            && delivery.stage_rejections == 8
            && delivery.completion_rejections == 4
    }

    pub(super) fn stack_output_successor(&self) -> bool {
        self.sequence == sequence + 1
            && self.last_committed == sequence
            && self.raw_calls == self.sequence
            && self.boundaries[index + 1].fs_base == self.fs.after
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.reply_correlations[index + 1]
            })
            && self.stack_output_qualified()
    }

    // An unavailable service may return a scalar error only to the same
    // suspended caller. There is no staged output or mapping transaction.
    pub(super) fn inspect_startup_scalar(&mut self, result: u64) -> bool {
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        echo_profile
            && self.scenario == 22
            && self.stack_output_successor()
            && self.copy.is_clear()
            && self.scratch_is_clear()
            && self.waiting.is_none()
            && result == (-38i64) as u64
            && closed_report_valid(&report, self.scenario, self.sequence, self.last_committed)
    }

    pub(super) fn startup_scalar_successor(&self) -> bool {
        let previous = index + 1;
        echo_profile
            && self.scenario == 22
            && self.sequence == sequence + 2
            && self.last_committed == sequence + 1
            && self.raw_calls == self.sequence
            && self.caller_returns == self.last_committed
            && self.stack_output_qualified()
            && self.boundaries[previous].result_bits == (-38i64) as u64
            && self.boundaries[previous].fs_base == self.fs.after
            && self.boundaries[previous + 1].fs_base == self.fs.after
            && self.path_copies[previous].is_clear()
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.reply_correlations[previous + 1]
                    && follows(
                        self.reply_correlations[previous],
                        authority.correlation_words(),
                    )
            })
    }

    pub(super) fn stack_output_qualified(&self) -> bool {
        let evidence = &self.stack_output;
        let delivery = &self.deliveries[file_deliveries];
        if self.scenario < 21 {
            return evidence.held.is_none()
                && evidence.early_rejections == 0
                && delivery.is_pristine();
        }
        let Some(held) = evidence.held.as_ref() else {
            return false;
        };
        evidence.early_rejections == 1
            && self.delivery_index == file_deliveries
            && delivery.committed
            && !delivery.staged
            && delivery.sequence == sequence
            && delivery.address == held.address
            && delivery.length == width
            && delivery.source_reads == 0
            && delivery.before[..width] == held.before
            && delivery.after[..width] == delivery.bytes[..width]
            && self.stage_bytes.iter().all(|byte| *byte == 0)
            && self.path_copies[index].is_clear()
            && self.boundaries[index].result_bits == 0
            && held.correlation == self.reply_correlations[index]
            && follows(self.reply_correlations[index - 1], held.correlation)
            && follows(held.correlation, self.reply_correlations[index + 1])
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.scenario < 21 {
        return;
    }
    let evidence = &state.stack_output;
    let held = evidence
        .held
        .as_ref()
        .unwrap_or_else(|| fail("loader_stack_output_missing"));
    let delivery = &state.deliveries[file_deliveries];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.stack_limit","level":"info","scenario":{},"sequence":{},"next_sequence":{},"address":{},"length":{},"stack_base":{},"stack_bytes":{},"stage_token":{},"result_bits":{},"early_rejections":{},"stage_rejections":{},"completion_rejections":{}"#,
        state.scenario,
        sequence,
        sequence + 1,
        delivery.address,
        delivery.length,
        evidence.base,
        evidence.bytes,
        delivery.sequence,
        state.boundaries[index].result_bits,
        evidence.early_rejections,
        delivery.stage_rejections,
        delivery.completion_rejections
    );
    emit_field(serial, "before_hex", &held.before);
    emit_field(serial, "stage_bytes_hex", &delivery.bytes[..width]);
    emit_field(serial, "after_hex", &delivery.after[..width]);
    emit_field(serial, "request_hex", &held.request);
    emit_field(serial, "service_before_hex", &held.report);
    for (key, words) in [
        (
            "previous_correlation_hex",
            &state.reply_correlations[index - 1],
        ),
        ("correlation_hex", &held.correlation),
        ("next_correlation_hex", &state.reply_correlations[index + 1]),
    ] {
        relro::emit_words(serial, key, words);
    }
    let _ = writeln!(
        serial,
        r#","committed":true,"rejections_preserved":true,"scratch_cleared":true,"stage_cleared":true}}"#
    );
}
