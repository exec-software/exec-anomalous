//! Delayed outputs to the suspended caller's original stack or retained heap.
//! The veil supplies the Linux encoding. Every effect has its own sealed
//! request, before-image and journal on the native copy path.

use super::close_reply::{closed_report_valid, follows};
use super::registration::emit_field;
use super::*;
use crate::arch::x86_64::linux_loader_reply::{
    elapsed_nanoseconds, input_delivery_fits, stack_output_address, stack_output_at_offset,
};

pub(super) const sequence: u64 = relro::interpreter_sequence + 1;
pub(super) const clock_sequence: u64 = sequence + 2;
const repeated_sequence: u64 = clock_sequence + 1;
pub(super) const repeat_initial_sequence: u64 = repeated_sequence + 1;
pub(super) const unchanged_sequence: u64 = repeat_initial_sequence + 1;
pub(super) const stat_sequence: u64 = anonymous_reply::heap_sequence + 1;
pub(super) const input_stat_sequence: u64 = stat_sequence + 1;
pub(super) const advice_sequence: u64 = input_stat_sequence + 1;
pub(super) const read_sequence: u64 = advice_sequence + 1;
pub(super) const max_width: usize = 144;
pub(super) const delivery_count: usize = if cat_profile {
    target::all.len()
} else if echo_profile {
    4
} else {
    1
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum target {
    limits,
    clock,
    repeated_clock,
    stdout_stat,
    stdin_stat,
    stdin_read,
}

impl target {
    const all: [Self; 6] = [
        Self::limits,
        Self::clock,
        Self::repeated_clock,
        Self::stdout_stat,
        Self::stdin_stat,
        Self::stdin_read,
    ];

    fn width(self, result: u64) -> Option<usize> {
        match self {
            Self::limits | Self::clock | Self::repeated_clock if result == 0 => Some(16),
            Self::stdout_stat | Self::stdin_stat if result == 0 => Some(max_width),
            Self::stdin_read if (1..=max_width as u64).contains(&result) => Some(result as usize),
            _ => None,
        }
    }

    const fn is_clock(self) -> bool {
        matches!(self, Self::clock | Self::repeated_clock)
    }

    pub(super) fn at(scenario: u64, number: u64) -> Option<Self> {
        match number {
            sequence if scenario >= stack_scenario => Some(Self::limits),
            clock_sequence if command_profile && scenario >= 23 => Some(Self::clock),
            repeated_sequence if command_profile && scenario >= 24 => Some(Self::repeated_clock),
            read_sequence if cat_profile && scenario >= 31 => Some(Self::stdin_read),
            input_stat_sequence if cat_profile && scenario >= 29 => Some(Self::stdin_stat),
            stat_sequence if command_profile && scenario >= 28 => Some(Self::stdout_stat),
            _ => None,
        }
    }

    pub(super) fn last_delivery(scenario: u64) -> usize {
        Self::all
            .into_iter()
            .rev()
            .find(|which| Self::at(scenario, which.number()).is_some())
            .map_or(file_deliveries - 1, Self::delivery)
    }

    const fn number(self) -> u64 {
        match self {
            Self::limits => sequence,
            Self::clock => clock_sequence,
            Self::repeated_clock => repeated_sequence,
            Self::stdout_stat => stat_sequence,
            Self::stdin_stat => input_stat_sequence,
            Self::stdin_read => read_sequence,
        }
    }

    const fn position(self) -> usize {
        self.number() as usize - 1
    }

    pub(super) const fn delivery(self) -> usize {
        file_deliveries + self as usize
    }
}

// A scalar has no staged bytes or mapping authority. The veil interprets the
// syscall. The native side binds each result to its own committed predecessor.
#[derive(Clone, Copy)]
pub(super) enum scalar {
    unavailable,
    repeat_initial,
    unchanged,
    advice,
}

impl scalar {
    pub(super) fn at(scenario: u64, number: u64) -> Option<Self> {
        match number {
            n if command_profile && scenario >= 22 && n == sequence + 1 => Some(Self::unavailable),
            repeat_initial_sequence if command_profile && scenario >= 25 => {
                Some(Self::repeat_initial)
            }
            advice_sequence if cat_profile && scenario >= 30 => Some(Self::advice),
            unchanged_sequence if command_profile && scenario >= 26 => Some(Self::unchanged),
            _ => None,
        }
    }

    fn last_output(self) -> target {
        match self {
            Self::advice => target::stdin_stat,
            Self::unavailable => target::limits,
            Self::repeat_initial | Self::unchanged => target::repeated_clock,
        }
    }

    fn result(self, state: &runtime) -> u64 {
        match self {
            Self::advice => 0,
            Self::unavailable => (-38i64) as u64,
            // Replay only the bits actually delivered to this caller at call 1.
            // No address from the reported launch plan grants a mapping here.
            Self::repeat_initial | Self::unchanged => state.boundaries[0].result_bits,
        }
    }
}

struct held_output {
    width: usize,
    address: u64,
    before: [u8; max_width],
    request: [u8; 80],
    report: [u8; 80],
    correlation: [u64; 4],
}

#[derive(Default)]
pub(super) struct journal {
    held: Option<held_output>,
    pub(super) early_rejections: u64,
    sample: Option<clock_sample>,
    clock_rejections: u64,
}

impl journal {
    pub(super) fn prepared_matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.correlation == authority.correlation_words())
    }
}

