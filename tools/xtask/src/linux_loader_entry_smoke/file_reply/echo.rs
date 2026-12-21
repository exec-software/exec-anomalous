//! Echo first leaves the nonblocking entropy probe suspended. Its next
//! lifetime returns an unavailable result and reaches CLOCK_MONOTONIC.
//! Later lifetimes commit one and then two samples on the caller stack.

use super::*;
use anomalous_veil_protocol::{
    loader_clock_policy::monotonic_destination, loader_getrandom_policy::unsupported_getrandom,
};
use zero::words;

const getrandom: u64 = stack_limit::next_sequence;
const clock: u64 = getrandom + 1;
const second_clock: u64 = clock + 1;
pub(super) const last_call: u64 = second_clock + 1;
pub(super) const clock_event: &str = "kernel.linux_loader_entry_test.monotonic_clock";
const clock_output: u64 = 0x7fff_0000_fba0;

pub(super) fn verify_invocation(
    boundary: &structured_record,
    frame: &[u64; 22],
    sequence: u64,
    returned: bool,
) -> Result<(), String> {
    // These are the actual full-width arguments, including registers whose
    // values do not participate in the corresponding Linux service policy.
    let (number, args, instruction, rsp, rbx) = match sequence {
        getrandom => (
            318,
            [0x1_0020_b178, 8, 1, 0x1_001a_7e80, 0, 0],
            0x1_000a_9e87,
            0x7fff_0000_fba0,
            0x22,
        ),
        clock | second_clock => (
            228,
            [1, 0x7fff_0000_fba0, 1, 0x1_001a_7e80, 0, 0],
            0x1_000e_ca7d,
            0x7fff_0000_fb98,
            0x7fff_0000_fba0,
        ),
        last_call => (
            12,
            [0, 0x1_0020_4b20, 0x1_0020_4b20, 1, 0x2_1000, 0],
            0x1_0011_da49,
            0x7fff_0000_fad8,
            0x2_1000,
        ),
        _ => return Err("echo resumed past the observed brk query".into()),
    };
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence && request.number() == number && request.arguments() == args,
        "echo differs from the observed libc invocation",
    )?;
    if sequence == last_call {
        check(
            !returned,
            "echo returned to the caller after the held brk query",
        )?;
    }
    if returned && sequence == getrandom {
        let error = required_number(boundary, events[9], "result_bits")?;
        check(
            error == (-38i64) as u64
                && unsupported_getrandom(request, stack_limit::sequence) == Some(error),
            "echo getrandom must return the exact unavailable error",
        )?;
    }
    if returned && matches!(sequence, clock | second_clock) {
        require_number(boundary, events[9], "result_bits", 0)?;
    }
    // The shared hardware check verifies 0f05 in the retained libc RX file
    // and binds both RIP and RCX to the instruction immediately after it.
    require_number(boundary, events[9], "syscall_instruction", instruction)?;
    require_number(boundary, events[9], "stack_pointer", rsp)?;
    require_number(boundary, events[9], "r11", 0x246)?;
    if sequence == last_call {
        return check(
            [
                frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
            ] == [
                rbx,
                0x7fff_0000_fb00,
                0,
                0x1_0020_bd70,
                0x1_0020_4b20,
                0x1_0020_4ac0,
            ],
            "echo preserved registers differ from the suspended brk caller",
        );
    }
    // The same wrapper runs twice. Between samples libc shifts a live
    // value into the high half of R12. Its upper bits vary with time. The
    // full saved word must still be identical on both sides of suspension.
    let r12_valid = if sequence == second_clock {
        frame[11] as u32 == 0
    } else {
        frame[11] == 0x7fff_0000_fc88
    };
    check(
        r12_valid
            && [frame[1], frame[4], frame[12], frame[13], frame[14]]
                == [rbx, 0x7fff_0000_fbd0, 0, 0x1_0020_5960, 0],
        "echo preserved registers differ from the suspended caller",
    )
}

pub(super) fn verify_chain(
    flow: &flow,
    limits: &structured_record,
    scenario: u64,
) -> Result<(), String> {
    let generation = scenario - stack_scenario + 1;
    let pending = stack_limit::sequence + generation;
    check(
        flow.raw_calls() == pending && flow.replies.len() as u64 == pending - 1,
        "echo lacks an exact committed prefix and one held successor",
    )?;
    // Each fresh scheduler allocates one pair per invocation. No earlier
    // scenario may supply a plausible reply or successor.
    let correlation = |sequence: u64| [generation, 0, sequence * 2 - 1, sequence * 2];
    for sequence in 11..pending {
        let reply = &flow.replies[sequence as usize - 1];
        check(
            words::<4>(reply, events[10], "correlation_hex")? == correlation(sequence),
            "echo reply belongs to another scheduler lifetime or invocation",
        )?;
    }
    check(
        words::<4>(limits, stack_limit::event, "next_correlation_hex")?
            == correlation(stack_limit::next_sequence),
        "echo stack limit is detached from its held successor",
    )
}

// Widen before multiplying. A u64 tick times the proven PIT divisor and
// nanoseconds per second fits in u128, but the native result must fit u64.
fn elapsed(tick: u64) -> Result<u64, String> {
    u64::try_from(u128::from(tick) * 11_932 * 1_000_000_000 / 1_193_182)
        .map_err(|_| "echo monotonic sample exceeds the native clock range".into())
}

pub(super) fn verify_clock(
    record: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
    seq: u64,
) -> Result<u64, String> {
    let request = stack_output::journal {
        name: clock_event,
        seq,
        address: clock_output,
        additional: &["tick", "elapsed_ns", "clock_rejections"],
    }
    .verify(record, flow, plan, scenario)?;
    check(
        monotonic_destination(request, seq - 1) == Some(clock_output),
        "echo clock output is detached from the acknowledged monotonic request",
    )?;
    require_number(record, clock_event, "clock_rejections", 3)?;
    let ns = elapsed(required_number(record, clock_event, "tick")?)?;
    require_number(record, clock_event, "elapsed_ns", ns)?;
    let expected = [ns / 1_000_000_000, ns % 1_000_000_000];
    check(
        words::<2>(record, clock_event, "stage_bytes_hex")? == expected
            && words::<2>(record, clock_event, "after_hex")? == expected,
        "echo clock output is not the exact little-endian timespec for this tick",
    )?;
    let generation = scenario - stack_scenario + 1;
    check(
        words::<4>(record, clock_event, "next_correlation_hex")?
            == [generation, 0, seq * 2 + 1, seq * 2 + 2],
        "echo clock sample is detached from its held successor",
    )?;
    Ok(ns)
}
