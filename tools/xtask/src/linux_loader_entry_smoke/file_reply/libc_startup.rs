//! The two pinned commands share libc's entropy, clock and allocation
//! wrappers. Their call stacks, preserved data and launch breaks differ.
//! Select the measured register values only from the build profile.

use super::*;
use anomalous_veil_protocol::{
    loader_clock_policy::{cat_monotonic_destination, monotonic_destination},
    loader_getrandom_policy::unsupported_getrandom,
};
use zero::words;

const getrandom: u64 = stack_limit::next_sequence;
const clock: u64 = getrandom + 1;
const second_clock: u64 = clock + 1;
const break_query: u64 = second_clock + 1;
const growth: u64 = break_query + 1;
pub(super) const heap: u64 = growth + 1;
pub(super) const heap_base: u64 = 6 << 30;
pub(super) const clock_event: &str = "kernel.linux_loader_entry_test.monotonic_clock";

fn stack_and_data(profile: program_profile) -> Result<(u64, u64), String> {
    match profile {
        program_profile::echo => Ok((0x7fff_0000_fba0, 0x1_001a_7e80)),
        program_profile::cat => Ok((0x7fff_0000_f990, 0x1_001a_7f50)),
        program_profile::true_program => Err("unexpected allocator request after true exit".into()),
    }
}

pub(super) fn verify_invocation(
    profile: program_profile,
    boundary: &structured_record,
    frame: &[u64; 22],
    sequence: u64,
    returned: bool,
    initial_break: u64,
    scenario: u64,
) -> Result<(), String> {
    if sequence > heap {
        return match profile {
            program_profile::echo => echo::verify_invocation(boundary, frame, sequence, returned),
            program_profile::cat => {
                cat::verify_invocation(boundary, frame, sequence, returned, scenario)
            }
            program_profile::true_program => Err("unexpected invocation after true exit".into()),
        };
    }
    // Both executables take the same libc path. The wrappers use fixed
    // offsets from the stack location that receives the clock samples.
    let (clock_output, data) = stack_and_data(profile)?;
    // These are the actual full-width arguments, including registers whose
    // values do not participate in the corresponding Linux service policy.
    let (number, args, instruction, rsp, rbx) = match sequence {
        getrandom => (
            318,
            [0x1_0020_b178, 8, 1, data, 0, 0],
            0x1_000a_9e87,
            clock_output,
            0x22,
        ),
        clock | second_clock => (
            228,
            [1, clock_output, 1, data, 0, 0],
            0x1_000e_ca7d,
            clock_output - 8,
            clock_output,
        ),
        break_query | growth => {
            // The same libc wrapper first queries the break and then asks
            // for 33 more pages. The requested end is not a granted mapping.
            let extent = 0x2_1000;
            let (address, arg2, saved) = if sequence == break_query {
                (0, 0x1_0020_4b20, extent)
            } else {
                let end = initial_break
                    .checked_add(extent)
                    .ok_or("command break overflow")?;
                (end, 0x1_0020_bd70, end)
            };
            (
                12,
                [address, 0x1_0020_4b20, arg2, 1, extent, 0],
                0x1_0011_da49,
                clock_output - 0xc8,
                saved,
            )
        }
        heap => (
            9,
            [0, 0x10_0000, 3, 0x22, 0xffff_ffff, 0],
            0x1_0012_55ea,
            clock_output - 0xe0,
            0,
        ),
        _ => return Err("unexpected command startup invocation".into()),
    };
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence && request.number() == number && request.arguments() == args,
        "command differs from the observed libc invocation",
    )?;
    if returned && sequence == getrandom {
        let error = required_number(boundary, events[9], "result_bits")?;
        check(
            error == (-38i64) as u64
                && unsupported_getrandom(request, stack_limit::sequence) == Some(error),
            "command getrandom must return the exact unavailable error",
        )?;
    }
    if returned && matches!(sequence, clock | second_clock) {
        require_number(boundary, events[9], "result_bits", 0)?;
    }
    // The shared hardware check verifies 0f05 in the retained libc RX file
    // and binds both RIP and RCX to the instruction immediately after it.
    require_number(boundary, events[9], "syscall_instruction", instruction)?;
    require_number(boundary, events[9], "stack_pointer", rsp)?;
    let flags = if sequence == growth { 0x206 } else { 0x246 };
    require_number(boundary, events[9], "r11", flags)?;
    if sequence == heap {
        if returned {
            require_number(boundary, events[9], "result_bits", heap_base)?;
        }
        return check(
            [
                frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
            ] == [
                rbx,
                clock_output - 0xd0,
                0x22,
                clock_output - 0x40,
                0x10_0000,
                0,
            ],
            "command preserved registers differ from the mmap caller",
        );
    }
    if matches!(sequence, break_query | growth) {
        // On the second call libc still holds the returned break in R12.
        let r12 = if sequence == growth { initial_break } else { 0 };
        return check(
            [
                frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
            ] == [
                rbx,
                clock_output - 0xa0,
                r12,
                0x1_0020_bd70,
                0x1_0020_4b20,
                0x1_0020_4ac0,
            ],
            "command preserved registers differ from the suspended brk caller",
        );
    }
    // The same wrapper runs twice. Between samples libc shifts a live
    // value into the high half of R12. Its upper bits vary with time. The
    // full saved word must still be identical on both sides of suspension.
    let r12_valid = if sequence == second_clock {
        frame[11] as u32 == 0
    } else {
        frame[11] == clock_output + 0xe8
    };
    check(
        r12_valid
            && [frame[1], frame[4], frame[12], frame[13], frame[14]]
                == [rbx, clock_output + 0x30, 0, 0x1_0020_5960, 0],
        "command preserved registers differ from the suspended caller",
    )
}