struct clock_sample {
    tick: u64,
    elapsed_ns: u64,
    correlation: [u64; 4],
}

pub(super) struct observation {
    base: u64,
    bytes: u64,
    outputs: [journal; target::all.len()],
}

impl observation {
    pub(super) fn new(plan: &native_plan) -> Self {
        let stack = &plan.regions[8];
        Self {
            base: stack.virtual_address,
            bytes: stack.page_count * paging::page_size,
            outputs: Default::default(),
        }
    }

    pub(super) fn journal(&self, which: target) -> &journal {
        &self.outputs[which as usize]
    }

    pub(super) fn journal_mut(&mut self, which: target) -> &mut journal {
        &mut self.outputs[which as usize]
    }
}

impl runtime {
    // Grant one elapsed-time observation per authenticated invocation.
    // No argument permits a caller address or a change to the clock.
    #[inline(never)]
    pub(super) fn read_monotonic(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        let invalid = (native_status::invalid as u64, 0, 0);
        let Some(which @ (target::clock | target::repeated_clock)) =
            target::at(self.scenario, self.sequence)
        else {
            return invalid;
        };
        if !self.authenticated_request(which.number())
            || !self.clock_predecessor(which)
            || !self.copy.is_clear()
            || !self.scratch_is_clear()
            || self.waiting.is_some()
            || self.stack_output.journal(which).held.is_some()
            || self.delivery_index + 1 != which.delivery()
            || !self.deliveries[which.delivery()].is_pristine()
        {
            return invalid;
        }
        if self.stack_output.journal(which).sample.is_some()
            || [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ] != [which.number(), 0, 0, 0, 0, 0]
        {
            self.stack_output.journal_mut(which).clock_rejections += 1;
            return invalid;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, self.sequence, self.last_committed) {
            return invalid;
        }
        // SAFETY: The sole BSP holds the authenticated dispatch latch with
        // interrupts disabled. No NMI or other CPU accesses this clock.
        let instant = unsafe { crate::time::now_if_disabled() };
        let Some(elapsed_ns) = elapsed_nanoseconds(instant) else {
            return invalid;
        };
        if instant.tick() < self.last_tick
            || (which == target::repeated_clock
                && self
                    .stack_output
                    .journal(target::clock)
                    .sample
                    .as_ref()
                    .is_none_or(|prior| {
                        prior.tick > instant.tick() || prior.elapsed_ns > elapsed_ns
                    }))
        {
            return invalid;
        }
        self.stack_output.journal_mut(which).sample = Some(clock_sample {
            tick: instant.tick(),
            elapsed_ns,
            correlation: self.pending.as_ref().unwrap().correlation_words(),
        });
        (native_status::ok as u64, which.number(), elapsed_ns)
    }

