#![forbid(unsafe_code)]

//! Deliver one bounded, opaque window of the suspended caller's original
//! read-only image. Only userspace interprets the bytes and selects a result.
use super::*;
use crate::arch::x86_64::linux_loader_plan::{android_bss_span, android_read_window};
use crate::scheduler::prepared_scheduler_call_reply;

const width: usize = 13;

#[derive(Default)]
pub(super) struct event {
    pub(super) window: Option<android_read_window>,
    destination: Option<u64>,
    attempts: u64,
    refusals: u64,
    rejected_sequence: u64,
    rejected_address: u64,
    delivered: Option<delivery>,
    refused_result: Option<u64>,
    rejected_token: u64,
    checked_through: u64,
}

struct delivery {
    address: u64,
    bytes: [u8; width],
    correlation: [u64; 4],
}

impl observation {
    pub(in super::super) fn new(plan: &native_plan) -> Self {
        let mut result = Self::default();
        if android_profile {
            result.bss =
                Some(android_bss_span::from_plan(plan).unwrap_or_else(|| fail("android_bss_plan")));
            result.access.window = Some(
                android_read_window::from_plan(plan)
                    .unwrap_or_else(|| fail("android_read_only_load")),
            );
        }
        result
    }

    pub(in super::super) fn accepts_read(&self, read: caller_read, address: u64) -> bool {
        self.access.delivered.is_none()
            && read.source == address
            && read.length == width
            && self
                .access
                .window
                .is_some_and(|w| w.contains(read.source, read.length))
    }
}

fn destination(state: &mut runtime, address: u64) -> [u8; width] {
    let mut bytes = [0; width];
    state
        .execution
        .copy_from_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identities[2],
            address,
            &mut bytes,
        )
        .unwrap_or_else(|_| fail("android_access_destination"));
    bytes
}

pub(in super::super) fn read_access(
    state: &mut runtime,
    value: scheduler_frame,
) -> (u64, u64, u64) {
    let fs = pending_fs(state);
    let address = state.boundaries[6].arguments[1];
    let target = value.data;
    if fs != state.android.stack.unwrap().base
        || value.register_10 != width as u64
        || value.register_8 != 0
        || value.register_9 != 0
        || destination(state, target) != [0xa5; width]
        || state
            .android
            .access
            .destination
            .is_some_and(|old| old != target)
    {
        fail("android_access_geometry");
    }
    let sequence = state.sequence;
    let source = value.source_index;
    let refused = match (state.calls, value.destination_index) {
        (30, 6) if source == address => true,
        (31, 7) if source == state.boundaries[3].result_bits => {
            // The negative control is valid caller RAM. Refuse it because
            // the sealed call names a different span, not due to a page fault.
            state
                .execution
                .preflight_to_suspended_caller(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.pending.as_ref().unwrap(),
                    source,
                    width,
                )
                .unwrap_or_else(|_| fail("android_access_control"));
            true
        }
        (32, 7) if source == address => false,
        _ => fail("android_access_order"),
    };
    let reply = state.read_caller(value);
    let bytes = destination(state, target);
    let copy = &state.copy;
    let verified = copy.attempts == 1
        && if refused {
            reply == (native_status::invalid as u64, 0, 0)
                && bytes == [0xa5; width]
                && copy.successes == 0
                && copy.rejections == 1
                && copy.sequence == 0
                && copy.address == 0
                && copy.length == 0
                && copy.bytes.iter().all(|&byte| byte == 0)
        } else {
            reply == (0, width as u64, 0)
                && copy.successes == 1
                && copy.rejections == 0
                && copy.sequence == sequence
                && copy.address == address
                && copy.length == width
                && copy.bytes[..width] == bytes
        };
    state.copy.clear();
    if !verified || pending_fs(state) != fs {
        fail("android_access_readback");
    }
    let event = &mut state.android.access;
    event.attempts += 1;
    if refused {
        event.refusals += 1;
        event.destination = Some(target);
        if state.calls == 30 {
            event.rejected_sequence = value.destination_index;
        } else {
            event.rejected_address = source;
        }
    } else {
        event.destination = None;
        event.delivered = Some(delivery {
            address,
            bytes,
            correlation: state.pending.as_ref().unwrap().correlation_words(),
        });
    }
    reply
}

