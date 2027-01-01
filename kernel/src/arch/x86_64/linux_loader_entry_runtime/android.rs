//! The first launch can only retire. The second may read one opaque stack
//! window, commit a caller FS update and retire on the next sealed request.
//! The third also returns two equal, opaque userspace results. No identity
//! selection policy crosses into the scheduler. The fourth publishes one
//! standalone anonymous extent and verifies the next blocked caller.
//! Launches five onward register a word in the original image and verify it
//! through retirement. From launch seven they read an initialized image span
//! and deliver one scalar reply chosen by the observer. The eighth
//! adds a checked stack write. The ninth publishes a second extent while
//! the original thread allocation remains active. The tenth binds a copied
//! name to that extent until the caller retires. The eleventh returns a
//! fixed scalar while preserving the caller's mappings and private guard.
//! The twelfth adds a third allocation beside the two live mappings.
//! Launch thirteen denies access to the leading four pages and verifies
//! the remaining eight under the next sealed request.
//! Launch fourteen registers the usable suffix for one thread and holds
//! the next naming request. Launch fifteen names that suffix and holds
//! the interpreter's read-only protection request. Launch sixteen protects
//! its RELRO pages and holds the BSS label request. Launch seventeen names
//! the zero-fill suffix and holds a protection request inside that range.
//! Launch eighteen opens and closes the write interval for libc globals
//! between two read-only intervals, then holds the next gettid.
//! Launch nineteen checks two more thread queries against the registered
//! word and holds the next anonymous allocation without staging it.
//! Launch twenty maps that page. Launch twenty-one names it and checks
//! the name and all three earlier bindings on the following request.
use super::*;
#[path = "android_access.rs"]
mod access;
#[path = "android_altstack.rs"]
mod altstack;
#[path = "android_altstack_binding.rs"]
mod binding;
#[path = "android_bss.rs"]
mod bss;
pub(super) use altstack::read_descriptor;
#[path = "android_entropy.rs"]
mod entropy;
#[path = "android_random.rs"]
mod random;
pub(super) use access::read_access;
use anomalous_veil_protocol::entropy_stage::{caller_entropy_stage_operation, entropy_bytes};
pub(super) use entropy::stage_entropy;
#[path = "android_exit_word.rs"]
mod exit_word;
#[path = "android_registration.rs"]
mod tid;
use anomalous_veil_protocol::exit_word_stage::caller_exit_word_stage_operation;
pub(super) use tid::stage_word;
#[path = "android_guard.rs"]
mod guard;
#[path = "android_mapping.rs"]
mod mapping;
#[path = "android_naming.rs"]
mod naming;
#[path = "android_projection.rs"]
pub(super) mod projection;
#[path = "android_relro.rs"]
mod protection;
use anomalous_veil_protocol::anonymous_mapping::anonymous_mapping_operation;
use anomalous_veil_protocol::{
    caller_fs_stage_operation, caller_read_operation, complete_operation, request_operation,
};
pub(super) use mapping::stage_mapping;

pub(super) const last_launch: u64 = 20;

#[derive(Default)]
pub(super) struct observation {
    stack: Option<android_stack::witness>,
    rejected_base: u64,
    rejected_token: u64,
    stage_attempts: u64,
    stage_rejections: u64,
    completion_rejections: u64,
    // A stale FS ticket must leave the first scalar reply pending.
    refused_scalar: Option<u64>,
    mapping: mapping::receipt,
    state_mapping: mapping::receipt,
    stack_mapping: mapping::receipt,
    allocator_mapping: mapping::receipt,
    guard: guard::event,
    altstack: binding::registration,
    tid: tid::event,
    access: access::event,
    entropy: entropy::event,
    name: naming::event,
    stack_name: naming::event<20>,
    relro: protection::event,
    bss: Option<crate::arch::x86_64::linux_loader_plan::android_bss_span>,
    bss_name: naming::event<5>,
    allocator_name: naming::event<27>,
    globals_refused: Option<[u64; 4]>,
    refused_policy: Option<[u64; 4]>,
}

pub(super) fn terminal_sequence(scenario: u64) -> u64 {
    match scenario {
        0 => 1,
        1 => 2,
        2 => 4,
        3 => 5,
        4 => 6,
        5 => 7,
        6 => 8,
        7 => 9,
        8 => 10,
        9 => 11,
        10 => 12,
        11 => 13,
        12 => 14,
        13 => 15,
        14 => 16,
        15 => 17,
        16 => 18,
        17 => 21,
        18 => 23,
        19 => 24,
        20 => 25,
        _ => fail("android_scenario"),
    }
}

