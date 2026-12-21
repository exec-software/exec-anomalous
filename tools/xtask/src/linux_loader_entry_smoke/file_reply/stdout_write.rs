//! Only the observed ten-byte write may copy from the private heap.
//! Validate both the reply copy and the separately journaled readback.
use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.stdout_write";
pub(super) const sequence: u64 = stdout_stat::sequence + 1;
pub(super) const address: u64 = echo::heap_base + 0x2f0;
const output: &[u8; 10] = b"Anomalous\n";

pub(super) fn verify_copy(reply: &structured_record) -> Result<[u8; 10], String> {
    require_number(reply, events[10], "copy_sequence", sequence)?;
    require_number(reply, events[10], "copy_address", address)?;
    require_number(reply, events[10], "copy_bytes", output.len() as u64)?;
    let captured = decode_hex(reply, events[10], "copy_hex", output.len())?;
    check(
        captured == output,
        "stdout write copy differs from the exact echo output",
    )?;
    captured
        .try_into()
        .map_err(|_| "stdout write has the wrong length".into())
}

pub(super) fn verify(
    record: &structured_record,
    status: &structured_record,
    flow: &flow,
    scenario: u64,
) -> Result<(), String> {
    let seq = sequence;
    let length = output.len() as u64;
    let numbers = [
        ("sequence", seq),
        ("next_sequence", seq + 1),
        ("address", address),
        ("length", length),
        ("result_bits", length),
        ("read_attempts", length),
        ("early_rejections", 1),
        ("length_rejections", 1),
    ];
    let fields = numbers
        .iter()
        .map(|(field, _)| *field)
        .chain([
            "committed",
            "readback_verified",
            "bytes_hex",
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
    for flag in ["committed", "readback_verified"] {
        require_bool(record, event, flag, true)?;
    }
    check(
        flow.pending_after(seq),
        "stdout write lacks a held successor",
    )?;
    let request = boundary_invocation(&flow.boundaries[seq as usize - 1])?;
    let reply = &flow.replies[seq as usize - 1];
    check(
        decode_hex(record, event, "request_hex", request_size)? == request.encode()
            && decode_hex(record, event, "bytes_hex", output.len())? == output
            && required_string(record, event, "bytes_hex")?
                == required_string(reply, events[10], "copy_hex")?,
        "stdout readback differs from the observed invocation or the ten caller bytes",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                seq,
                seq - 1,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "stdout write did not preserve the closed library service",
    )?;
    let current = words::<4>(record, event, "correlation_hex")?;
    check(
        words::<4>(record, event, "previous_correlation_hex")?
            == words::<4>(status, stdout_stat::event, "correlation_hex")?
            && current == words::<4>(status, stdout_stat::event, "next_correlation_hex")?
            && current == words::<4>(reply, events[10], "correlation_hex")?
            && words::<4>(record, event, "next_correlation_hex")?
                == [scenario - stack_scenario + 1, 0, seq * 2 + 1, seq * 2 + 2],
        "stdout write lost the fstat or following invocation",
    )
}
