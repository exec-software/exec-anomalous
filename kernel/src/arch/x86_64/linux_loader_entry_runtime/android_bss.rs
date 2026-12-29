#![forbid(unsafe_code)]

//! A BSS label describes the original zero-fill extent. The caller has
//! already populated some of it, including the registered thread word.
use super::*;
use crate::arch::x86_64::linux_loader_plan::android_bss_span;
use crate::arch::x86_64::owned_execution::android_mapping::bss_update;
use crate::scheduler::prepared_scheduler_call_reply;

pub(super) fn reject(state: &mut runtime, result: u64) {
    let request = &state.boundaries[16];
    let tail = state.android.bss.unwrap();
    if result != 1
        || state.android.bss_name != naming::event::empty
        || state.execution.android_bss_named()
        || state.execution.android_relro_ticket() != Some(state.reply_correlations[15])
        || !state.execution.android_stack_named()
        || !state.execution.android_state_named()
        || !altstack::can_advance(state)
        || request.number != 157
        || request.arguments[2..4] != tail.range()
    {
        fail("android_bss_refusal");
    }
    let call = state.pending.as_ref().unwrap();
    // Capture only while the original caller is blocked. No bytes from the
    // live writable load are returned to the observer or written to serial.
    for (index, page) in state.readonly_images.android_data.iter_mut().enumerate() {
        state
            .execution
            .copy_from_suspended_caller(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                call,
                android_bss_span::load + index as u64 * paging::page_size,
                page,
            )
            .unwrap_or_else(|_| fail("android_bss_capture"));
    }
    if pending_fs(state) != state.fs.after {
        fail("android_bss_pending");
    }
    state.android.bss_name = naming::event::refused(call.correlation_words());
}

impl observation {
    pub(super) fn prepare_bss(
        &mut self,
        execution: &mut owned_execution_group<3>,
        prepared: &prepared_scheduler_call_reply<'_>,
        check: &mut protection::inspection<'_>,
        arguments: [u64; 6],
        sequence: u64,
    ) -> bss_update {
        let call = prepared.authorization();
        let label = naming::observe(
            execution,
            check.circles,
            prepared,
            self.access.window.unwrap(),
            arguments[4],
        );
        let installing = sequence == 17;
        for (index, page) in check.images.android_data.iter_mut().enumerate() {
            let address = android_bss_span::load + index as u64 * paging::page_size;
            execution
                .preflight_to_suspended_caller(
                    prepared.tasks(),
                    check.circles,
                    prepared.scheduler(),
                    call,
                    address,
                    page.len(),
                )
                .unwrap_or_else(|_| fail("android_bss_writable"));
            if installing {
                let equal = execution
                    .copy_from_suspended_caller(
                        prepared.tasks(),
                        check.circles,
                        prepared.scheduler(),
                        call,
                        address,
                        check.scratch,
                    )
                    .is_ok()
                    && check.scratch == page;
                random::erase(check.scratch);
                random::erase(page);
                if !equal {
                    fail("android_bss_contents");
                }
            }
        }
        // On resumption the caller can legally modify these writable pages.
        // The next ticket checks the binding, live word and permissions again.
        if !installing {
            self.bss_name.checked(label, sequence, 17);
        }
        bss_update {
            tail: self.bss.unwrap(),
            request: installing.then_some([arguments[2], arguments[3]]),
            label,
        }
    }
}
