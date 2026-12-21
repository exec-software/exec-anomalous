//! A scalar rseq refusal resumes the loader without registering a CPU area.

use super::*;
use anomalous_veil_protocol::loader_rseq_policy::unsupported_rseq;
use zero::words;

pub(super) const sequence: u64 = robust_list::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) const enosys: u64 = (-38i64) as u64;

pub(super) fn verify(robust_list: &structured_record, flow: &flow) -> Result<(), String> {
    check(
        flow.pending_after(sequence),
        "rseq refusal lacks a reply and a pending successor",
    )?;
    // An unanswered boundary uses the same result bits. Require the ordinary
    // committed reply, sealed to the successor of the robust-list registration.
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let acknowledged = required_number(robust_list, robust_list::event, "sequence")?;
    check(
        unsupported_rseq(boundary_invocation(boundary)?, acknowledged) == Some(enosys)
            && words::<4>(reply, events[10], "correlation_hex")?
                == words::<4>(robust_list, robust_list::event, "next_correlation_hex")?,
        "rseq refusal is not bound to the acknowledged robust-list reply",
    )?;
    require_bool(boundary, events[9], "returned_to_caller", true)?;
    require_number(reply, events[10], "result_bits", enosys)?;
    let successor = &flow.boundaries[next_sequence as usize - 1];
    require_bool(
        successor,
        events[9],
        "returned_to_caller",
        flow.raw_calls() > next_sequence,
    )?;
    require_number(successor, events[9], "fs_base", tls::fs_base)?;
    let request = boundary_invocation(successor)?;
    check(
        request.sequence() == next_sequence
            && request.number() == 10
            && request.arguments() == [0x1_0020_0000, 0x4000, 1, 0x6003_9aa0, 0x6003_9aa0, 0],
        "mprotect invocation differs from the observed loader registers",
    )
}
