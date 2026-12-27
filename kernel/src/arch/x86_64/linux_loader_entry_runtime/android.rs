//! The observer gets a single sealed invocation and may only retire it.
//! Foreign syscall numbers and arguments remain userspace policy.
use super::*;

pub(super) fn check_operation(state: &runtime, value: scheduler_frame) {
    let admitted = match (state.selected, state.calls, value.accumulator) {
        (2, 1, 0) | (2, 2, 16) => state.authenticated_request(1),
        (2, 3, 20) => {
            state.authenticated_request(1)
                && [
                    value.destination_index,
                    value.source_index,
                    value.data,
                    value.register_10,
                    value.register_8,
                    value.register_9,
                ] == [1, 0, 2, 0, 0, 0]
        }
        // Even an unexpected fault must let the peer finish. Such a run
        // fails qualification after owner teardown.
        (1, _, 0 | 5) => state.terminal[0] && state.terminal[2],
        _ => false,
    };
    if !admitted {
        fail("android_observer_operation");
    }
}

fn invocation_bytes(first: &boundary) -> [u8; 80] {
    anomalous_veil_protocol::invocation::new(first.sequence, first.number, first.arguments)
        .unwrap_or_else(|_| fail("android_observer_invocation"))
        .encode()
}

pub(super) fn check_delivery(state: &mut runtime, destination: u64) {
    let mut delivered = [0; 80];
    state
        .execution
        .copy_from_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identities[2],
            destination,
            &mut delivered,
        )
        .unwrap_or_else(|_| fail("android_observer_readback"));
    if delivered != state.request || delivered != invocation_bytes(&state.boundaries[0]) {
        fail("android_observer_delivery");
    }
}

pub(super) fn retire(
    state: &mut runtime,
    value: scheduler_frame,
    caller_frame: *mut scheduler_frame,
    before: scheduler_frame,
) -> *mut scheduler_frame {
    if value.data != 2
        || state.sequence != 1
        || state.raw_calls != 1
        || state.request != invocation_bytes(&state.boundaries[0])
        || state.file_source.is_some()
        || state.execution.has_loader_mapping()
    {
        fail("android_observer_terminal");
    }
    // Consume the sealed handoff using the same scheduler-only exchange as
    // ordinary terminal retirement. The caller is never selected for IRET.
    let prepared = state
        .scheduler
        .prepare_call_reply(&mut state.tasks, &mut state.pending, &mut state.waiting)
        .unwrap_or_else(|_| fail("android_retire_prepare"));
    state
        .execution
        .validate_suspended_caller(
            prepared.tasks(),
            &state.circles,
            prepared.scheduler(),
            prepared.authorization(),
        )
        .unwrap_or_else(|_| fail("android_retire_caller"));
    if prepared.transition().task() != state.identities[0]
        || prepared.transition().context() != scheduler_context::saved
        || prepared.authorization().correlation_words() != state.reply_correlations[0]
    {
        fail("android_retire_authorization");
    }
    prepared.commit();
    // SAFETY: complete_boundary authenticated this retained caller frame. Its
    // supervisor stack remains owned until all three tasks are withdrawn.
    state.terminal_frames = [
        frame_words(before),
        frame_words(unsafe { ptr::read(caller_frame) }),
    ];
    if state.terminal_frames[0] != state.terminal_frames[1] {
        fail("android_observer_frame");
    }
    state.request.fill(0);
    state.sequence = 0;
    state.retire_pair(None)
}

pub(super) fn emit(
    state: &runtime,
    qualified: bool,
    initial: frame_accounting,
    serial: &mut serial_port,
) {
    if !qualified {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.android_linker_test.unqualified","level":"error","raw_calls":{},"native_calls":{},"fault_vector":{},"fault_instruction_pointer":{},"fault_address":{},"resources_restored":true}}"#,
            state.raw_calls, state.calls, state.fault_vector, state.fault_ip, state.fault_cr2
        );
        return;
    }
    let first = &state.boundaries[0];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.held","level":"info","scenario":{},"sequence":{},"request_hex":""#,
        state.scenario, first.sequence
    );
    emit_hex(serial, &invocation_bytes(first));
    let _ = write!(serial, r#"","frame_before_hex":""#);
    emit_frame(serial, &state.terminal_frames[0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &state.terminal_frames[1]);
    let _ = writeln!(serial, r#"","pending_preserved":true}}"#);
    let live = state.allocator_live_accounting;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.passed","level":"info","scenario":{},"raw_calls":{},"caller_returns":{},"native_calls":{},"last_committed_sequence":{},"retired_tasks":3,"data_pages":{},"table_frames":{},"leases":{},"peer_survived":true,"request_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true}}"#,
        state.scenario,
        state.raw_calls,
        state.caller_returns,
        state.calls,
        state.last_committed,
        live.data_owned - initial.data_owned,
        live.table_owned - initial.table_owned,
        live.active_leases - initial.active_leases,
    );
}