pub(super) fn check_operation(state: &runtime, value: scheduler_frame) {
    let args = [
        value.destination_index,
        value.source_index,
        value.data,
        value.register_10,
        value.register_8,
        value.register_9,
    ];
    let admitted = match (
        state.selected,
        state.scenario,
        state.calls,
        value.accumulator,
    ) {
        (2, _, 1, 0) | (2, _, 2, request_operation) => state.authenticated_request(1),
        (2, 1..=last_launch, 3 | 5, caller_fs_stage_operation) => {
            state.authenticated_request(1) && args == [1, value.source_index, 0, 0, 0, 0]
        }
        (2, 1..=last_launch, 4, caller_read_operation) => state.authenticated_request(1),
        (2, 1..=last_launch, 6 | 7, complete_operation) => {
            state.authenticated_request(1) && args == [1, 0, 0, value.register_10, 0, 0]
        }
        (2, 1..=last_launch, 8, request_operation) => state.authenticated_request(2),
        (2, 2..=last_launch, 9 | 10, complete_operation) => {
            state.authenticated_request(2)
                && args == [2, value.source_index, 0, u64::from(state.calls == 9), 0, 0]
        }
        (2, 2..=last_launch, 11, request_operation) => state.authenticated_request(3),
        (2, 2..=last_launch, 12, complete_operation) => {
            state.authenticated_request(3) && args == [3, value.source_index, 0, 0, 0, 0]
        }
        (2, 2..=last_launch, 13, request_operation) => state.authenticated_request(4),
        (2, 3..=last_launch, 14..=16, anonymous_mapping_operation) => {
            state.authenticated_request(4)
        }
        (2, 3..=last_launch, 17 | 18, complete_operation) => {
            state.authenticated_request(4) && args == [4, value.source_index, 0, 4, 0, 0]
        }
        (2, 3..=last_launch, 19, request_operation) => state.authenticated_request(5),
        (2, 4..=last_launch, 20..=22, caller_exit_word_stage_operation) => {
            state.authenticated_request(5)
        }
        (2, 4..=last_launch, 23..=25, complete_operation) => {
            let token = if state.calls == 23 { 4 } else { 5 };
            state.authenticated_request(5) && args == [5, value.source_index, 0, token, 0, 0]
        }
        (2, 4..=last_launch, 26, request_operation) => state.authenticated_request(6),
        (2, 5..=last_launch, 27 | 28, complete_operation) => {
            let token = if state.calls == 27 { 5 } else { 0 };
            state.authenticated_request(6) && args == [6, value.source_index, 0, token, 0, 0]
        }
        (2, 5..=last_launch, 29, request_operation) => state.authenticated_request(7),
        (2, 6..=last_launch, 30..=32, caller_read_operation) => state.authenticated_request(7),
        (2, 6..=last_launch, 33 | 34, complete_operation) => {
            let token = if state.calls == 33 { 5 } else { 0 };
            state.authenticated_request(7) && args == [7, value.source_index, 0, token, 0, 0]
        }
        (2, 6..=last_launch, 35, request_operation) => state.authenticated_request(8),
        (2, 7..=last_launch, 36..=39, caller_entropy_stage_operation) => {
            state.authenticated_request(8)
        }
        (2, 7..=last_launch, 40..=42, complete_operation) => {
            let token = if state.calls == 40 { 7 } else { 8 };
            state.authenticated_request(8) && args == [8, value.source_index, 0, token, 0, 0]
        }
        (2, 7..=last_launch, 43, request_operation) => state.authenticated_request(9),
        (2, 8..=last_launch, 44..=46, anonymous_mapping_operation) => {
            state.authenticated_request(9)
        }
        (2, 8..=last_launch, 47 | 48, complete_operation) => {
            state.authenticated_request(9) && args == [9, value.source_index, 0, 9, 0, 0]
        }
        (2, 8..=last_launch, 49, request_operation) => state.authenticated_request(10),
        (2, 9..=last_launch, 50 | 51, complete_operation) => {
            state.authenticated_request(10) && args == [10, value.source_index, 0, 0, 0, 0]
        }
        (2, 9..=last_launch, 52, request_operation) => state.authenticated_request(11),
        (2, 10..=last_launch, 53 | 54, complete_operation) => {
            state.authenticated_request(11) && args == [11, value.source_index, 0, 0, 0, 0]
        }
        (2, 10..=last_launch, 55, request_operation) => state.authenticated_request(12),
        (2, 11..=last_launch, 56..=58, anonymous_mapping_operation) => {
            state.authenticated_request(12)
        }
        (2, 11..=last_launch, 59 | 60, complete_operation) => {
            state.authenticated_request(12) && args == [12, value.source_index, 0, 12, 0, 0]
        }
        (2, 11..=last_launch, 61, request_operation) => state.authenticated_request(13),
        (2, 12..=last_launch, 62 | 63, complete_operation) => {
            state.authenticated_request(13) && args == [13, value.source_index, 0, 0, 0, 0]
        }
        (2, 12..=last_launch, 64, request_operation) => state.authenticated_request(14),
        (2, 13..=last_launch, 65, caller_read_operation) => state.authenticated_request(14),
        (2, 13..=last_launch, 66 | 67, complete_operation) => {
            state.authenticated_request(14) && args == [14, value.source_index, 0, 0, 0, 0]
        }
        (2, 13..=last_launch, 68, request_operation) => state.authenticated_request(15),
        (2, 14..=last_launch, 69 | 70, complete_operation) => {
            state.authenticated_request(15) && args == [15, value.source_index, 0, 0, 0, 0]
        }
        (2, 14..=last_launch, 71, request_operation) => state.authenticated_request(16),
        (2, 15..=last_launch, 72 | 73, complete_operation) => {
            state.authenticated_request(16) && args == [16, value.source_index, 0, 0, 0, 0]
        }
        (2, 15..=last_launch, 74, request_operation) => state.authenticated_request(17),
        (2, 16..=last_launch, 75 | 76, complete_operation) => {
            state.authenticated_request(17) && args == [17, value.source_index, 0, 0, 0, 0]
        }
        (2, 16..=last_launch, 77, request_operation) => state.authenticated_request(18),
        // Each globals change and thread query takes a refusal, a successful
        // completion and a request for the successor. No staging token.
        (2, 17..=last_launch, 78..=86, operation) | (2, 18..=last_launch, 87..=92, operation) => {
            let offset = state.calls - 78;
            let sequence = 18 + offset / 3;
            if offset % 3 == 2 {
                operation == request_operation && state.authenticated_request(sequence + 1)
            } else {
                operation == complete_operation
                    && state.authenticated_request(sequence)
                    && args == [sequence, value.source_index, 0, 0, 0, 0]
            }
        }
        (2, 19..=last_launch, 93..=95, anonymous_mapping_operation) => {
            state.authenticated_request(23)
        }
        (2, 19..=last_launch, 96 | 97, complete_operation) => {
            state.authenticated_request(23) && args == [23, value.source_index, 0, 23, 0, 0]
        }
        (2, 19..=last_launch, 98, request_operation) => state.authenticated_request(24),
        (2, 20, 99 | 100, complete_operation) => {
            state.authenticated_request(24) && args == [24, value.source_index, 0, 0, 0, 0]
        }
        (2, 20, 101, request_operation) => state.authenticated_request(25),
        (2, 20, 102, complete_operation)
        | (2, 19, 99, complete_operation)
        | (2, 18, 93, complete_operation)
        | (2, 17, 87, complete_operation)
        | (2, 16, 78, complete_operation)
        | (2, 15, 75, complete_operation)
        | (2, 14, 72, complete_operation)
        | (2, 13, 69, complete_operation)
        | (2, 12, 65, complete_operation)
        | (2, 11, 62, complete_operation)
        | (2, 10, 56, complete_operation)
        | (2, 9, 53, complete_operation)
        | (2, 8, 50, complete_operation)
        | (2, 7, 44, complete_operation)
        | (2, 6, 36, complete_operation)
        | (2, 5, 30, complete_operation)
        | (2, 4, 27, complete_operation)
        | (2, 3, 20, complete_operation)
        | (2, 0, 3, complete_operation)
        | (2, 1, 9, complete_operation)
        | (2, 2, 14, complete_operation) => {
            let sequence = terminal_sequence(state.scenario);
            state.authenticated_request(sequence) && args == [sequence, 0, 2, 0, 0, 0]
        }
        // Unexpected faults still let the peer finish, then fail qualification.
        (1, _, _, 0 | 5) => state.terminal[0] && state.terminal[2],
        _ => false,
    };
    if !admitted {
        fail("android_observer_operation");
    }
}

