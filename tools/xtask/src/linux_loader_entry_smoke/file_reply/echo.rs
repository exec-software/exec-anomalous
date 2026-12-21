//! Echo first leaves the nonblocking entropy probe suspended. Its next
//! lifetime returns an unavailable result and reaches CLOCK_MONOTONIC.

use super::*;
use anomalous_veil_protocol::loader_getrandom_policy::unsupported_getrandom;
use zero::words;

const getrandom: u64 = stack_limit::next_sequence;
pub(super) const last_call: u64 = getrandom + 1;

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
        last_call if !returned => (
            228,
            [1, 0x7fff_0000_fba0, 1, 0x1_001a_7e80, 0, 0],
            0x1_000e_ca7d,
            0x7fff_0000_fb98,
            0x7fff_0000_fba0,
        ),
        _ => return Err("echo resumed past the observed clock request".into()),
    };
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence && request.number() == number && request.arguments() == args,
        "echo differs from the observed libc invocation",
    )?;
    if returned {
        let error = required_number(boundary, events[9], "result_bits")?;
        check(
            error == (-38i64) as u64
                && unsupported_getrandom(request, stack_limit::sequence) == Some(error),
            "echo getrandom must return the exact unavailable error",
        )?;
    }
    // The shared hardware check verifies 0f05 in the retained libc RX file
    // and binds both RIP and RCX to the instruction immediately after it.
    require_number(boundary, events[9], "syscall_instruction", instruction)?;
    require_number(boundary, events[9], "stack_pointer", rsp)?;
    require_number(boundary, events[9], "r11", 0x246)?;
    // Bind even the preserved words that have no raw syscall field. The
    // common checks compare the full frame and permit only a returned RAX.
    check(
        [
            frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
        ] == [rbx, 0x7fff_0000_fbd0, 0x7fff_0000_fc88, 0, 0x1_0020_5960, 0],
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
