//! Feature-private request/reply proof over the retained native application pair.

use super::*;

pub(super) const selected: bool = !cfg!(any(
    feature = "native_runtime_test",
    feature = "elf_application_test",
    feature = "veil_application_test"
));

#[inline(never)]
pub(super) fn bind(identities: [task_identity; 2], scenario: usize) -> Option<application_rpc> {
    if !selected {
        return None;
    }
    let request = endpoint_id::try_from_parts(2, scenario as u64 + 1)
        .unwrap_or_else(|| fail("rpc_request_endpoint"));
    let reply = endpoint_id::try_from_parts(3, scenario as u64 + 1)
        .unwrap_or_else(|| fail("rpc_reply_endpoint"));
    Some(
        application_rpc::try_new(request, reply, identities[0], identities[1])
            .unwrap_or_else(|_| fail("rpc_bind")),
    )
}

pub(super) fn call(state: &mut runtime, value: scheduler_frame) -> (u64, u64, u64) {
    let operation = value.accumulator;
    let sequence = value.counter;
    // The profile supplies one fixed pair. The user supplies correlation only
    // on a reply, separately from its opaque bytes.
    if value.destination_index != 0 || (operation != 12 && sequence != 0) {
        state.evidence.invalid += 1;
        return (4, 0, 0);
    }
    let address = value.source_index;
    let length = usize::try_from(value.data).unwrap_or(usize::MAX);
    let caller = state.identities[state.selected];
    let rpc = state.rpc.as_mut().unwrap_or_else(|| fail("rpc_owner"));
    let leg = usize::from(operation >= 12);
    let sending = operation == 10 || operation == 12;
    let mut hash = 0;
    let result = if sending {
        let read = |output: &mut [u8]| {
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    caller,
                    address,
                    output,
                )
                .map_err(|_| ())?;
            hash = packet_hash(output);
            Ok(())
        };
        if operation == 10 {
            rpc.submit_request(&state.tasks, &state.scheduler, length, read)
        } else {
            rpc.submit_reply(&state.tasks, &state.scheduler, sequence, length, read)
        }
    } else {
        let expected = state.evidence.rpc_hashes[leg];
        let write = |bytes: &[u8]| {
            if packet_hash(bytes) != expected {
                fail("rpc_snapshot_changed");
            }
            state
                .execution
                .copy_to_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    caller,
                    address,
                    bytes,
                )
                .map_err(|_| ())
        };
        if operation == 11 {
            rpc.take_request(&state.tasks, &state.scheduler, length, write)
        } else {
            rpc.take_reply(&state.tasks, &state.scheduler, length, write)
        }
    };
    match result {
        Ok(receipt) => {
            if sending {
                state.evidence.sends[leg] += 1;
                state.evidence.rpc_hashes[leg] = hash;
            } else {
                state.evidence.deliveries[leg] += 1;
            }
            (0, receipt.sequence(), receipt.length() as u64)
        }
        Err(error) => {
            let code = error.status();
            match code {
                1 => state.evidence.rpc_unavailable += 1,
                2 => state.evidence.denials += 1,
                3 => state.evidence.bad_copies += 1,
                4 => state.evidence.invalid += 1,
                5 => state.evidence.closed += 1,
                _ => fail("rpc_status"),
            }
            (code, 0, 0)
        }
    }
}

#[cfg(not(any(feature = "elf_application_test", feature = "native_runtime_test")))]
pub(super) fn run() -> ! {
    let image = artifact::inspect();
    let kernel_cr3 = paging::read_cr3();
    // SAFETY: Descriptor initialization is complete; only the BSP owns this TSS.
    let bootstrap_stack = unsafe { descriptors::selected_privilege_stack_top() };
    let (initial, records) = memory::with_frame_allocator(|allocator| {
        let initial = allocator.accounting();
        let (vendor, normal) = run_owned(allocator, image, kernel_cr3, bootstrap_stack, 0, initial);
        let (retired_vendor, retired) =
            run_owned(allocator, image, kernel_cr3, bootstrap_stack, 1, initial);
        if vendor != retired_vendor {
            fail("rpc_cpu_comparison");
        }
        (initial, [normal, retired])
    })
    .unwrap_or_else(|error| fail(error.reason()));
    let [normal, retired] = records;
    if normal.sends != [1, 1]
        || normal.deliveries != [1, 1]
        || normal.discarded != 0
        || normal.exits != 2
        || retired.sends != [1, 0]
        || retired.deliveries != [0, 0]
        || retired.discarded != 1
        || retired.closed != 2
        || retired.exits != 2
    {
        fail("rpc_lifecycle");
    }
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("rpc_final_interrupt_state");
    }
    emit(initial, records);
    super::super::qemu_exit_success();
    super::super::halt_forever()
}

#[cfg(not(any(feature = "elf_application_test", feature = "native_runtime_test")))]
fn emit(initial: frame_accounting, records: [evidence; 2]) {
    let mut serial = serial_port::com1();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.native_rpc_test.ready","level":"info","tasks":2,"scenarios":2,"code_pages":8,"data_frames":32,"table_frames":18,"channels":2}}"#
    );
    for (scenario, e) in records.into_iter().enumerate() {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.native_rpc_test.scenario","level":"info","scenario":{},"calls":{},"switches":{},"timer_ticks":{},"requests":{},"requests_received":{},"replies":{},"replies_received":{},"denied":{},"copy_failures":{},"invalid":{},"unavailable":{},"closed":{},"discarded":{},"exits":{},"request_hash":{},"reply_hash":{}}}"#,
            scenario,
            e.calls,
            e.switches,
            e.timer_ticks,
            e.sends[0],
            e.deliveries[0],
            e.sends[1],
            e.deliveries[1],
            e.denials,
            e.bad_copies,
            e.invalid,
            e.rpc_unavailable,
            e.closed,
            e.discarded,
            e.exits,
            e.rpc_hashes[0],
            e.rpc_hashes[1],
        );
    }
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.native_rpc_test.released","level":"info","free_frames":{},"resources_restored":true,"channel_storage_cleared":true,"cpu_state_cleared":true,"kernel_cpu_restored":true,"bootstrap_restored":true,"alias_removed":true}}"#,
        initial.free
    );
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.native_rpc_test.passed","level":"info","scenarios":2,"tasks":4,"exits":4,"replies":1,"discarded":1}}"#
    );
}