    fn clock_predecessor(&self, which: target) -> bool {
        match which {
            target::clock => self.startup_scalar_successor(),
            target::repeated_clock => self.output_successor(target::clock),
            target::limits | target::stdout_stat | target::stdin_stat | target::stdin_read => false,
        }
    }

    fn sample_bound(&self, which: target) -> bool {
        let journal = self.stack_output.journal(which);
        journal.clock_rejections == 3
            && journal.sample.as_ref().is_some_and(|sample| {
                sample.correlation == self.reply_correlations[which.position()]
            })
    }

    fn output_predecessor(&self, which: target) -> bool {
        match which {
            target::limits => self.readonly_successor(relro::target::interpreter),
            target::stdout_stat => self.heap_successor(),
            target::stdin_read => self.heap.committed && self.startup_scalar_successor(),
            target::stdin_stat => self.heap.committed && self.output_successor(target::stdout_stat),
            target::clock | target::repeated_clock => {
                self.clock_predecessor(which) && self.sample_bound(which)
            }
        }
    }

    pub(super) fn stack_stage_allowed(&self, candidate: usize, value: &scheduler_frame) -> bool {
        let Some(which) = target::at(self.scenario, self.sequence) else {
            return false;
        };
        let journal = self.stack_output.journal(which);
        candidate == which.delivery()
            && self.output_predecessor(which)
            && journal.early_rejections == 1
            && journal.held.as_ref().is_some_and(|held| {
                held.request == self.request
                    && held.correlation == self.reply_correlations[which.position()]
                    && (self.deliveries[candidate].probe_length != 0
                        || (value.data == held.address && value.register_10 == held.width as u64))
            })
    }

    // Capture the actual destination before refusing the first tokenless
    // completion. Recheck against the independent stage probe before commit.
    #[inline(never)]
    pub(super) fn inspect_stack_output(&mut self, which: target, result: u64) -> bool {
        if !self.output_predecessor(which)
            || !self.copy.is_clear()
            || !self.scratch_is_clear()
            || self.waiting.is_some()
        {
            return false;
        }
        let Some(width) = which.width(result) else {
            return false;
        };
        let frame = &self.boundaries[which.position()];
        let address = match which {
            target::limits => frame.arguments[3],
            target::clock
            | target::repeated_clock
            | target::stdout_stat
            | target::stdin_stat
            | target::stdin_read => frame.arguments[1],
        };
        let stack = &self.stack_output;
        let valid = if which == target::stdin_read {
            input_delivery_fits(
                self.heap.ready.base,
                self.heap.ready.byte_length,
                address,
                frame.arguments[2],
                result,
                max_width,
            )
        } else if cat_profile && matches!(which, target::stdout_stat | target::stdin_stat) {
            stack_output_at_offset(
                stack.base,
                stack.bytes,
                frame.stack_pointer,
                address,
                width as u64,
                0xa8,
            )
        } else {
            stack_output_address(
                stack.base,
                stack.bytes,
                frame.stack_pointer,
                address,
                width as u64,
            )
        };
        if !valid {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(&report, self.scenario, self.sequence, self.last_committed) {
            return false;
        }
        let mut before = [0; max_width];
        if self
            .execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.pending.as_ref().unwrap(),
                address,
                &mut before[..width],
            )
            .is_err()
        {
            return false;
        }
        let journal = self.stack_output.journal_mut(which);
        let correlation = self.reply_correlations[which.position()];
        let delivery = &self.deliveries[which.delivery()];
        let Some(held) = journal.held.as_ref() else {
            if self.delivery_index + 1 == which.delivery()
                && self.deliveries[self.delivery_index].committed
                && delivery.is_pristine()
                && self.stage_bytes.iter().all(|byte| *byte == 0)
                && journal.early_rejections == 0
            {
                journal.held = Some(held_output {
                    width,
                    address,
                    before,
                    request: self.request,
                    report,
                    correlation,
                });
            }
            return false;
        };
        journal.early_rejections == 1
            && held.request == self.request
            && held.correlation == correlation
            && self.delivery_index == which.delivery()
            && held.report == report
            && held.width == width
            && held.address == address
            && held.before == before
            && delivery.staged
            && !delivery.committed
            && delivery.sequence == which.number()
            && delivery.address == address
            && delivery.length == width
            && delivery.before[..width] == before[..width]
            && self.stage_bytes[..width] == delivery.bytes[..width]
            && delivery.stage_rejections == 8
            && delivery.completion_rejections == 4
    }

