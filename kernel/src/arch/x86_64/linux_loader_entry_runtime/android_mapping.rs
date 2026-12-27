//! Native operation 35 from the fourth launch onward. Only the observer recognizes
//! the foreign syscall. The supervisor checks a single native placement,
//! observes two fixture addresses and holds the sealed successor.
use super::*;
use crate::arch::x86_64::owned_execution::android_mapping::{length, proposal};
use crate::scheduler::prepared_scheduler_call_reply;
use anomalous_veil_protocol::anonymous_mapping::anonymous_mapping_call;

#[derive(Default, Eq, PartialEq)]
pub(super) struct receipt {
    staged: Option<proposal>,
    attempts: u64,
    refusals: u64,
    rejected_base: Option<u64>,
    pointers: Option<[u64; 2]>,
}

impl observation {
    pub(in super::super) fn mapping_pending(&self) -> bool {
        self.mapping.staged.is_some()
    }
}

fn placement(state: &runtime) -> proposal {
    let before = memory::with_frame_allocator(|allocator| allocator.accounting())
        .unwrap_or_else(|e| fail(e.reason()));
    if before != state.allocator_live_accounting
        || !state.fs.update.storage_is_cleared()
        || state.file_binding.is_some()
        || state.file_source.is_some()
        || pending_fs(state) != state.android.stack.unwrap().base
    {
        fail("android_mapping_pending");
    }
    state
        .execution
        .propose_android_mapping(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.pending.as_ref().unwrap(),
            before,
        )
        .0
}

pub(in super::super) fn stage_mapping(
    state: &mut runtime,
    value: scheduler_frame,
) -> (u64, u64, u64) {
    let request = anonymous_mapping_call::decode(
        state.sequence,
        [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ],
    )
    .unwrap_or_else(|_| fail("android_mapping_registers"));
    let proposed = placement(state);
    let old = state.android.mapping.staged;
    let refused = request.byte_length() != length || old.is_some();
    let event = &mut state.android.mapping;
    event.attempts += 1;
    match (event.attempts, request.byte_length(), old, refused) {
        (1, 8192, None, true) => (),
        (2, length, None, false) => event.staged = Some(proposed),
        (3, length, Some(saved), true) if saved == proposed => (),
        _ => fail("android_mapping_order"),
    }
    if refused {
        event.refusals += 1;
        if event.staged != old || placement(state) != proposed {
            fail("android_mapping_refusal_effect");
        }
        return (native_status::invalid as u64, 0, 0);
    }
    (0, proposed.address, request.rounded_byte_length())
}

pub(super) fn reject_base(state: &mut runtime, result: u64) {
    let proposed = placement(state);
    let event = &mut state.android.mapping;
    if event.staged != Some(proposed)
        || event.refusals != 2
        || event.rejected_base.is_some()
        || result != proposed.address + paging::page_size
    {
        fail("android_mapping_rejection");
    }
    event.rejected_base = Some(result);
}

impl receipt {
    pub(super) fn matches(&self, result: u64) -> bool {
        self.staged.is_some_and(|s| s.address == result)
    }

    pub(super) fn ready(&self) -> bool {
        self.attempts == 3 && self.refusals == 2 && self.rejected_base.is_some()
    }

    pub(super) fn take(&mut self) -> proposal {
        self.staged
            .take()
            .unwrap_or_else(|| fail("android_mapping_missing"))
    }

    pub(super) fn qualified(&self, state: &runtime) -> bool {
        if state.scenario < 3 {
            return self == &Self::default() && !state.execution.has_android_mapping();
        }
        let base = state.boundaries[3].result_bits;
        self.ready()
            && self.staged.is_none()
            && state.execution.has_android_mapping()
            && self.rejected_base == Some(base + paging::page_size)
            && self.pointers == Some([base; 2])
    }

    pub(super) fn inspect(
        &mut self,
        execution: &mut owned_execution_group<3>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        stack: &android_stack::witness,
        base: u64,
    ) {
        if !execution.has_android_mapping()
            || self.staged.is_some()
            || self.pointers.is_some_and(|words| words != [base; 2])
        {
            fail("android_mapping_successor");
        }
        let tasks = prepared.tasks();
        let scheduler = prepared.scheduler();
        let call = prepared.authorization();
        for address in [base, base + paging::page_size, base + 2 * paging::page_size] {
            execution
                .preflight_to_suspended_caller(
                    tasks,
                    circles,
                    scheduler,
                    call,
                    address,
                    paging::page_size as usize,
                )
                .unwrap_or_else(|_| fail("android_mapping_writable"));
        }
        for address in [base - 4, base + length - 4] {
            let mut canary = [0xa5; 8];
            if execution
                .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut canary)
                .is_ok()
                || canary != [0xa5; 8]
            {
                fail("android_mapping_guard");
            }
        }
        let mut read = |address| {
            let mut bytes = [0; 8];
            execution
                .copy_from_suspended_caller(tasks, circles, scheduler, call, address, &mut bytes)
                .unwrap_or_else(|_| fail("android_mapping_readback"));
            u64::from_le_bytes(bytes)
        };
        for seam in [base + paging::page_size, base + 2 * paging::page_size] {
            if read(seam - 4) != 0 {
                fail("android_mapping_seam");
            }
        }
        // Fixed fixture observations only. Neither sampled word determines
        // placement, supplies a dereference address or authorizes a reply.
        let pointers = [
            read(stack.base + stack.bytes.len() as u64),
            read(0x6019_d380),
        ];
        if pointers != [base; 2] {
            fail("android_mapping_pointer_change");
        }
        self.pointers = Some(pointers);
    }
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    if state.execution.has_android_mapping() {
        fail("android_mapping_not_withdrawn");
    }
    let event = &state.android.mapping;
    let call = &state.boundaries[3];
    let [stack, thread] = event.pointers.unwrap();
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.mapping_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"byte_length":{},"stage_token":{},"stage_attempts":{},"stage_rejections":{},"completion_rejections":1,"rejected_base":{},"fs_base":{},"added_data_frames":3,"added_table_frames":4,"added_leases":2,"stack_pointer_value":{},"thread_pointer_value":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        length,
        call.sequence,
        event.attempts,
        event.refusals,
        event.rejected_base.unwrap(),
        call.fs_base,
        stack,
        thread,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[3][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[3][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[3]);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[4]);
    let _ = writeln!(
        serial,
        r#","zero_verified":true,"writable":true,"nonexecutable":true,"seam_verified":true,"guard_refused":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true}}"#
    );
}
