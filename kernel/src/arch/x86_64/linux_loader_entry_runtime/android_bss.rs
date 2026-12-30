#![forbid(unsafe_code)]

//! A BSS label describes the original zero-fill extent. The caller has
//! already populated some of it, including the registered thread word.
use super::*;
use crate::arch::x86_64::android_globals::{base, bytes, change};
use crate::arch::x86_64::linux_loader_plan::android_bss_span;
use crate::arch::x86_64::owned_execution::android_mapping::bss_update;
use crate::arch::x86_64::user_copy::user_copy_error;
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
    capture(state);
    state.android.bss_name = naming::event::refused(state.reply_correlations[16]);
}

pub(super) fn reject_globals(state: &mut runtime, result: u64) {
    let index = state.sequence as usize - 1;
    let call = &state.boundaries[index];
    let step = change::at(state.sequence).unwrap();
    let ticket = state.reply_correlations[index];
    if result != 1
        || call.number != 10
        || call.arguments[..3] != step.request()
        || state.android.globals_refused.is_some()
        || !state.execution.android_bss_named()
        || !state.execution.android_stack_named()
        || !state.execution.android_state_named()
        || !altstack::can_advance(state)
        || state.execution.android_relro_ticket() != Some(state.reply_correlations[15])
        || !step.admits(
            state.reply_correlations[15],
            state.execution.android_globals(),
            ticket,
        )
    {
        fail("android_globals_refusal");
    }
    capture(state);
    state.android.globals_refused = Some(ticket);
}

fn protected(execution: &owned_execution_group<3>, address: u64) -> bool {
    (base..base + bytes).contains(&address)
        && execution
            .android_globals()
            .is_some_and(|(step, _)| step.readonly())
}

fn capture(state: &mut runtime) {
    let call = state.pending.as_ref().unwrap();
    // Capture only while the original caller is blocked. No bytes from the
    // live writable load are returned to the observer or written to serial.
    for (index, page) in state.readonly_images.android_data.iter_mut().enumerate() {
        let address = android_bss_span::load + index as u64 * paging::page_size;
        // Keep the prior snapshot of read-only pages. Check it at the
        // prepared reply before allowing write access again.
        if protected(&state.execution, address) {
            continue;
        }
        state
            .execution
            .copy_from_suspended_caller(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                call,
                address,
                page,
            )
            .unwrap_or_else(|_| fail("android_bss_capture"));
    }
    if pending_fs(state) != state.fs.after {
        fail("android_bss_pending");
    }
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
        let label = naming::observe(
            execution,
            check.circles,
            prepared,
            self.access.window.unwrap(),
            arguments[4],
        );
        let installing = sequence == 17;
        let transition = !check.terminal && change::at(sequence).is_some();
        check.verify_data(execution, prepared, installing || transition, transition);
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

impl protection::inspection<'_> {
    // Compare every byte across each suspended exchange. While Bionic
    // runs, retain only the pages it can no longer modify.
    #[inline(never)]
    fn verify_data(
        &mut self,
        execution: &mut owned_execution_group<3>,
        prepared: &prepared_scheduler_call_reply<'_>,
        compare_all: bool,
        before_change: bool,
    ) {
        let call = prepared.authorization();
        for (index, page) in self.images.android_data.iter_mut().enumerate() {
            let address = android_bss_span::load + index as u64 * paging::page_size;
            let readonly = protected(execution, address);
            let expected = if readonly {
                Err(user_copy_error::translation_mismatch)
            } else {
                Ok(())
            };
            if execution.preflight_to_suspended_caller(
                prepared.tasks(),
                self.circles,
                prepared.scheduler(),
                call,
                address,
                page.len(),
            ) != expected
            {
                fail("android_data_permissions");
            }
            if compare_all || readonly {
                let equal = execution
                    .copy_from_suspended_caller(
                        prepared.tasks(),
                        self.circles,
                        prepared.scheduler(),
                        call,
                        address,
                        self.scratch,
                    )
                    .is_ok()
                    && self.scratch == page;
                random::erase(self.scratch);
                if !equal {
                    fail("android_data_contents");
                }
            }
            if !before_change && (!readonly || self.terminal) {
                random::erase(page);
            }
        }
    }

    pub(super) fn apply_globals(
        &mut self,
        execution: &mut owned_execution_group<3>,
        prepared: &prepared_scheduler_call_reply<'_>,
        call: &boundary,
    ) {
        let step = change::at(call.sequence).unwrap();
        let args = call.arguments;
        memory::with_frame_allocator(|allocator| {
            execution.protect_android_image(
                allocator,
                self.circles,
                prepared,
                [args[0], args[1], args[2]],
                Some(step),
            );
        })
        .unwrap_or_else(|e| fail(e.reason()));
        if execution.android_globals() != Some((step, prepared.authorization().correlation_words()))
        {
            fail("android_globals_owner");
        }
        self.verify_data(execution, prepared, true, false);
    }
}

pub(super) fn globals_qualified(state: &runtime) -> bool {
    if state.android.globals_refused.is_some() {
        return false;
    }
    if state.scenario < 17 {
        return state.execution.android_globals().is_none();
    }
    let last = &state.boundaries[20];
    state.execution.android_globals() == Some((change::sealed, state.reply_correlations[19]))
        && state.boundaries[17..20]
            .iter()
            .enumerate()
            .all(|(index, call)| {
                let sequence = index as u64 + 18;
                call.sequence == sequence
                    && call.number == 10
                    && call.result_bits == 0
                    && call.arguments[..3] == change::at(sequence).unwrap().request()
            })
        && last.number == 186
        && last.arguments == [0; 6]
}
