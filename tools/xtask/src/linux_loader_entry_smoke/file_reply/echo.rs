//! Echo is the only lifetime in this image. After the loader resumes, libc
//! requests eight nonblocking random bytes. The caller stays suspended.

use super::*;
use zero::words;

pub(super) fn verify_stop(boundary: &structured_record, frame: &[u64; 22]) -> Result<(), String> {
    let held = boundary_invocation(boundary)?;
    check(
        held.sequence() == stack_limit::next_sequence
            && held.number() == 318
            && held.arguments() == [0x1_0020_b178, 8, 1, 0x1_001a_7e80, 0, 0],
        "echo did not stop at the observed libc getrandom request",
    )?;
    // The shared hardware check verifies 0f05 in the retained libc RX file
    // and binds both RIP and RCX to the instruction immediately after it.
    require_number(boundary, events[9], "syscall_instruction", 0x1_000a_9e87)?;
    require_number(boundary, events[9], "stack_pointer", 0x7fff_0000_fba0)?;
    require_number(boundary, events[9], "r11", 0x246)?;
    // Bind even the preserved words that have no raw syscall field. Both
    // terminal frame samples must still describe the original suspension.
    check(
        [
            frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
        ] == [
            0x22,
            0x7fff_0000_fbd0,
            0x7fff_0000_fc88,
            0,
            0x1_0020_5960,
            0,
        ],
        "echo getrandom preserved registers differ from the suspended caller",
    )
}

pub(super) fn verify_chain(flow: &flow, limits: &structured_record) -> Result<(), String> {
    check(
        flow.raw_calls() == stack_limit::next_sequence
            && flow.replies.len() as u64 == stack_limit::sequence,
        "echo must retire with the stack limit as the last committed reply",
    )?;
    // This fresh scheduler starts at generation one and allocates one pair
    // per invocation. No earlier scenario may supply a plausible successor.
    let correlation = |sequence: u64| [1, 0, sequence * 2 - 1, sequence * 2];
    for sequence in 11..=stack_limit::sequence {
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
