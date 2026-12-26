//! A terminal status consumes the sealed call without returning to the caller.
//! The veil decides which foreign request is an exit. The supervisor binds
//! the proposed status to the actual request, caller and retirement.

use super::*;

pub(super) struct receipt {
    pub(super) sequence: u64,
    status: u64,
    stage_token: u64,
    correlation: [u64; 4],
    request: [u8; 80],
}

impl receipt {
    pub(super) fn capture(state: &runtime, value: scheduler_frame) -> Self {
        let index = state.last_committed as usize;
        if state.process_exit.is_some()
            || !expects_process_exit(state.scenario)
            || !state.registration_terminal_allowed()
            || state.sequence != state.last_committed + 1
            || state.boundaries[index].arguments[0] != value.source_index
            || value.register_10 != 0
            || !state.copy.is_clear()
        {
            fail("loader_terminal_status");
        }
        Self {
            sequence: state.sequence,
            status: value.source_index,
            stage_token: value.register_10,
            correlation: state.reply_correlations[index],
            request: state.request,
        }
    }

    pub(super) fn matches(&self, authority: &scheduler_call_authorization) -> bool {
        self.correlation == authority.correlation_words()
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let Some(exit) = &state.process_exit else {
        return;
    };
    let index = state.last_committed as usize;
    if exit.sequence != state.raw_calls
        || state.caller_returns != state.last_committed
        || state.last_committed + 1 != exit.sequence
        || exit.sequence
            != if cat_profile {
                super::super::linux_loader_reply::cat_last_call
            } else if echo_profile {
                stdout::sequence + 3
            } else {
                stack_output::sequence + 1
            }
        || exit.status != state.boundaries[index].result_bits
        || exit.correlation != state.reply_correlations[index]
        || state.terminal_frames != [state.reply_frames[index][0]; 2]
        || !state.path_copies[index].is_clear()
        || state.terminal != [true; 3]
        || state.execution.has_loader_mapping()
    {
        fail("loader_terminal_receipt");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.process_exit","level":"info","scenario":{},"sequence":{},"acknowledged_sequence":{},"status":{},"stage_token":{}"#,
        state.scenario, exit.sequence, state.last_committed, exit.status, exit.stage_token
    );
    relro::emit_words(serial, "correlation_hex", &exit.correlation);
    registration::emit_field(serial, "request_hex", &exit.request);
    let _ = writeln!(
        serial,
        r#","accepted":true,"caller_retired":true,"veil_retired":true,"returned_to_caller":false}}"#
    );
}
