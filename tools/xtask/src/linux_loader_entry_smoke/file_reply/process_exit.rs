//! The last held request retires both the Linux caller and its veil. There
//! is no returned Linux frame, stage handle or reply for exit_group.

use super::*;
use anomalous_veil_protocol::{completion, completion_action, loader_exit_policy, request_size};
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.process_exit";

pub(super) fn verify(
    record: &structured_record,
    limits: &structured_record,
    flow: &flow,
) -> Result<(), String> {
    // All programs stop in the same libc wrapper. Echo's second argument
    // shifts the initial stack and both volatile stack addresses by 16 bytes.
    let (sequence, stack_pointer, arg3, arg4) = match flow.profile {
        program_profile::true_program => (
            stack_limit::next_sequence,
            0x7fff_0000_fd18,
            0x7fff_0000_fc4f,
            0x7fff_0000_fcb8,
        ),
        program_profile::cat => (
            cat::last_call,
            0x7fff_0000_fd18,
            0x7fff_0000_fc4f,
            0x7fff_0000_fcb8,
        ),
        program_profile::echo => (
            echo::last_call,
            0x7fff_0000_fd08,
            0x7fff_0000_fc3f,
            0x7fff_0000_fca8,
        ),
    };
    require_control_header(
        record,
        event,
        &[
            "sequence",
            "acknowledged_sequence",
            "status",
            "stage_token",
            "correlation_hex",
            "request_hex",
            "accepted",
            "caller_retired",
            "veil_retired",
            "returned_to_caller",
        ],
    )?;
    for (field, expected) in [
        ("sequence", sequence),
        ("acknowledged_sequence", sequence - 1),
        ("status", 0),
        ("stage_token", 0),
    ] {
        require_number(record, event, field, expected)?;
    }
    for field in ["accepted", "caller_retired", "veil_retired"] {
        require_bool(record, event, field, true)?;
    }
    require_bool(record, event, "returned_to_caller", false)?;
    check(
        flow.raw_calls() == sequence && flow.replies.len() as u64 == sequence - 1,
        "exit_group cannot receive a synthetic reply or resume the caller",
    )?;
    let successor = &flow.boundaries[sequence as usize - 1];
    require_bool(successor, events[9], "returned_to_caller", false)?;
    require_number(successor, events[9], "fs_base", tls::fs_base)?;
    require_bool(successor, events[9], "linux_exit_observed", true)?;
    for (field, expected) in [
        ("result_bits", 0),
        ("syscall_instruction", 0x1_000e_e31b),
        ("instruction_pointer", 0x1_000e_e31d),
        ("rcx", 0x1_000e_e31d),
        ("stack_pointer", stack_pointer),
        ("r11", 0x206),
    ] {
        require_number(successor, events[9], field, expected)?;
    }
    let exit = boundary_invocation(successor)?;
    check(
        exit.sequence() == sequence
            && exit.number() == 231
            && exit.arguments() == [0, 0xffff_ffff_ffff_ff88, 0xe7, arg3, arg4, 0],
        "exit_group(0) differs from the observed libc registers",
    )?;
    let proposal = match flow.profile {
        program_profile::true_program => loader_exit_policy::exit_group(exit, sequence - 1),
        program_profile::echo => loader_exit_policy::echo_exit_group(exit, sequence - 1),
        program_profile::cat => loader_exit_policy::cat_exit_group(exit, sequence - 1),
    };
    check(
        proposal
            == Some(completion {
                result_bits: 0,
                action: completion_action::retire_caller,
                stage_token: 0,
            })
            && decode_hex(record, event, "request_hex", request_size)? == exit.encode(),
        "process exit does not consume the captured successful exit_group request",
    )?;
    let held = words::<4>(record, event, "correlation_hex")?;
    let after_limits = words::<4>(limits, stack_limit::event, "next_correlation_hex")?;
    if flow.profile == program_profile::true_program {
        return check(
            held == after_limits,
            "process exit is detached from the held stack-limit successor",
        );
    }

    // Both captured commands must exit immediately after the acknowledged
    // stderr close. Repeated launches share a sequence but never a generation.
    let generation = flow.generation;
    let pair = |seq: u64| [generation, 0, seq * 2 - 1, seq * 2];
    let close = &flow.replies[sequence as usize - 2];
    require_number(close, events[10], "sequence", sequence - 1)?;
    require_number(close, events[10], "result_bits", 0)?;
    require_bool(close, events[10], "committed", true)?;
    check(
        after_limits == pair(stack_limit::next_sequence)
            && words::<4>(close, events[10], "correlation_hex")? == pair(sequence - 1)
            && held == pair(sequence),
        "command exit is detached from its scheduler generation or final stream close",
    )
}