pub(super) fn verify_chain(
    flow: &flow,
    limits: &structured_record,
    scenario: u64,
) -> Result<(), String> {
    let generation = flow.generation;
    let pending = 12 + mapping_extensions(scenario);
    check(
        flow.raw_calls() == pending && flow.replies.len() as u64 == pending - 1,
        "command lacks an exact committed prefix and one held successor",
    )?;
    if pending > break_query {
        // The startup verifier independently binds reply 1 to the launch plan.
        // The query and the refusal both leave this value unchanged.
        let initial = required_number(&flow.replies[0], events[10], "result_bits")?;
        for seq in break_query..pending.min(growth + 1) {
            // On failure the raw Linux brk call returns the unchanged break.
            // A negative errno or the requested address would be a different reply.
            let current = &flow.replies[seq as usize - 1];
            check(
                required_number(current, events[10], "result_bits")? == initial,
                "command break reply differs from the interpreter's initial break",
            )?;
        }
    }
    // Each fresh scheduler allocates one pair per invocation. No earlier
    // scenario may supply a plausible reply or successor.
    let correlation = |sequence: u64| [generation, 0, sequence * 2 - 1, sequence * 2];
    for sequence in 11..pending {
        let reply = &flow.replies[sequence as usize - 1];
        check(
            words::<4>(reply, events[10], "correlation_hex")? == correlation(sequence),
            "command reply belongs to another scheduler lifetime or invocation",
        )?;
    }
    check(
        words::<4>(limits, stack_limit::event, "next_correlation_hex")?
            == correlation(stack_limit::next_sequence),
        "command stack limit is detached from its held successor",
    )
}

// Widen before multiplying. A u64 tick times the proven PIT divisor and
// nanoseconds per second fits in u128, but the native result must fit u64.
fn elapsed(tick: u64) -> Result<u64, String> {
    u64::try_from(u128::from(tick) * 11_932 * 1_000_000_000 / 1_193_182)
        .map_err(|_| "command monotonic sample exceeds the native clock range".into())
}

pub(super) fn verify_clock(
    record: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
    seq: u64,
) -> Result<u64, String> {
    let (clock_output, _) = stack_and_data(flow.profile)?;
    let request = staged_output::journal {
        name: clock_event,
        seq,
        address: clock_output,
        target: staged_output::target::stack { rsp_offset: 8 },
        length: 16,
        additional: &["tick", "elapsed_ns", "clock_rejections"],
    }
    .verify(record, flow, plan, scenario)?;
    let destination = match flow.profile {
        program_profile::cat => cat_monotonic_destination(request, seq - 1),
        program_profile::echo => monotonic_destination(request, seq - 1),
        program_profile::true_program => None,
    };
    check(
        destination == Some(clock_output),
        "command clock output is detached from the acknowledged monotonic request",
    )?;
    require_number(record, clock_event, "clock_rejections", 3)?;
    let ns = elapsed(required_number(record, clock_event, "tick")?)?;
    require_number(record, clock_event, "elapsed_ns", ns)?;
    let expected = [ns / 1_000_000_000, ns % 1_000_000_000];
    check(
        words::<2>(record, clock_event, "stage_bytes_hex")? == expected
            && words::<2>(record, clock_event, "after_hex")? == expected,
        "command clock output is not the exact little-endian timespec for this tick",
    )?;
    let generation = flow.generation;
    check(
        words::<4>(record, clock_event, "next_correlation_hex")?
            == [generation, 0, seq * 2 + 1, seq * 2 + 2],
        "command clock sample is detached from its held successor",
    )?;
    Ok(ns)
}