// Recheck the exact pending pair after each copy or refusal. No received
// arguments can substitute for the sealed authority and blocked frame.
fn pending_fs(state: &runtime) -> u64 {
    if !state.authenticated_request(state.sequence)
        || state.sequence > terminal_sequence(state.scenario)
        || state.raw_calls != state.sequence
        || state.caller_returns + 1 != state.sequence
        || state.last_committed != state.caller_returns
        || state.waiting.is_some()
        || !state.scratch_is_clear()
        || !state.copy.is_clear()
    {
        fail("android_pending_owner");
    }
    let index = state.sequence as usize - 1;
    let authority = state.pending.as_ref().unwrap();
    let caller = state.execution.frame(0).unwrap_or_else(|e| fail(e));
    if authority.correlation_words() != state.reply_correlations[index]
        || (index > 0 && !close_reply::follows(
            state.reply_correlations[index - 1], state.reply_correlations[index],
        ))
        || state.request != invocation_bytes(&state.boundaries[index])
        || !state.execution.frame_owned(0, caller)
        // SAFETY: Only the blocked caller's retained supervisor frame is read.
        || frame_words(unsafe { ptr::read(caller) }) != state.reply_frames[index][0]
    {
        fail("android_pending_frame");
    }
    // SAFETY: authenticated_request checked this suspended pair, current
    // root, TSS and frames under the live dispatch exclusion.
    let observed = unsafe {
        state
            .tls
            .query_suspended_fs(&state.tasks, &state.scheduler, authority)
    }
    .unwrap_or_else(|e| fail(e.reason()));
    if observed != state.fs.after || observed != state.boundaries[index].fs_base {
        fail("android_pending_fs");
    }
    observed
}

fn observe(state: &mut runtime, base: u64) -> Result<android_stack::witness, &'static str> {
    android_stack::observe(
        &mut state.execution,
        &state.tasks,
        &state.circles,
        &state.scheduler,
        state.pending.as_ref().unwrap(),
        base,
    )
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
    pending_fs(state);
    if delivered != state.request {
        fail("android_observer_delivery");
    }
}

pub(super) fn read_stack(state: &mut runtime, value: scheduler_frame) -> (u64, u64, u64) {
    let read = caller_read::decode(1, value).unwrap_or_else(|_| fail("android_stack_read"));
    if pending_fs(state) != 0
        || read.source != state.boundaries[0].arguments[1]
        || read.length != 72
        || state.android.stack.is_some()
        || state.android.stage_rejections != 1
        || !state.fs.update.storage_is_cleared()
    {
        fail("android_stack_read_geometry");
    }
    let stack = observe(state, read.source).unwrap_or_else(|e| fail(e));
    let reply = state.read_caller(value);
    let mut delivered = [0; 72];
    let verified = reply == (0, 72, 0)
        && state.copy.sequence == 1
        && state.copy.address == stack.base
        && state.copy.length == stack.bytes.len()
        && state.copy.attempts == 1
        && state.copy.successes == 1
        && state.copy.rejections == 0
        && state.copy.bytes[..read.length] == stack.bytes
        && state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identities[2],
                read.destination,
                &mut delivered,
            )
            .is_ok()
        && delivered == stack.bytes;
    // Only the checked witness survives. Never archive this window into
    // the separate file-service pathname journal.
    state.copy.clear();
    if !verified || pending_fs(state) != 0 || !state.fs.update.storage_is_cleared() {
        fail("android_stack_readback");
    }
    state.android.stack = Some(stack);
    reply
}

pub(super) fn stage_fs(state: &mut runtime, value: scheduler_frame) -> (u64, u64, u64) {
    if pending_fs(state) != 0 || !state.fs.update.storage_is_cleared() {
        fail("android_stage_owner");
    }
    state.android.stage_attempts += 1;
    let base = value.source_index;
    let checked = observe(state, base);
    if state.android.stage_attempts == 1 {
        // Require the ownership check itself to reject the probe. Other
        // errors, including an invalid caller, cannot qualify the refusal.
        if checked != Err("android_stack_extent")
            || !state.fs.update.storage_is_cleared()
            || pending_fs(state) != 0
        {
            fail("android_stage_rejection");
        }
        state.android.rejected_base = base;
        state.android.stage_rejections += 1;
        return (native_status::invalid as u64, 0, 0);
    }
    let stack = state
        .android
        .stack
        .as_ref()
        .unwrap_or_else(|| fail("android_stage_unread"));
    stack
        .verify(&checked.unwrap_or_else(|e| fail(e)))
        .unwrap_or_else(|e| fail(e));
    if base != stack.base || state.android.stage_rejections != 1 {
        fail("android_stage_address");
    }
    // SAFETY: observe authenticated the full span for this sealed suspended
    // caller. The retained update does not publish a task or hardware base.
    unsafe {
        state.tls.stage_suspended_fs(
            &state.tasks,
            &state.scheduler,
            state.pending.as_ref().unwrap(),
            &mut state.fs.update,
            base,
        )
    }
    .unwrap_or_else(|e| fail(e.reason()));
    if pending_fs(state) != 0 || state.fs.update.proposed_base() != Some(base) {
        fail("android_stage_effect");
    }
    (0, state.sequence, 0)
}

