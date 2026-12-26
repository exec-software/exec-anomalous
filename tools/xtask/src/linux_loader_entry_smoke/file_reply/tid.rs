//! A sealed TID registration in caller-owned storage through supervisor retirement.

use super::*;
use anomalous_veil_protocol::loader_tid_policy::set_tid_address;

pub(super) const event: &str = "kernel.linux_loader_entry_test.tid";
pub(super) const sequence: u64 = 19;
pub(super) const value: u64 = 1;
pub(super) const address: u64 = tls::fs_base + 0x2d0;
const word_bytes: u64 = u32::BITS as u64 / 8;

pub(super) fn verify(
    record: &structured_record,
    fs: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
    scenario: u64,
) -> Result<(), String> {
    let proof = registration::proof {
        event,
        sequence,
        span: (address, word_bytes),
        previous_event: tls::event,
        previous_correlation: "fs_correlation_hex",
        fields: &["tid", "word_before", "word_at_commit", "word_at_retirement"],
    };
    let (request, acknowledged) = proof.verify(record, fs, anonymous, flow, scenario)?;
    require_number(record, event, "tid", value)?;
    check(
        set_tid_address(request, acknowledged) == Some(address)
            && address.is_multiple_of(word_bytes),
        "pending request differs from the pinned set_tid_address invocation",
    )?;
    let before = required_number(record, event, "word_before")?;
    check(
        u32::try_from(before).is_ok(),
        "registered address did not yield a complete 32-bit caller word",
    )?;
    require_number(record, event, "word_at_commit", before)?;
    require_number(record, event, "word_at_retirement", value)
}
