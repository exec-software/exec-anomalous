#![forbid(unsafe_code)]

//! Authenticate the original stack window and the guarded allocation
//! independently. Neither a read nor a refused reply installs a binding.
use super::*;
use crate::scheduler::prepared_scheduler_call_reply;
use binding::{owner, registration as stack_registration, width};

fn thread(
    execution: &owned_execution_group<3>,
    call: &scheduler_call_authorization,
    incarnation: u64,
    fs: u64,
) -> owner {
    owner {
        caller: call.caller(),
        veil: call.veil(),
        incarnation,
        root: execution.root(0).unwrap_or_else(|e| fail(e)),
        fs,
        span: execution
            .android_guarded_span(call)
            .unwrap_or_else(|| fail("android_altstack_owner")),
    }
}

fn source(execution: &owned_execution_group<3>, request: &boundary) -> u64 {
    let bounds = execution.admission(0).unwrap_or_else(|e| fail(e)).bounds();
    let address = request.arguments[0];
    if request.arguments[1] != 0
        || !binding::source(
            [bounds.stack_start(), bounds.stack_end()],
            request.stack_pointer,
            address,
        )
    {
        fail("android_altstack_window");
    }
    address
}

pub(in super::super) fn read_descriptor(
    state: &mut runtime,
    value: scheduler_frame,
) -> (u64, u64, u64) {
    let fs = pending_fs(state);
    let read = caller_read::decode(14, value).unwrap_or_else(|_| fail("android_altstack_read"));
    if read.source != source(&state.execution, &state.boundaries[13])
        || read.length != width
        || fs != state.android.stack.unwrap().base
        || state.android.altstack != stack_registration::empty
        || !state.fs.update.storage_is_cleared()
    {
        fail("android_altstack_geometry");
    }
    let who = thread(
        &state.execution,
        state.pending.as_ref().unwrap(),
        state.incarnation,
        fs,
    );
    let reply = state.read_caller(value);
    let mut delivered = [0; width];
    let verified = reply == (0, width as u64, 0)
        && state.copy.sequence == 14
        && state.copy.address == read.source
        && state.copy.length == width
        && state.copy.attempts == 1
        && state.copy.successes == 1
        && state.copy.rejections == 0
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
        && delivered == state.copy.bytes[..width];
    state.copy.clear();
    let observed = state.android.altstack.deliver(
        who,
        state.reply_correlations[12],
        state.reply_correlations[13],
        &delivered,
    );
    random::erase(&mut delivered);
    if !verified || pending_fs(state) != fs {
        fail("android_altstack_delivery");
    }
    state.android.altstack = observed.unwrap_or_else(|| fail("android_altstack_descriptor"));
    reply
}

pub(super) fn reject(state: &mut runtime, result: u64) {
    let call = state.pending.as_ref().unwrap();
    let who = thread(&state.execution, call, state.incarnation, state.fs.after);
    state.android.altstack = state
        .android
        .altstack
        .refuse(who, call.correlation_words(), result)
        .unwrap_or_else(|| fail("android_altstack_refusal"));
}

pub(super) fn can_name(state: &runtime) -> bool {
    let call = state.pending.as_ref().unwrap();
    let who = thread(&state.execution, call, state.incarnation, state.fs.after);
    let args = state.boundaries[14].arguments;
    state
        .android
        .altstack
        .advance(who, call.correlation_words(), [args[2], args[3]])
        .is_some()
}

pub(super) enum action {
    register(u64),
    name,
    retire([u64; 2]),
}

pub(super) fn prepare(
    binding: &stack_registration,
    execution: &mut owned_execution_group<3>,
    circles: &circle_table,
    prepared: &prepared_scheduler_call_reply<'_>,
    request: &boundary,
    incarnation: u64,
    operation: action,
) -> stack_registration {
    let call = prepared.authorization();
    let who = thread(execution, call, incarnation, request.fs_base);
    let ticket = call.correlation_words();
    match operation {
        action::register(bits) => {
            let mut fresh = [0; width];
            let address = source(execution, request);
            execution
                .copy_from_suspended_caller(
                    prepared.tasks(),
                    circles,
                    prepared.scheduler(),
                    call,
                    address,
                    &mut fresh,
                )
                .unwrap_or_else(|_| fail("android_altstack_reread"));
            let next = binding.prepare(who, ticket, &fresh, bits);
            random::erase(&mut fresh);
            next.unwrap_or_else(|| fail("android_altstack_prepare"))
        }
        // Once registered, never consult the old stack_t pointer again.
        action::name => binding
            .advance(who, ticket, [request.arguments[2], request.arguments[3]])
            .unwrap_or_else(|| fail("android_altstack_name")),
        action::retire(span) => binding
            .retire(who, ticket, span)
            .unwrap_or_else(|| fail("android_altstack_retire")),
    }
}

pub(super) fn qualified(state: &runtime) -> bool {
    if state.scenario < 13 {
        return state.android.altstack == stack_registration::empty;
    }
    let stack_registration::retired([base, length]) = state.android.altstack else {
        return false;
    };
    let request = &state.boundaries[14];
    state.execution.has_android_stack_guard()
        && state.boundaries[13].result_bits == 0
        && [base, length] == [request.arguments[2], request.arguments[3]]
}

pub(super) fn emit(state: &runtime, serial: &mut serial_port) {
    let stack_registration::retired([base, length]) = state.android.altstack else {
        fail("android_altstack_not_retired");
    };
    if state.execution.has_android_stack_mapping() {
        fail("android_altstack_mapping_live");
    }
    let call = &state.boundaries[13];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.android_linker_test.altstack_reply","level":"info","scenario":{},"sequence":{},"result_bits":{},"descriptor_address":{},"descriptor_bytes":{},"address":{},"byte_length":{},"flags":0,"rejected_result":1,"completion_rejections":1,"fs_base":{}"#,
        state.scenario,
        call.sequence,
        call.result_bits,
        call.arguments[0],
        width,
        base,
        length,
        call.fs_base,
    );
    registration::emit_field(serial, "request_hex", &invocation_bytes(call));
    relro::emit_words(
        serial,
        "frame_before_hex",
        &projection::frame(&state.reply_frames[13][0], 14),
    );
    relro::emit_words(
        serial,
        "frame_after_hex",
        &projection::frame(&state.reply_frames[13][1], 14),
    );
    relro::emit_words(serial, "correlation_hex", &state.reply_correlations[13]);
    relro::emit_words(
        serial,
        "next_correlation_hex",
        &state.reply_correlations[14],
    );
    let _ = writeln!(
        serial,
        r#","argument_count":2,"frame_projected":true,"pending_preserved":true,"guard_preserved":true,"descriptor_verified":true,"registered":true,"retired":true,"resources_restored":true}}"#
    );
}