    fn output_committed(&self, which: target) -> bool {
        let position = which.position();
        let Some(width) = which.width(self.boundaries[position].result_bits) else {
            return false;
        };
        let journal = self.stack_output.journal(which);
        let delivery = &self.deliveries[which.delivery()];
        let Some(held) = journal.held.as_ref() else {
            return false;
        };
        journal.early_rejections == 1
            && self.delivery_index >= which.delivery()
            && delivery.committed
            && !delivery.staged
            && delivery.sequence == which.number()
            && delivery.address == held.address
            && delivery.length == width
            && delivery.source_reads == 0
            && delivery.before[..width] == held.before[..width]
            && delivery.after[..width] == delivery.bytes[..width]
            && self.path_copies[position].is_clear()
            && held.width == width
            && held.correlation == self.reply_correlations[position]
            && follows(self.reply_correlations[position - 1], held.correlation)
            && follows(held.correlation, self.reply_correlations[position + 1])
    }

    pub(super) fn stack_output_qualified(&self) -> bool {
        target::all.into_iter().all(|which| {
            let journal = self.stack_output.journal(which);
            if target::at(self.scenario, which.number()).is_some() {
                self.output_committed(which)
                    && if which.is_clock() {
                        self.sample_bound(which)
                    } else {
                        journal.sample.is_none() && journal.clock_rejections == 0
                    }
            } else {
                journal.held.is_none()
                    && journal.early_rejections == 0
                    && journal.sample.is_none()
                    && journal.clock_rejections == 0
                    && self
                        .deliveries
                        .get(which.delivery())
                        .is_none_or(delivery_observation::is_pristine)
            }
        }) && self.stage_bytes.iter().all(|byte| *byte == 0)
    }

    fn output_successor(&self, which: target) -> bool {
        self.sequence == which.number() + 1
            && self.last_committed == which.number()
            && self.raw_calls == self.sequence
            && self.caller_returns == self.last_committed
            && self.boundaries[which.position() + 1].fs_base == self.fs.after
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.reply_correlations[which.position() + 1]
            })
            && self.output_committed(which)
    }

    pub(super) fn stack_output_successor(&self) -> bool {
        self.output_successor(target::limits) && self.stage_bytes.iter().all(|byte| *byte == 0)
    }

    pub(super) fn stat_successor(&self) -> bool {
        target::at(self.scenario, self.last_committed) == Some(target::stdout_stat)
            && self.heap.committed
            && self.output_successor(target::stdout_stat)
            && self.stage_bytes.iter().all(|byte| *byte == 0)
    }

    pub(super) fn input_stat_successor(&self) -> bool {
        target::at(self.scenario, self.last_committed) == Some(target::stdin_stat)
            && self.output_successor(target::stdin_stat)
            && self.stage_bytes.iter().all(|byte| *byte == 0)
    }

    pub(super) fn input_read_successor(&self) -> bool {
        target::at(self.scenario, self.last_committed) == Some(target::stdin_read)
            && self.output_successor(target::stdin_read)
            && self.stage_bytes.iter().all(|byte| *byte == 0)
    }

    pub(super) fn clock_successor(&self) -> bool {
        target::at(self.scenario, self.last_committed).is_some_and(|which| {
            which.is_clock()
                && self.output_successor(which)
                && self.sample_bound(which)
                && self.stage_bytes.iter().all(|byte| *byte == 0)
        })
    }

    pub(super) fn inspect_startup_scalar(&mut self, result: u64) -> bool {
        let Some(kind) = scalar::at(self.scenario, self.sequence) else {
            return false;
        };
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        let follows_predecessor = match kind {
            scalar::advice => self.input_stat_successor(),
            scalar::unavailable => self.stack_output_successor(),
            scalar::repeat_initial => self.clock_successor(),
            scalar::unchanged => self.startup_scalar_successor(),
        };
        follows_predecessor
            && self.delivery_index == kind.last_output().delivery()
            && self.copy.is_clear()
            && self.scratch_is_clear()
            && self.waiting.is_none()
            && result == kind.result(self)
            && closed_report_valid(&report, self.scenario, self.sequence, self.last_committed)
    }

    pub(super) fn startup_scalar_successor(&self) -> bool {
        let Some(kind) = scalar::at(self.scenario, self.last_committed) else {
            return false;
        };
        let previous = self.last_committed as usize - 1;
        let output = kind.last_output();
        self.sequence == self.last_committed + 1
            && self.raw_calls == self.sequence
            && self.caller_returns == self.last_committed
            && self.output_committed(output)
            && (!output.is_clock() || self.sample_bound(output))
            && (!matches!(kind, scalar::unchanged)
                || (self.boundaries[previous - 1].result_bits == kind.result(self)
                    && follows(
                        self.reply_correlations[previous - 1],
                        self.reply_correlations[previous],
                    )))
            && self.boundaries[previous].result_bits == kind.result(self)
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
}

