//! The prlimit64 query publishes the actual fixed stack span as both limits.
//! It neither changes a resource limit nor consumes the file-read service.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.stack_limit";
pub(super) const sequence: u64 = interpreter_relro::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) fn output_address(profile: program_profile) -> u64 {
    match profile {
        program_profile::true_program => 0x7fff_0000_faa0,
        program_profile::echo => 0x7fff_0000_fa90,
    }
}

const length: usize = 16;
const stack_bytes: u64 = stack_end - stack_start;

fn verify_output(
    record: &structured_record,
    boundary: &structured_record,
    plan: &[u64; plan_word_count],
    address: u64,
) -> Result<(), String> {
    let rsp = required_number(boundary, events[9], "stack_pointer")?;
    check(
        plan[10..12] == [stack_start, stack_end]
            && plan[40..43] == [stack_start, stack_bytes / memory_frame_size, 3]
            && required_number(boundary, events[9], "arg3")? == address
            && rsp.checked_add(8) == Some(address)
            && (stack_start..stack_end).contains(&rsp)
            && address + length as u64 <= stack_end,
        "prlimit64 output does not start immediately above RSP on the initial RW/NX stack",
    )?;
    check(
        plan[16..40].chunks_exact(3).all(|region| {
            region[1] == 0
                || region[1]
                    .checked_mul(memory_frame_size)
                    .and_then(|size| region[0].checked_add(size))
                    .is_some_and(|end| end <= stack_start || region[0] >= stack_end)
        }),
        "prlimit64 stack is not a unique mapping in the launch plan",
    )?;
    // The preimage is mutable caller data. Constrain its full extent without
    // substituting either initialized source bytes or an assumed zero buffer.
    decode_hex(record, event, "before_hex", length)?;
    let expected = [stack_bytes; 2];
    check(
        words::<2>(record, event, "stage_bytes_hex")? == expected
            && words::<2>(record, event, "after_hex")? == expected,
        "staged or published prlimit64 limits differ from the admitted stack size",
    )
}

pub(super) fn verify(
    record: &structured_record,
    interpreter: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let address = output_address(flow.profile);
    let numbers = [
        ("sequence", sequence),
        ("next_sequence", next_sequence),
        ("address", address),
        ("length", length as u64),
        ("stack_base", stack_start),
        ("stack_bytes", stack_bytes),
        ("stage_token", sequence),
        ("result_bits", 0),
        ("early_rejections", 1),
        ("stage_rejections", 8),
        ("completion_rejections", 4),
    ];
    let flags = [
        "committed",
        "rejections_preserved",
        "scratch_cleared",
        "stage_cleared",
    ];
    let fields = numbers
        .iter()
        .map(|(key, _)| *key)
        .chain(flags)
        .chain([
            "before_hex",
            "stage_bytes_hex",
            "after_hex",
            "request_hex",
            "service_before_hex",
            "previous_correlation_hex",
            "correlation_hex",
            "next_correlation_hex",
        ])
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, event, field, expected)?;
    }
    for field in flags {
        require_bool(record, event, field, true)?;
    }
    check(
        flow.raw_calls() == 12 + mapping_extensions(scenario)
            && flow.pending_after(sequence)
            && flow.deliveries.len() == 4,
        "stack-limit query requires a committed reply after four file deliveries",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let request = boundary_invocation(boundary)?;
    let acknowledged = required_number(interpreter, interpreter_relro::event, "sequence")?;
    check(
        request.sequence() == sequence
            && request.number() == 302
            && request.arguments()[..4] == [0, 3, 0, address]
            && decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "stack-limit staging packet differs from the captured prlimit64 query",
    )?;
    verify_output(record, boundary, plan, address)?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                sequence,
                acknowledged,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "stack-limit query did not preserve the closed file service state",
    )?;
    let prior = words::<4>(interpreter, interpreter_relro::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let next = words::<4>(record, event, "next_correlation_hex")?;
    check(
        words::<4>(record, event, "previous_correlation_hex")? == prior
            && words::<4>(
                interpreter,
                interpreter_relro::event,
                "next_correlation_hex",
            )? == current
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && close::follows(prior, current)
            && close::follows(current, next),
        "stack-limit reply is detached from the observed interpreter successor",
    )
}