// Both token and placement refusals must preserve the sealed pending call.
pub(super) fn reject_completion(
    state: &mut runtime,
    frame: *mut scheduler_frame,
    value: scheduler_frame,
) -> *mut scheduler_frame {
    if !state.frame_valid(frame) {
        fail("android_rejection_phase");
    }
    let current = pending_fs(state);
    let stack = state
        .android
        .stack
        .unwrap_or_else(|| fail("android_rejection_stack"));
    let mut refusal = observe(state, stack.base).unwrap_or_else(|e| fail(e));
    if state.sequence >= 11 {
        naming::verify_guard(
            &mut state.execution,
            &state.circles,
            &state.tasks,
            &state.scheduler,
            state.pending.as_ref().unwrap(),
            &stack,
            &mut refusal,
        );
    } else {
        stack.verify(&refusal).unwrap_or_else(|e| fail(e));
    }
    if pending_fs(state) != current {
        fail("android_rejection_effect");
    }
    match (
        state.scenario,
        state.calls,
        state.sequence,
        value.register_10,
    ) {
        (1..=last_launch, 6, 1, 2)
            if current == 0 && state.fs.update.proposed_base() == Some(stack.base) =>
        {
            state.android.rejected_token = value.register_10;
            state.android.completion_rejections += 1;
        }
        (2..=last_launch, 9, 2, 1)
            if current == stack.base
                && state.fs.update.storage_is_cleared()
                && state.android.refused_scalar.is_none() =>
        {
            // A completed FS transaction cannot authorize a scalar return.
            state.android.refused_scalar = Some(value.source_index);
        }
        (4..=last_launch, 23, 5, 4) | (4..=last_launch, 24, 5, 5) | (5..=last_launch, 27, 6, 5)
            if current == stack.base =>
        {
            tid::reject(state, value);
        }
        (3..=last_launch, 17, 4, 4)
        | (8..=last_launch, 47, 9, 9)
        | (11..=last_launch, 59, 12, 12)
        | (19..=last_launch, 96, 23, 23)
            if current == stack.base =>
        {
            mapping::reject_base(state, value.source_index)
        }
        (6..=last_launch, 33, 7, 5) if current == stack.base => access::reject(state, value),
        (7..=last_launch, 40 | 41, 8, _) if current == stack.base => entropy::reject(state, value),
        (9..=last_launch, 50, 10, 0) if current == stack.base => {
            naming::reject(state, value.source_index)
        }
        (10..=last_launch, 53, 11, 0)
            if current == stack.base
                && value.source_index == 1
                && state.android.refused_policy.is_none()
                && state.execution.android_state_named() =>
        {
            state.android.refused_policy =
                Some(state.pending.as_ref().unwrap().correlation_words());
        }
        (12..=last_launch, 62, 13, 0) if current == stack.base => {
            guard::reject(state, value.source_index)
        }
        (13..=last_launch, 66, 14, 0) if current == stack.base => {
            altstack::reject(state, value.source_index)
        }
        (14..=last_launch, 69, 15, 0) if current == stack.base => {
            naming::reject_stack(state, value.source_index)
        }
        (15..=last_launch, 72, 16, 0) if current == stack.base => {
            protection::reject(state, value.source_index)
        }
        (16..=last_launch, 75, 17, 0) if current == stack.base => {
            bss::reject(state, value.source_index)
        }
        (17..=last_launch, 78, 18, 0)
        | (17..=last_launch, 81, 19, 0)
        | (17..=last_launch, 84, 20, 0)
            if current == stack.base =>
        {
            bss::reject_globals(state, value.source_index)
        }
        (18..=last_launch, 87, 21, 0) | (18..=last_launch, 90, 22, 0) if current == stack.base => {
            tid::reject_query(state, value.source_index)
        }
        (20, 99, 24, 0) if current == stack.base => {
            naming::reject_allocator(state, value.source_index)
        }
        _ => fail("android_rejection_phase"),
    }
    // SAFETY: Only the authenticated observer's private return frame changes.
    unsafe {
        (*frame).accumulator = native_status::invalid as u64;
        (*frame).data = 0;
        (*frame).counter = 0;
    }
    frame
}