pub(super) fn emit_startup(state: &runtime, serial: &mut serial_port) {
    for which in [target::limits, target::clock, target::repeated_clock] {
        if target::at(state.scenario, which.number()).is_some() {
            emit_output(state, serial, which);
        }
    }
}

pub(super) fn emit_stat(state: &runtime, serial: &mut serial_port) {
    for number in [stat_sequence, input_stat_sequence, read_sequence] {
        if let Some(which) = target::at(state.scenario, number) {
            emit_output(state, serial, which);
        }
    }
}

fn emit_output(state: &runtime, serial: &mut serial_port, which: target) {
    let evidence = &state.stack_output;
    let position = which.position();
    let journal = evidence.journal(which);
    let held = journal
        .held
        .as_ref()
        .unwrap_or_else(|| fail("loader_stack_output_missing"));
    let delivery = &state.deliveries[which.delivery()];
    let width = delivery.length;
    let (region, base, size) = if which == target::stdin_read {
        ("heap", state.heap.ready.base, state.heap.ready.byte_length)
    } else {
        ("stack", evidence.base, evidence.bytes)
    };
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.{}","level":"info","scenario":{},"sequence":{},"next_sequence":{},"address":{},"length":{},"{}_base":{},"{}_bytes":{},"stage_token":{},"result_bits":{},"early_rejections":{},"stage_rejections":{},"completion_rejections":{}"#,
        match which {
            target::limits => "stack_limit",
            target::stdout_stat => "stdout_stat",
            target::stdin_stat => "stdin_stat",
            target::stdin_read => "stdin_read",
            target::clock | target::repeated_clock => "monotonic_clock",
        },
        state.scenario,
        which.number(),
        which.number() + 1,
        delivery.address,
        delivery.length,
        region,
        base,
        region,
        size,
        delivery.sequence,
        state.boundaries[position].result_bits,
        journal.early_rejections,
        delivery.stage_rejections,
        delivery.completion_rejections
    );
    if which.is_clock() {
        let sample = journal
            .sample
            .as_ref()
            .unwrap_or_else(|| fail("loader_clock_sample"));
        let _ = write!(
            serial,
            r#","tick":{},"elapsed_ns":{},"clock_rejections":{}"#,
            sample.tick, sample.elapsed_ns, journal.clock_rejections
        );
    }
    emit_field(serial, "before_hex", &held.before[..width]);
    emit_field(serial, "stage_bytes_hex", &delivery.bytes[..width]);
    emit_field(serial, "after_hex", &delivery.after[..width]);
    emit_field(serial, "request_hex", &held.request);
    emit_field(serial, "service_before_hex", &held.report);
    for (key, words) in [
        (
            "previous_correlation_hex",
            &state.reply_correlations[position - 1],
        ),
        ("correlation_hex", &held.correlation),
        (
            "next_correlation_hex",
            &state.reply_correlations[position + 1],
        ),
    ] {
        relro::emit_words(serial, key, words);
    }
    let _ = writeln!(
        serial,
        r#","committed":true,"rejections_preserved":true,"scratch_cleared":true,"stage_cleared":true}}"#
    );
}
