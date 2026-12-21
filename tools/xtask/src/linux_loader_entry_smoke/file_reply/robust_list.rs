//! The robust-list head is registered in the same private TCB as the TID word.

use super::*;
use anomalous_veil_protocol::loader_robust_list_policy::set_robust_list;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.robust_list";
pub(super) const sequence: u64 = 20;
pub(super) const next_sequence: u64 = sequence + 1;
const address: u64 = tls::fs_base + 0x2e0;
const length: u64 = 24;

pub(super) fn verify(
    record: &structured_record,
    tid: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
    scenario: u64,
) -> Result<(), String> {
    let proof = registration::proof {
        event,
        sequence,
        span: (address, length),
        previous_event: tid::event,
        previous_correlation: "tid_correlation_hex",
        fields: &[
            "result_bits",
            "length",
            "head_before_hex",
            "head_at_commit_hex",
            "head_at_retirement_hex",
        ],
    };
    let (request, acknowledged) = proof.verify(record, tid, anonymous, flow, scenario)?;
    require_number(record, event, "result_bits", 0)?;
    require_number(record, event, "length", length)?;
    check(
        set_robust_list(request, acknowledged) == Some(address) && request.arguments()[1] == length,
        "request differs from the pinned set_robust_list invocation",
    )?;
    // An empty, self-linked list, a signed futex offset and no pending operation.
    // The kernel retains opaque bytes. Only this pinned loader proof interprets them.
    for field in [
        "head_before_hex",
        "head_at_commit_hex",
        "head_at_retirement_hex",
    ] {
        check(
            words::<3>(record, event, field)? == [address, (-32i64) as u64, 0],
            "unexpected robust-list head at staging, commit or retirement",
        )?;
    }
    // These are the captured registers of the next rseq call, still suspended.
    let pending = boundary_invocation(&flow.boundaries[next_sequence as usize - 1])?;
    check(
        pending.sequence() == next_sequence
            && pending.number() == 334
            && pending.arguments() == [0x1_4000_1aa0, 32, 0, 0x5305_3053, 0, 0x6003_6440],
        "pending rseq invocation differs from the observed loader registers",
    )
}