pub(super) fn complete(
    state: &mut runtime,
    frame: *mut scheduler_frame,
    value: scheduler_frame,
    caller_frame: *mut scheduler_frame,
    before: scheduler_frame,
) -> *mut scheduler_frame {
    let current = pending_fs(state);
    let index = state.sequence as usize - 1;
    let resume = value.data == 0;
    let sequence = state.sequence;
    let installing_fs = resume && sequence == 1;
    let publishing = resume && sequence == 4 && state.scenario >= 3;
    let publishing_state = resume && sequence == 9 && state.scenario >= 8;
    let publishing_page = resume && sequence == 23 && state.scenario >= 19;
    let publishing_stack = resume && sequence == 12 && state.scenario >= 11;
    let protecting = resume && sequence == 13 && state.scenario >= 12;
    let installing_stack = resume && sequence == 14 && state.scenario >= 13;
    let changing_globals = resume && state.scenario >= 17 && matches!(sequence, 18..=20);
    let querying = resume && state.scenario >= 18 && matches!(sequence, 21 | 22);
    let naming_allocator = resume && sequence == 24 && state.scenario >= 20;
    let naming_bss = resume && sequence == 17 && state.scenario >= 16;
    let reducing = resume && sequence == 16 && state.scenario >= 15;
    let naming_stack = resume && sequence == 15 && state.scenario >= 14;
    let naming = resume && sequence == 10 && state.scenario >= 9;
    let policy = resume && sequence == 11 && state.scenario >= 10;
    if (naming
        || policy
        || protecting
        || installing_stack
        || naming_stack
        || reducing
        || naming_bss
        || naming_allocator
        || changing_globals)
        && value.source_index != 0
    {
        return reject_completion(state, frame, value);
    }
    let registering = resume && sequence == 5 && state.scenario >= 4;
    let delivering = resume && sequence == 8 && state.scenario >= 7;
    if delivering && value.source_index != entropy_bytes {
        return reject_completion(state, frame, value);
    }
    if (registering || querying) && value.source_index != state.boundaries[2].result_bits {
        return reject_completion(state, frame, value);
    }
    if (publishing && !state.android.mapping.matches(value.source_index))
        || (publishing_state && !state.android.state_mapping.matches(value.source_index))
        || (publishing_page && !state.android.allocator_mapping.matches(value.source_index))
        || (publishing_stack && !state.android.stack_mapping.matches(value.source_index))
    {
        return reject_completion(state, frame, value);
    }
    let allowed = if !resume {
        sequence == terminal_sequence(state.scenario) && state.fs.update.storage_is_cleared()
    } else if installing_fs {
        state.scenario != 0
            && state.calls == 7
            && state.android.completion_rejections == 1
            && state.fs.update.proposed_base() == state.android.stack.map(|s| s.base)
            && value.register_10 == 1
            && current == 0
    } else if publishing {
        state.calls == 18
            && state.android.mapping.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if publishing_state {
        state.calls == 48
            && state.android.state_mapping.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if publishing_stack {
        state.calls == 60
            && state.android.stack_mapping.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if publishing_page {
        state.calls == 97
            && state.android.allocator_mapping.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if naming_allocator {
        state.calls == 100
            && state
                .android
                .allocator_name
                .ready(state.reply_correlations[index])
            && !state.execution.android_allocator_named()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if querying {
        state.calls == 88 + 3 * (sequence - 21)
            && state.android.tid.query_refused == Some(state.reply_correlations[index])
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if changing_globals {
        state.calls == 79 + 3 * (sequence - 18)
            && state.android.globals_refused == Some(state.reply_correlations[index])
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if naming_bss {
        state.calls == 76
            && state
                .android
                .bss_name
                .ready(state.reply_correlations[index])
            && !state.execution.android_bss_named()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if reducing {
        state.calls == 73
            && state.android.relro.ready(state)
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if naming_stack {
        state.calls == 70
            && state
                .android
                .stack_name
                .ready(state.reply_correlations[index])
            && !state.execution.android_stack_named()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if installing_stack {
        state.calls == 67
            && matches!(state.android.altstack, binding::registration::refused(_, _))
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if protecting {
        state.calls == 63
            && state.android.guard.ready(state)
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if policy {
        state.calls == 54
            && state.android.refused_policy == Some(state.reply_correlations[index])
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if naming {
        state.calls == 51
            && state.android.name.ready(state.reply_correlations[index])
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if registering {
        state.calls == 25
            && state.android.tid.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if delivering {
        state.calls == 42
            && state.android.entropy.ready()
            && state.fs.update.storage_is_cleared()
            && value.register_10 == sequence
    } else if sequence == 6 {
        state.scenario >= 5
            && state.calls == 28
            && state.android.tid.reused_token == 5
            && value.source_index == state.boundaries[2].result_bits
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else if sequence == 7 {
        state.scenario >= 6
            && state.calls == 34
            && state.android.access.ready(value.source_index)
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    } else {
        // The two scalar receipts belong to this launch only. Userspace
        // selects the value. Neither receipt can install or replace TLS.
        matches!(state.scenario, 2..=last_launch)
            && matches!((sequence, state.calls), (2, 10) | (3, 12))
            && state.android.refused_scalar == Some(value.source_index)
            && (sequence == 2 || state.boundaries[1].result_bits == value.source_index)
            && state.fs.update.storage_is_cleared()
            && value.register_10 == 0
    };
    if !allowed || state.file_source.is_some() || state.execution.has_loader_mapping() {
        fail("android_observer_completion");
    }
    let prepared = state
        .scheduler
        .prepare_call_reply(&mut state.tasks, &mut state.pending, &mut state.waiting)
        .unwrap_or_else(|_| fail("android_prepare"));
    state
        .execution
        .validate_suspended_caller(
            prepared.tasks(),
            &state.circles,
            prepared.scheduler(),
            prepared.authorization(),
        )
        .unwrap_or_else(|_| fail("android_reply_caller"));
    if prepared.transition().task() != state.identities[0]
        || prepared.transition().context() != scheduler_context::saved
        || prepared.authorization().correlation_words() != state.reply_correlations[index]
    {
        fail("android_reply_authorization");
    }
    if state.scenario != 0 {
        let stack = state
            .android
            .stack
            .as_ref()
            .unwrap_or_else(|| fail("android_reply_stack"));
        let mut live = android_stack::observe(
            &mut state.execution,
            prepared.tasks(),
            &state.circles,
            prepared.scheduler(),
            prepared.authorization(),
            stack.base,
        )
        .unwrap_or_else(|e| fail(e));
        if sequence >= 11 {
            naming::verify_guard(
                &mut state.execution,
                &state.circles,
                prepared.tasks(),
                prepared.scheduler(),
                prepared.authorization(),
                stack,
                &mut live,
            );
        } else {
            stack.verify(&live).unwrap_or_else(|e| fail(e));
        }
        // SAFETY: The prepared transition still binds this retained frame,
        // whose identity and full contents were authenticated at entry.
        if frame_words(unsafe { ptr::read(caller_frame) }) != frame_words(before)
            || (!installing_fs && current != stack.base)
        {
            fail("android_reply_preservation");
        }
    }
    if installing_fs {
        // SAFETY: Exact suspended owner, stack span, base and both frames
        // revalidated under the prepared transition. Commit immediately.
        unsafe {
            state.tls.commit_suspended_fs(
                prepared.tasks(),
                prepared.scheduler(),
                prepared.authorization(),
                &mut state.fs.update,
            )
        }
        .unwrap_or_else(|e| fail(e.reason()));
    }
    if sequence >= 5 {
        state.android.mapping.inspect(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.android.stack.as_ref().unwrap(),
            state.boundaries[3].result_bits,
        );
    }
    if sequence >= 10 {
        state.android.state_mapping.inspect_state(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.boundaries[8].result_bits,
        );
    }
    if sequence == 13 {
        state.android.stack_mapping.inspect_stack(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.boundaries[11].result_bits,
        );
    }
    if sequence >= 14 {
        state.android.guard.inspect(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.boundaries[11].result_bits,
        );
    }
    if sequence >= 24 {
        state.android.allocator_mapping.inspect_allocator(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.boundaries[22].result_bits,
        );
    }
    let allocator_label = (sequence >= 24).then(|| {
        let label = naming::observe::<27>(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.android.access.window.unwrap(),
            state.boundaries[23].arguments[4],
        );
        if label != *b"bionic_alloc_small_objects\0" {
            fail("android_allocator_label");
        }
        if sequence > 24 {
            state.android.allocator_name.checked(label, sequence, 24);
        }
        label
    });
    if state.scenario >= 6 && matches!(sequence, 7 | 8) {
        state
            .android
            .access
            .revalidate(&mut state.execution, &state.circles, &prepared, sequence);
    }
    // Validate the registered word under every successor ticket, including
    // the prepared replies that publish subsequent allocations.
    let next = (state.scenario >= 4 && sequence >= 5).then(|| {
        state.android.tid.prepare(
            &mut state.execution,
            &state.circles,
            &prepared,
            tid::context {
                address: state.boundaries[4].arguments[0],
                fs: current,
                incarnation: state.incarnation,
            },
            registering.then_some(value.source_index),
            !resume,
        )
    });
    let name = (state.scenario >= 9 && sequence >= 10).then(|| {
        naming::observe(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.android.access.window.unwrap(),
            state.boundaries[9].arguments[4],
        )
    });
    // Prepare the thread-local binding under the same scheduler transition
    // as the existing name and TID. Publish only after that transition commits.
    let signal_stack = (installing_stack || sequence >= 15).then(|| {
        let operation = if installing_stack {
            altstack::action::register(value.source_index)
        } else {
            let args = state.boundaries[14].arguments;
            let span = [args[2], args[3]];
            if resume {
                altstack::action::advance(span)
            } else {
                altstack::action::retire(span)
            }
        };
        altstack::prepare(
            &state.android.altstack,
            &mut state.execution,
            &state.circles,
            &prepared,
            &state.boundaries[index],
            state.incarnation,
            operation,
        )
    });
    if publishing || publishing_state {
        let proposal = if publishing_state {
            state.android.state_mapping.take()
        } else {
            state.android.mapping.take()
        };
        memory::with_frame_allocator(|allocator| {
            state.execution.commit_android_mapping(
                allocator,
                &mut state.circles,
                prepared,
                proposal,
                value.source_index,
            )
        })
        .unwrap_or_else(|e| fail(e.reason()));
    } else if publishing_stack {
        let fresh = name.unwrap();
        state.android.name.checked(fresh, sequence, 10);
        let proposal = state.android.stack_mapping.take();
        memory::with_frame_allocator(|allocator| {
            state.execution.commit_android_stack_mapping(
                allocator,
                &mut state.circles,
                prepared,
                proposal,
                value.source_index,
                fresh,
            )
        })
        .unwrap_or_else(|e| fail(e.reason()));
    } else if protecting {
        let fresh = name.unwrap();
        state.android.name.checked(fresh, sequence, 10);
        let args = state.boundaries[index].arguments;
        memory::with_frame_allocator(|allocator| {
            state.execution.commit_android_stack_guard(
                allocator,
                &state.circles,
                prepared,
                [args[0], args[1]],
                fresh,
            )
        })
        .unwrap_or_else(|e| fail(e.reason()));
    } else if naming {
        let args = state.boundaries[9].arguments;
        let label = name.unwrap();
        state
            .execution
            .commit_android_name(prepared, [args[2], args[3]], label);
        state.android.name.committed(label);
    } else if state.scenario >= 14 && sequence >= 15 {
        // The original name source remains in the interpreter's initialized
        // window. Never use the successor's arguments as a label pointer.
        let args = state.boundaries[14].arguments;
        let label = naming::observe(
            &mut state.execution,
            &state.circles,
            &prepared,
            state.android.access.window.unwrap(),
            args[4],
        );
        let fresh = name.unwrap();
        state.android.name.checked(fresh, sequence, 10);
        if !naming_stack {
            state.android.stack_name.checked(label, sequence, 15);
        }
        let mut check = protection::inspection {
            images: &mut state.readonly_images,
            scratch: &mut state.mapping_readback,
            circles: &state.circles,
            terminal: !resume,
        };
        let bss = (state.scenario >= 16 && sequence >= 17).then(|| {
            state.android.prepare_bss(
                &mut state.execution,
                &prepared,
                &mut check,
                state.boundaries[16].arguments,
                sequence,
            )
        });
        let bss_label = bss.as_ref().map(|update| update.label);
        let allocator = allocator_label
            .filter(|_| state.scenario >= 20)
            .map(|bytes| {
                let args = state.boundaries[23].arguments;
                crate::arch::x86_64::owned_execution::android_mapping::allocator_update {
                    request: naming_allocator.then_some([args[2], args[3]]),
                    label: bytes,
                }
            });
        let names = state.execution.prepare_android_names(
            &prepared,
            fresh,
            naming_stack.then_some([args[2], args[3]]),
            label,
            bss,
            allocator,
        );
        if changing_globals {
            check.apply_globals(&mut state.execution, &prepared, &state.boundaries[index]);
            state.android.globals_refused = None;
        }
        if state.scenario >= 15 && sequence >= 16 {
            let args = state.boundaries[15].arguments;
            state.android.relro.apply(
                &mut state.execution,
                &prepared,
                check,
                reducing.then_some([args[0], args[1], args[2]]),
            );
        }
        let page =
            publishing_page.then(|| (state.android.allocator_mapping.take(), value.source_index));
        state
            .execution
            .commit_android_names(prepared, names, &mut state.circles, page);
        if naming_allocator {
            state
                .android
                .allocator_name
                .committed(allocator_label.unwrap());
        }
        if naming_bss {
            state.android.bss_name.committed(bss_label.unwrap());
        }
        if naming_stack {
            state.android.stack_name.committed(label);
        }
    } else if let Some(fresh) = name {
        state.android.name.checked(fresh, sequence, 10);
        state
            .execution
            .commit_android_named_successor(prepared, fresh);
    } else {
        if delivering {
            state.android.entropy.deliver(
                &mut state.execution,
                &state.circles,
                &prepared,
                &state.boundaries[index],
            );
        }
        prepared.commit();
    }
    if let Some(binding) = signal_stack {
        state.android.altstack = binding;
    }
    if querying {
        state.android.tid.query_refused = None;
    }
    if let Some(binding) = next {
        state.android.tid.binding = binding;
    }
    state.request.fill(0);
    state.sequence = 0;
    if resume {
        if !state.fs.update.storage_is_cleared() || !state.tls.kernel_is_clean() {
            fail("android_commit_cleanup");
        }
        if installing_fs {
            state.fs.after = state.android.stack.unwrap().base;
        }
        // SAFETY: Both retained frames remain pinned in the execution group.
        // Only caller RAX and the delayed native receipt change.
        unsafe {
            (*caller_frame).accumulator = value.source_index;
            (*frame).accumulator = 0;
            (*frame).data = sequence;
            (*frame).counter = if delivering { entropy_bytes } else { 0 };
            state.reply_frames[index][1] = frame_words(ptr::read(caller_frame));
        }
        if state.reply_frames[index][1] != frame_words(returned_frame(before, value.source_index)) {
            fail("android_reply_frame");
        }
        state.boundaries[index].result_bits = value.source_index;
        state.last_committed = sequence;
        state.caller_returns += 1;
        return state.select(0);
    }
    // The terminal exchange consumes authority without publishing a result
    // or selecting this caller for IRET. Both tasks retain their mappings.
    state.fs.retired_fs = current;
    state.terminal_frames = [
        frame_words(before),
        // SAFETY: The supervisor frame remains owned until group teardown.
        frame_words(unsafe { ptr::read(caller_frame) }),
    ];
    if state.terminal_frames[0] != state.terminal_frames[1] {
        fail("android_observer_frame");
    }
    state.retire_pair(None)
}

pub(super) fn capture_fault(state: &mut runtime, observer_fault: bool) {
    if state.fs.committed() && !state.terminal[0] {
        state.fs.retired_fs = if observer_fault {
            pending_fs(state)
        } else {
            state
                .tls
                .get_fs(state.identities[0])
                .unwrap_or_else(|e| fail(e.reason()))
        };
    }
    // A contained fault cannot qualify. retire_tls discards any inert update.
    state.android.stack = None;
    state.android.altstack = binding::registration::empty;
    state.android.tid = tid::event::default();
    state.android.access = access::event::default();
    state.android.entropy = entropy::event::default();
    state.android.name = naming::event::default();
    state.android.stack_name = naming::event::default();
    state.android.bss_name = naming::event::default();
    state.android.allocator_name = naming::event::default();
    state.android.globals_refused = None;
    protection::clear(&mut state.readonly_images);
    state.android.relro = protection::event::empty;
}

pub(super) fn qualified(state: &runtime) -> bool {
    let terminal = terminal_sequence(state.scenario);
    let index = terminal as usize - 1;
    let profile = match state.scenario {
        0 => state.calls == 5 && state.android.stack.is_none() && !state.fs.committed(),
        1..=last_launch => {
            matches!(
                (state.scenario, state.calls),
                (1, 11)
                    | (2, 16)
                    | (3, 22)
                    | (4, 29)
                    | (5, 32)
                    | (6, 38)
                    | (7, 46)
                    | (8, 52)
                    | (9, 55)
                    | (10, 58)
                    | (11, 64)
                    | (12, 67)
                    | (13, 71)
                    | (14, 74)
                    | (15, 77)
                    | (16, 80)
                    | (17, 89)
                    | (18, 95)
                    | (19, 101)
                    | (20, 104)
            ) && state
                .android
                .stack
                .is_some_and(|stack| stack.base == state.fs.after)
                && state.android.stage_attempts == 2
                && state.android.stage_rejections == 1
                && state.android.completion_rejections == 1
                && state.fs.committed()
                && state.boundaries[1..=index]
                    .iter()
                    .all(|call| call.fs_base == state.fs.after)
                && state.fs.retired_fs == state.fs.after
                && state.fs.zero_task_entries == 0b110
        }
        _ => false,
    };
    profile
        && state.android.mapping.qualified(state)
        && state.android.state_mapping.state_qualified(state)
        && state.android.stack_mapping.stack_qualified(state)
        && state.android.allocator_mapping.allocator_qualified(state)
        && state.android.guard.qualified(state)
        && altstack::qualified(state)
        && state.android.tid.qualified(state)
        && state.android.access.qualified(state)
        && state.android.entropy.qualified(state)
        && naming::qualified(state)
        && state.android.relro.qualified(state)
        && bss::globals_qualified(state)
        && match state.android.refused_policy {
            Some(ticket) => {
                state.scenario >= 10
                    && ticket == state.reply_correlations[10]
                    && state.boundaries[10].result_bits == 0
            }
            None => state.scenario < 10,
        }
        && state.raw_calls == terminal
        && state.caller_returns == terminal - 1
        && state.last_committed == state.caller_returns
        && match state.android.refused_scalar {
            Some(result) => {
                matches!(state.scenario, 2..=last_launch)
                    && state.boundaries[1].result_bits == result
                    && state.boundaries[2].result_bits == result
            }
            None => state.scenario < 2,
        }
        && state.next_sequence == state.raw_calls + 1
        && state.started == [true; 3]
        && state.fault_vector == 0
        && state.boundaries[0].fs_base == 0
        && state.terminal_frames[0] == state.reply_frames[index][0]
        && state.terminal_frames[1] == state.terminal_frames[0]
        && state.file_binding.is_none()
        && state.file_source.is_none()
        && !state.execution.has_loader_mapping()
        && state.process_exit.is_none()
        && state.fs.update.storage_is_cleared()
        && state.path_copies.iter().all(copy_observation::is_clear)
}

fn emit_fs(state: &runtime, serial: &mut serial_port) {
    let event = &state.android;
    let stack = event.stack.as_ref().unwrap();
    let first = &state.boundaries[0];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.fs_reply","level":"info","scenario":{},"sequence":{},"stage_token":{},"result_bits":{},"fs_before":{},"fs_after":{},"retired_fs":{},"rejected_base":{},"stage_attempts":{},"stage_rejections":{},"rejected_token":{},"completion_rejections":{},"zero_task_entries":{}"#,
        state.scenario,
        first.sequence,
        first.sequence,
        first.result_bits,
        first.fs_base,
        state.fs.after,
        state.fs.retired_fs,
        event.rejected_base,
        event.stage_attempts,
        event.stage_rejections,
        event.rejected_token,
        event.completion_rejections,
        state.fs.zero_task_entries
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(first));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[0][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[0][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[0]);
    relro::emit_words(serial, "next_correlation_hex", &state.reply_correlations[1]);
    let _ = write!(
        serial,
        r#","read_sequence":{},"read_address":{},"read_bytes":{},"readback_verified":true,"copy_cleared":true"#,
        first.sequence,
        stack.base,
        stack.bytes.len()
    );
    registration::emit_field(serial, "stack_hex", &stack.bytes);
    let _ = writeln!(
        serial,
        r#","witness_revalidated":true,"refusals_preserved":true,"stage_cleared":true}}"#
    );
}

fn emit_identity(state: &runtime, serial: &mut serial_port, index: usize) {
    let call = &state.boundaries[index];
    let rejected_token = if index == 5 {
        state.android.tid.reused_token
    } else {
        u64::from(index == 1 && state.android.refused_scalar.is_some())
    };
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.identity_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"rejected_token":{},"completion_rejections":{},"fs_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        rejected_token,
        u64::from(rejected_token != 0),
        call.fs_base,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(serial, "frame_before_hex", &state.reply_frames[index][0]);
    relro::emit_words(serial, "frame_after_hex", &state.reply_frames[index][1]);
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[index]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[index + 1],
    );
    let _ = writeln!(
        serial,
        r#","pending_preserved":true,"stage_cleared":true}}"#
    );
}

fn emit_scalar(
    state: &runtime,
    serial: &mut serial_port,
    index: usize,
    event: &str,
    rejected: u64,
) {
    let call = &state.boundaries[index];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.{event}","level":"info","scenario":{},"sequence":{},"result_bits":{},"rejected_result":{rejected},"completion_rejections":1,"fs_base":{}"#,
        state.scenario, call.sequence, call.result_bits, call.fs_base,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    for (key, words) in ["frame_before_hex", "frame_after_hex"]
        .into_iter()
        .zip(&state.reply_frames[index])
    {
        relro::emit_words(serial, key, &projection::frame(words, call.sequence));
    }
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[index]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[index + 1],
    );
    let _ = writeln!(
        serial,
        r#","argument_count":{},"frame_projected":true,"pending_preserved":true}}"#,
        projection::argument_count(call.sequence)
    );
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
    if state.scenario != 0 {
        emit_fs(state, serial);
    }
    for index in 1..(state.caller_returns as usize).min(3) {
        emit_identity(state, serial, index);
    }
    if state.scenario >= 3 {
        mapping::emit(state, serial);
    }
    if state.scenario >= 4 {
        tid::emit(state, serial);
    }
    if state.scenario >= 5 {
        emit_identity(state, serial, 5);
    }
    if state.scenario >= 6 {
        access::emit(state, serial);
    }
    if state.scenario >= 7 {
        entropy::emit(state, serial);
    }
    if state.scenario >= 8 {
        mapping::emit_state(state, serial);
    }
    if state.scenario >= 9 {
        naming::emit(state, serial, naming::kind::random_state);
    }
    if state.scenario >= 10 {
        emit_scalar(state, serial, 10, "scheduler_reply", 1);
    }
    if state.scenario >= 11 {
        mapping::emit_stack(state, serial);
    }
    if state.scenario >= 12 {
        guard::emit(state, serial);
    }
    if state.scenario >= 13 {
        altstack::emit(state, serial);
    }
    if state.scenario >= 14 {
        naming::emit(state, serial, naming::kind::stack);
    }
    if state.scenario >= 15 {
        protection::emit(state, serial, 15);
    }
    if state.scenario >= 16 {
        naming::emit(state, serial, naming::kind::bss);
    }
    if state.scenario >= 17 {
        for index in 17..=19 {
            protection::emit(state, serial, index);
        }
    }
    if state.scenario >= 18 {
        for index in 20..=21 {
            emit_scalar(
                state,
                serial,
                index,
                "thread_reply",
                state.android.tid.rejected_result,
            );
        }
    }
    if state.scenario >= 19 {
        mapping::emit_allocator(state, serial);
    }
    if state.scenario >= 20 {
        naming::emit(state, serial, naming::kind::allocator);
    }
    let held = &state.boundaries[state.raw_calls as usize - 1];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.held","level":"info","scenario":{},"sequence":{},"request_hex":""#,
        state.scenario, held.sequence
    );
    emit_hex(serial, &invocation_bytes(held));
    let _ = write!(serial, r#"","frame_before_hex":""#);
    let projected = held.sequence >= 11;
    let public = |words: &[u64; 22]| {
        if projected {
            projection::frame(words, held.sequence)
        } else {
            *words
        }
    };
    emit_frame(serial, &public(&state.terminal_frames[0]));
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_frame(serial, &public(&state.terminal_frames[1]));
    if projected {
        let _ = writeln!(
            serial,
            r#"","pending_preserved":true,"argument_count":{},"frame_projected":true}}"#,
            projection::argument_count(held.sequence)
        );
    } else {
        let _ = writeln!(serial, r#"","pending_preserved":true}}"#);
    }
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
