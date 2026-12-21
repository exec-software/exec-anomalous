//! The last held request retires both the Linux caller and its veil. There
//! is no returned Linux frame, stage handle or reply for exit_group.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.process_exit";
const sequence: u64 = stack_limit::next_sequence;

pub(super) fn verify(
    record: &structured_record,
    limits: &structured_record,
    flow: &flow,
) -> Result<(), String> {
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
        ("acknowledged_sequence", stack_limit::sequence),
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
        flow.raw_calls() == sequence && flow.replies.len() as u64 == stack_limit::sequence,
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
        ("stack_pointer", 0x7fff_0000_fd18),
        ("r11", 0x206),
    ] {
        require_number(successor, events[9], field, expected)?;
    }
    let exit = boundary_invocation(successor)?;
    check(
        exit.sequence() == sequence
            && exit.number() == 231
            && exit.arguments()
                == [
                    0,
                    0xffff_ffff_ffff_ff88,
                    0xe7,
                    0x7fff_0000_fc4f,
                    0x7fff_0000_fcb8,
                    0,
                ],
        "exit_group(0) differs from the observed libc registers",
    )?;
    check(
        decode_hex(record, event, "request_hex", request_size)? == exit.encode()
            && words::<4>(record, event, "correlation_hex")?
                == words::<4>(limits, stack_limit::event, "next_correlation_hex")?,
        "process exit is detached from the held stack-limit successor",
    )
}