impl delivery {
    fn verify(
        &self,
        execution: &mut owned_execution_group<3>,
        tasks: &task_table,
        circles: &circle_table,
        scheduler: &scheduler_table,
        call: &scheduler_call_authorization,
        successor: bool,
    ) {
        let current = call.correlation_words();
        let matches = if successor {
            crate::arch::x86_64::linux_loader_reply::follows_mapping(self.correlation, current, 1)
        } else {
            current == self.correlation
        };
        let mut fresh = [0; width];
        if !matches
            || execution
                .copy_from_suspended_caller(
                    tasks,
                    circles,
                    scheduler,
                    call,
                    self.address,
                    &mut fresh,
                )
                .is_err()
            || fresh != self.bytes
        {
            fail("android_access_source_changed");
        }
    }
}

pub(super) fn reject(state: &mut runtime, value: scheduler_frame) {
    let event = &mut state.android.access;
    if event.refused_result.is_some() || event.refusals != 2 {
        fail("android_access_rejection_order");
    }
    event.delivery().verify(
        &mut state.execution,
        &state.tasks,
        &state.circles,
        &state.scheduler,
        state.pending.as_ref().unwrap(),
        false,
    );
    event.rejected_token = value.register_10;
    event.refused_result = Some(value.source_index);
    pending_fs(state);
}

impl event {
    fn delivery(&self) -> &delivery {
        self.delivered
            .as_ref()
            .unwrap_or_else(|| fail("android_access_missing"))
    }

    pub(super) fn ready(&self, bits: u64) -> bool {
        self.attempts == 3
            && self.refusals == 2
            && self.destination.is_none()
            && self.rejected_sequence == 6
            && self.rejected_token == 5
            && self.refused_result == Some(bits)
            && self.delivered.is_some()
    }

    pub(super) fn revalidate(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        sequence: u64,
    ) {
        if !matches!((self.checked_through, sequence), (0, 7) | (7, 8)) {
            fail("android_access_reply_order");
        }
        self.delivery().verify(
            execution,
            prepared.tasks(),
            circles,
            prepared.scheduler(),
            prepared.authorization(),
            sequence == 8,
        );
        self.checked_through = sequence;
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 6 {
            return self.attempts == 0 && self.delivered.is_none() && self.checked_through == 0;
        }
        self.ready(state.boundaries[6].result_bits)
            && self.checked_through == 8
            && self.rejected_address == state.boundaries[3].result_bits
            && self.delivery().address == state.boundaries[6].arguments[1]
            && self.delivery().correlation == state.reply_correlations[6]
            && state.copy.is_clear()
            && state.scratch_is_clear()
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let event = &state.android.access;
    let delivered = event.delivery();
    let call = &state.boundaries[6];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.access_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"fs_base":{},"read_address":{},"read_bytes":{},"read_attempts":{},"read_rejections":{},"rejected_sequence":{},"rejected_address":{},"rejected_token":{},"completion_rejections":1"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.fs_base,
        delivered.address,
        width,
        event.attempts,
        event.refusals,
        event.rejected_sequence,
        event.rejected_address,
        event.rejected_token,
    );
    registration::emit_field(serial, "path_hex", &delivered.bytes);
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[6][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[6][1]);
    relro::emit_words(serial, "correlation_hex", &delivered.correlation);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[7]);
    let _ = writeln!(
        serial,
        r#","readback_verified":true,"destination_preserved":true,"source_revalidated":true,"copy_cleared":true,"pending_preserved":true,"stage_cleared":true}}"#
    );
}
